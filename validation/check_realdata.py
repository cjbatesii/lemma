"""Real-world data: dates, time series, Excel files, SQL databases, joins and
pivot tables. Lemma runs a script that reads inputs written here and writes
its answers to files, which are compared with Python's datetime and dateutil,
pandas, openpyxl and sqlite3."""
import datetime as dt, os, random, sqlite3, subprocess, tempfile, shutil
import pandas as pd
import openpyxl
from dateutil.relativedelta import relativedelta

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CONSOLE = os.environ.get("LEMMA_CONSOLE") or os.path.join(ROOT, "target", "debug", "lemma-console")
CO2 = os.path.join(ROOT, "examples", "data", "co2.csv")

rng = random.Random(11)
work = tempfile.mkdtemp()
ok = bad = 0


def check(cond, what):
    global ok, bad
    if cond:
        ok += 1
    else:
        bad += 1
        print("DIFFERS:", what)


def close(a, b, tol=1e-9):
    return abs(float(a) - float(b)) <= tol * max(1.0, abs(float(b)))


def lemma(script, name):
    path = os.path.join(work, name)
    open(path, "w").write(script)
    r = subprocess.run([CONSOLE, path], cwd=work, capture_output=True, text=True, timeout=600)
    check(r.returncode == 0 and r.stderr == "", f"{name}: exit {r.returncode}, messages {r.stderr[:500]!r}")


# --- dates ---------------------------------------------------------------
# 400 random dates, each moved by random days and months
base = dt.date(1900, 1, 1)
rows = []
for _ in range(400):
    d = base + dt.timedelta(days=rng.randrange(0, 200 * 365))
    rows.append((d, rng.randint(-1000, 1000), rng.randint(-40, 40)))
pd.DataFrame({"date": [r[0].isoformat() for r in rows], "n": [r[1] for r in rows], "m": [r[2] for r in rows]}).to_csv(os.path.join(work, "dates.csv"), index=False)
lemma("""
d = Import["dates.csv", "Dataset"];
ref = DateObject[{2000, 1, 1}];
out = d[All, <|
  "plusdays" -> DateString[DatePlus[#date, #n], "ISODate"],
  "plusmonths" -> DateString[DatePlus[#date, {#m, "Month"}], "ISODate"],
  "day" -> DayName[#date],
  "abs" -> AbsoluteTime[#date],
  "unix" -> UnixTime[#date],
  "diff" -> DateDifference[ref, #date],
  "months" -> DateDifference[#date, DatePlus[#date, {#m, "Month"}], "Month"],
  "leap" -> LeapYearQ[#date],
  "week" -> DateValue[#date, "Week"],
  "yearday" -> DateValue[#date, "ISOYearDay"],
  "quarter" -> DateValue[#date, "Quarter"]|> &];
Export["dates-out.csv", out];
Export["dates-sorted.csv", Map[DateString[#, "ISODate"] &, Sort[Normal[d[All, "date"]]]]];
""", "dates.wl")
out = pd.read_csv(os.path.join(work, "dates-out.csv"), dtype=str)
epoch1900 = dt.date(1900, 1, 1)
for (d, n, m), (_, o) in zip(rows, out.iterrows()):
    check(o["plusdays"] == (d + dt.timedelta(days=n)).isoformat(), f"DatePlus[{d}, {n}] = {o['plusdays']}")
    pm = d + relativedelta(months=m)
    check(o["plusmonths"] == pm.isoformat(), f"DatePlus[{d}, {m} months] = {o['plusmonths']} vs {pm}")
    check(o["day"] == d.strftime("%A"), f"DayName[{d}] = {o['day']}")
    check(int(o["abs"]) == (d - epoch1900).days * 86400, f"AbsoluteTime[{d}] = {o['abs']}")
    check(int(o["unix"]) == (d - dt.date(1970, 1, 1)).days * 86400, f"UnixTime[{d}] = {o['unix']}")
    check(int(o["diff"]) == (d - dt.date(2000, 1, 1)).days, f"DateDifference to {d} = {o['diff']}")
    # whole months between d and d + m months: m, unless the day was clamped
    # (Jan 31 + 1 month = Feb 29), which leaves a fraction short of a month
    if pm.day == d.day:
        check(close(o["months"], m), f"months from {d} to {pm} = {o['months']}")
    else:
        check(abs(float(o["months"]) - m) < 1, f"clamped months {d} -> {pm} = {o['months']}")
    y = d.year
    check((o["leap"] == "True") == (y % 4 == 0 and (y % 100 != 0 or y % 400 == 0)), f"LeapYearQ[{d}]")
    check(int(o["week"]) == d.isocalendar()[1], f"Week of {d} = {o['week']} vs {d.isocalendar()[1]}")
    check(int(o["yearday"]) == d.timetuple().tm_yday, f"ISOYearDay of {d} = {o['yearday']}")
    check(int(o["quarter"]) == (d.month - 1) // 3 + 1, f"Quarter of {d}")
srt = [l.strip() for l in open(os.path.join(work, "dates-sorted.csv")) if l.strip()]
check(srt == sorted(r[0].isoformat() for r in rows), "Sort of dates")

# --- time series on the CO2 data ------------------------------------------
shutil.copy(CO2, os.path.join(work, "co2.csv"))
co2 = pd.read_csv(CO2, parse_dates=["date"])
clean = co2.dropna()
lemma("""
co2 = Import["co2.csv", "Dataset"];
clean = co2[Select[!MissingQ[#co2] &]];
Export["missing.csv", {{co2[Count[_Missing], "co2"]}}];
monthly = clean[GroupBy[DateValue[#date, {"Year", "Month"}] &], Mean, "co2"];
Export["monthly.csv", KeyValueMap[Join[#1, {#2}] &, monthly]];
yearly = clean[GroupBy[DateValue[#date, "Year"] &], <|"n" -> Length[#], "mean" -> Mean[#[[All, "co2"]]], "max" -> Max[#[[All, "co2"]]]|> &];
Export["yearly.csv", KeyValueMap[{#1, #2["n"], #2["mean"], #2["max"]} &, Normal[yearly]]];
v = Normal[clean[All, "co2"]];
Export["ma.csv", Transpose[{MovingAverage[v, 52], MovingMedian[v, 5][[;; -48]]}]];
Export["ema.csv", List /@ ExponentialMovingAverage[v, 0.1]];
""", "series.wl")
check(int(open(os.path.join(work, "missing.csv")).read().strip()) == co2["co2"].isna().sum(), "count of missing readings")
want = clean.groupby([clean.date.dt.year, clean.date.dt.month])["co2"].mean()
got = pd.read_csv(os.path.join(work, "monthly.csv"), header=None)
check(len(got) == len(want), f"{len(got)} monthly means vs {len(want)}")
for (y, m, v), ((wy, wm), wv) in zip(got.itertuples(index=False), want.items()):
    check((y, m) == (wy, wm) and close(v, wv), f"monthly mean {y}-{m}: {v} vs {wv}")
wy = clean.groupby(clean.date.dt.year)["co2"].agg(["count", "mean", "max"])
got = pd.read_csv(os.path.join(work, "yearly.csv"), header=None)
for (y, n, mean, mx), (yy, row) in zip(got.itertuples(index=False), wy.iterrows()):
    check(y == yy and n == row["count"] and close(mean, row["mean"]) and close(mx, row["max"]), f"yearly {y}: {n}, {mean}, {mx}")
got = pd.read_csv(os.path.join(work, "ma.csv"), header=None)
ma = clean["co2"].rolling(52).mean().dropna().to_numpy()
med = clean["co2"].rolling(5).median().dropna().to_numpy()[: len(ma)]
check(len(got) == len(ma), "moving average length")
check(all(close(a, b) for a, b in zip(got[0], ma)), "MovingAverage vs pandas rolling mean")
check(all(close(a, b) for a, b in zip(got[1], med)), "MovingMedian vs pandas rolling median")
got = pd.read_csv(os.path.join(work, "ema.csv"), header=None)[0]
ema = clean["co2"].ewm(alpha=0.1, adjust=False).mean().to_numpy()
check(all(close(a, b) for a, b in zip(got, ema)), "ExponentialMovingAverage vs pandas ewm")

# --- Excel ------------------------------------------------------------------
# openpyxl writes a workbook; Lemma reads it and writes it back out
def cell_value():
    k = rng.randrange(6)
    if k == 0:
        return rng.randint(-10**6, 10**6)
    if k == 1:
        return round(rng.uniform(-1000, 1000), rng.randrange(1, 6))
    if k == 2:
        return rng.choice(["alpha", "beta", "gamma, delta", "naïve café", "x\"y"])
    if k == 3:
        return dt.datetime(1950, 1, 1) + dt.timedelta(days=rng.randrange(0, 30000))
    if k == 4:
        return rng.choice([True, False])
    return None

wb = openpyxl.Workbook()
sheets = {}
for si, title in enumerate(["First", "Second sheet", "Third"]):
    ws = wb.active if si == 0 else wb.create_sheet()
    ws.title = title
    cols = rng.randint(2, 6)
    header = [f"col{j}" for j in range(cols)]
    body = [[cell_value() for _ in range(cols)] for _ in range(rng.randint(5, 40))]
    ws.append(header)
    for r in body:
        ws.append(r)
    for r in ws.iter_rows(min_row=2):
        for c in r:
            if isinstance(c.value, dt.datetime):
                c.number_format = "yyyy-mm-dd"
    sheets[title] = (header, body)
wb.save(os.path.join(work, "in.xlsx"))
lemma("""
Export["names.csv", List /@ Import["in.xlsx", "Sheets"]];
Export["out.xlsx", Table[s -> Import["in.xlsx", {"Data", s}], {s, Import["in.xlsx", "Sheets"]}]];
Export["out-ds.xlsx", Table[s -> Import["in.xlsx", {"Dataset", s}], {s, Import["in.xlsx", "Sheets"]}]];
""", "excel.wl")
names = [l.strip().strip('"') for l in open(os.path.join(work, "names.csv")) if l.strip()]
check(names == list(sheets), f"sheet names {names}")


def same(a, b):
    if b is None:
        return a is None or a == ""
    if isinstance(b, bool) or isinstance(a, bool):
        return a == b
    if isinstance(b, dt.datetime):
        return isinstance(a, dt.datetime) and a.date() == b.date()
    if isinstance(b, (int, float)):
        return isinstance(a, (int, float)) and close(a, b)
    return a == b

for fname in ["out.xlsx", "out-ds.xlsx"]:
    back = openpyxl.load_workbook(os.path.join(work, fname))
    check(back.sheetnames == list(sheets), f"{fname}: sheets {back.sheetnames}")
    for title, (header, body) in sheets.items():
        if title not in back.sheetnames:
            continue
        got = [list(r) for r in back[title].iter_rows(values_only=True)]
        check(got[0] == header, f"{fname}/{title}: header {got[0]}")
        check(len(got) - 1 == len(body), f"{fname}/{title}: {len(got) - 1} rows vs {len(body)}")
        for i, (gr, wr) in enumerate(zip(got[1:], body)):
            gr = list(gr) + [None] * (len(wr) - len(gr))
            for j, (g, w) in enumerate(zip(gr, wr)):
                check(same(g, w), f"{fname}/{title} row {i + 2} col {j + 1}: {g!r} vs {w!r}")

# --- SQL ---------------------------------------------------------------------
# Lemma loads the CO2 readings into a database; sqlite3 reads them back
lemma("""
conn = OpenSQLConnection[JDBC["SQLite", "co2.db"]];
SQLExecute[conn, "CREATE TABLE readings (date TEXT, co2 REAL)"];
SQLInsert[conn, "readings", Import["co2.csv", "Dataset"]];
CloseSQLConnection[conn];
""", "sqlload.wl")
db = sqlite3.connect(os.path.join(work, "co2.db"))
got = db.execute("SELECT date, co2 FROM readings ORDER BY rowid").fetchall()
want = [(d.date().isoformat(), None if pd.isna(v) else v) for d, v in zip(co2.date, co2.co2)]
check(len(got) == len(want), f"{len(got)} rows in the database vs {len(want)}")
check(all(g[0] == w[0] and (g[1] is None if w[1] is None else close(g[1], w[1])) for g, w in zip(got, want)), "readings written to SQLite")
db.close()

# sqlite3 builds a sales table; Lemma runs queries; both answers compared
db = sqlite3.connect(os.path.join(work, "sales.db"))
db.execute("CREATE TABLE sales (id INTEGER PRIMARY KEY, region TEXT, product TEXT, units INTEGER, price REAL, day TEXT)")
regions, products = ["North", "South", "East", "West"], ["bolt", "nut", "gear", "spring", "o'ring"]
for i in range(500):
    db.execute("INSERT INTO sales VALUES (?, ?, ?, ?, ?, ?)", (i + 1, rng.choice(regions), rng.choice(products), rng.randint(1, 50),
               None if rng.random() < 0.05 else round(rng.uniform(0.5, 20), 2), (dt.date(2024, 1, 1) + dt.timedelta(days=rng.randrange(366))).isoformat()))
db.commit()
queries = [
    ("SELECT region, SUM(units), COUNT(price), ROUND(AVG(price), 6) FROM sales GROUP BY region ORDER BY region", []),
    ("SELECT product, MAX(units) FROM sales WHERE region = ? GROUP BY product ORDER BY product", ["West"]),
    ("SELECT id, units FROM sales WHERE units > ? AND units < ? ORDER BY id", [20, 25]),
    ("SELECT COUNT(*) FROM sales WHERE product = ?", ["o'ring"]),
    ("SELECT COUNT(*) FROM sales WHERE price IS NULL", []),
    ("SELECT substr(day, 1, 7) AS month, SUM(units * price) FROM sales GROUP BY month ORDER BY month", []),
]
script = ['conn = OpenSQLConnection[JDBC["SQLite", "sales.db"]];']
for i, (q, params) in enumerate(queries):
    lq = q
    for j in range(len(params)):
        lq = lq.replace("?", f"`{j + 1}`", 1)
    ps = "{" + ", ".join(f'"{p}"' if isinstance(p, str) else str(p) for p in params) + "}"
    script.append(f'Export["q{i}.csv", SQLExecute[conn, "{lq}"{", " + ps if params else ""}] /. Null -> ""];')
script.append("CloseSQLConnection[conn];")
lemma("\n".join(script) + "\n", "sqlquery.wl")
for i, (q, params) in enumerate(queries):
    want = db.execute(q, params).fetchall()
    path = os.path.join(work, f"q{i}.csv")
    got = pd.read_csv(path, header=None, keep_default_na=False).values.tolist() if os.path.getsize(path) else []
    check(len(got) == len(want), f"query {i}: {len(got)} rows vs {len(want)}")
    for g, w in zip(got, want):
        check(all((str(a) == str(b)) if isinstance(b, str) else close(a, b) for a, b in zip(g, w)), f"query {i}: {g} vs {w}")
db.close()

# --- joins and pivot tables ----------------------------------------------------
left = pd.DataFrame({"k": [rng.randint(1, 60) for _ in range(150)], "a": [rng.randint(0, 999) for _ in range(150)]})
right = pd.DataFrame({"k": [rng.randint(30, 90) for _ in range(120)], "b": [rng.randint(0, 999) for _ in range(120)]})
left.to_csv(os.path.join(work, "left.csv"), index=False)
right.to_csv(os.path.join(work, "right.csv"), index=False)
sales = pd.read_sql_query("SELECT region, product, units FROM sales", sqlite3.connect(os.path.join(work, "sales.db")))
sales.to_csv(os.path.join(work, "sales.csv"), index=False)
lemma("""
l = Import["left.csv", "Dataset"]; r = Import["right.csv", "Dataset"];
Do[Export["join-" <> m <> ".csv", JoinAcross[l, r, "k", m] /. _Missing -> ""], {m, {"Inner", "Left", "Right", "Outer"}}];
s = Import["sales.csv", "Dataset"];
p = Normal[s[GroupBy["region"], GroupBy["product"], Total, "units"]];
Export["pivot.csv", Flatten[KeyValueMap[Function[{reg, row}, KeyValueMap[{reg, #1, #2} &, row]], p], 1]];
""", "joins.wl")
for m in ["Inner", "Left", "Right", "Outer"]:
    want = left.merge(right, on="k", how=m.lower())
    got = pd.read_csv(os.path.join(work, f"join-{m}.csv"), keep_default_na=False)
    key = lambda df: sorted(tuple(str(x).replace(".0", "") for x in t) for t in df[["k", "a", "b"]].fillna("").itertuples(index=False))
    check(len(got) == len(want), f"{m} join: {len(got)} rows vs {len(want)}")
    check(key(got) == key(want), f"{m} join rows")
want = sales.pivot_table(index="region", columns="product", values="units", aggfunc="sum")
got = pd.read_csv(os.path.join(work, "pivot.csv"), header=None)
check(len(got) == want.notna().sum().sum(), "pivot cells")
for reg, prod, total in got.itertuples(index=False):
    check(want.loc[reg, prod] == total, f"pivot {reg}/{prod}: {total} vs {want.loc[reg, prod]}")

shutil.rmtree(work)
print(f"real-world data: {ok} agree, {bad} differ")
raise SystemExit(1 if bad else 0)
