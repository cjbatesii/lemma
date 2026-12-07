"""The retail analysis (examples/retail-analysis.lnb), redone in pandas from
the same Excel file and compared number by number: the cleaning counts,
monthly revenue, country and product shares, order statistics, how
concentrated sales are, the whole cohort retention table, every customer's
RFM scores and segment, the segment table, and returns."""
import json, math, os, subprocess, tempfile
import pandas as pd

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CONSOLE = os.environ.get("LEMMA_CONSOLE") or os.path.join(ROOT, "target", "debug", "lemma-console")
DATA = os.path.join(ROOT, "examples", "data", "online_retail_II.xlsx")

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


# --- Lemma: run the notebook's cells, then write out what it found ----------
work = tempfile.mkdtemp()
os.symlink(os.path.join(ROOT, "examples", "data"), os.path.join(work, "data"))
cells = [c["input"] for c in json.load(open(os.path.join(ROOT, "examples", "retail-analysis.lnb")))["cells"]]
cells = [c for c in cells if not c.lstrip().startswith("(* What we found")]
script = "\n".join(cells) + r'''
Export["l-summary.csv", {{"lines", Length[raw]}, {"no id", raw[Count[_Missing], "Customer ID"]},
  {"duplicates", Length[raw] - Length[unique]}, {"cancel lines", Length[cancelled]},
  {"price le 0", Length[raw[Select[#Price <= 0 &]]]}, {"clean lines", Length[sales]},
  {"orders", Length[orders]}, {"customers", n}, {"revenue", Total[sales[All, "Revenue"]]},
  {"order mean", Mean[values]}, {"order median", Median[values]},
  {"top20", share[[Ceiling[0.2 n]]]}, {"top1", share[[Ceiling[0.01 n]]]},
  {"returns", Total[returns[All, "Value"]]}}];
Export["l-monthly.csv", KeyValueMap[{DateString[#1, {"Year", "-", "Month"}], #2} &, monthly]];
Export["l-country.csv", KeyValueMap[List, byCountry]];
Export["l-products.csv", KeyValueMap[List, byProduct]];
Export["l-net.csv", KeyValueMap[List, TakeLargest[net, 8]]];
Export["l-net2.csv", List /@ Lookup[net, {"PAPER CRAFT , LITTLE BIRDIE", "MEDIUM CERAMIC TOP STORAGE JAR"}]];
Export["l-cohorts.csv", List /@ (DateString[#, {"Year", "-", "Month"}] & /@ cohorts)];
Export["l-retention.csv", retention /. _Missing -> ""];
Export["l-customers.csv", customers];
Export["l-segments.csv", KeyValueMap[{#1, #2["customers"], #2["revenue %"], #2["median days since order"], #2["median orders"]} &, Normal[segments]]];
'''
open(os.path.join(work, "run.wl"), "w").write(script)
r = subprocess.run([CONSOLE, os.path.join(work, "run.wl")], cwd=work, capture_output=True, text=True, timeout=3600)
check(r.returncode == 0 and r.stderr == "", f"notebook ran cleanly: exit {r.returncode}, messages {r.stderr[:800]!r}")


def lemma(name, **kw):
    return pd.read_csv(os.path.join(work, f"l-{name}.csv"), header=None, keep_default_na=False, **kw)


# --- pandas: the same analysis -----------------------------------------------
raw = pd.concat(pd.read_excel(DATA, sheet_name=None, engine="openpyxl").values(), ignore_index=True)
is_str = lambda s: s.map(lambda x: isinstance(x, str))
cancelled = raw[is_str(raw.Invoice) & raw.Invoice.astype(str).str.startswith("C")]
unique = raw.drop_duplicates()


def is_product(code):
    return isinstance(code, int) or (isinstance(code, str) and len(code) > 0 and code[0].isdigit())


sales = unique[unique["Customer ID"].notna() & unique.Invoice.map(lambda x: isinstance(x, int)) & (unique.Quantity > 0) & (unique.Price > 0) & unique.StockCode.map(is_product)].copy()
sales["Revenue"] = sales.Quantity * sales.Price
sales["Month"] = sales.InvoiceDate.dt.to_period("M")
orders = sales.groupby("Invoice", sort=False).Revenue.sum()
spend = sales.groupby("Customer ID", sort=False).Revenue.sum().sort_values(ascending=False).to_numpy()
share = spend.cumsum() / spend.sum()
n = len(spend)
ret = cancelled[cancelled["Customer ID"].notna() & cancelled.StockCode.map(is_product)]
ret_value = -(ret.Quantity * ret.Price)

summary = dict(lemma("summary").values.tolist())
want = {
    "lines": len(raw), "no id": raw["Customer ID"].isna().sum(), "duplicates": len(raw) - len(unique),
    "cancel lines": len(cancelled), "price le 0": (raw.Price <= 0).sum(), "clean lines": len(sales),
    "orders": len(orders), "customers": n, "revenue": sales.Revenue.sum(), "order mean": orders.mean(),
    "order median": orders.median(), "top20": share[math.ceil(0.2 * n) - 1], "top1": share[math.ceil(0.01 * n) - 1],
    "returns": ret_value.sum(),
}
for k, v in want.items():
    check(k in summary and close(summary[k], v), f"{k}: Lemma {summary.get(k)} vs pandas {v}")

monthly = sales.groupby("Month").Revenue.sum()
monthly = monthly[monthly.index != pd.Period("2011-12", "M")]
got = lemma("monthly")
check(len(got) == len(monthly), f"{len(got)} months vs {len(monthly)}")
for (m, v), (pm, pv) in zip(got.values.tolist(), monthly.items()):
    check(m == str(pm) and close(v, pv), f"month {m}: {v} vs {pm} {pv}")

country = sales.groupby("Country").Revenue.sum()
got = lemma("country")
for c, v in got.values.tolist():
    check(close(v, country[c]), f"{c} revenue {v} vs {country[c]}")
check(list(got[0]) == list(country.sort_values(ascending=False, kind="stable").index), "country order")

prod = sales.groupby("Description").Revenue.sum().sort_values(ascending=False, kind="stable")
got = lemma("products")
check(list(got[0]) == list(prod.index[:8]), "top 8 products")
check(all(close(v, prod[p]) for p, v in got.values.tolist()), "top product revenue")
net = prod.add(-ret_value.groupby(ret.Description).sum(), fill_value=0).sort_values(ascending=False, kind="stable")
got = lemma("net")
check(list(got[0]) == list(net.index[:8]), f"top 8 net of returns: {list(got[0])} vs {list(net.index[:8])}")
check(all(close(v, net[p], 1e-7) for p, v in got.values.tolist()), "net revenue values")
# the two bulk orders cancelled the same day
for (v,), p in zip(lemma("net2").values.tolist(), ["PAPER CRAFT , LITTLE BIRDIE", "MEDIUM CERAMIC TOP STORAGE JAR"]):
    check(abs(v - net[p]) < 1e-6, f"net of returns for {p}: {v} vs {net[p]}")

# cohorts: month of first purchase, share buying again o months later
cust_months = sales.groupby("Customer ID").Month.unique()
first = cust_months.map(min)
pairs = [(first[c], (m - first[c]).n) for c in cust_months.index for m in cust_months[c]]
counts = pd.Series(1, index=pd.MultiIndex.from_tuples(pairs)).groupby(level=[0, 1]).sum()
cohorts = sorted(set(first))
got_c = [x[0] for x in lemma("cohorts").values.tolist()]
check(got_c == [str(c) for c in cohorts], "cohort months")
got = lemma("retention").values.tolist()
last = pd.Period("2011-12", "M")
cells_checked = 0
for i, c in enumerate(cohorts):
    size = counts[(c, 0)]
    for o in range(1, 25):
        g = got[i][o - 1]
        if (last - c).n < o:
            check(g == "", f"retention {c} +{o} should be missing")
        else:
            w = 100.0 * counts.get((c, o), 0) / size
            check(g != "" and close(g, w), f"retention {c} +{o}: {g} vs {w}")
            cells_checked += 1

# RFM: recency in whole days to the day after the last sale, orders, spend;
# quintile scores from ranks (ties in order of first appearance)
ref = sales.InvoiceDate.max() + pd.Timedelta(days=1)
g = sales.groupby("Customer ID", sort=False)
rfm = pd.DataFrame({
    "Recency": ((ref - g.InvoiceDate.max()).dt.total_seconds() / 86400).map(math.floor),
    "Frequency": g.Invoice.nunique(),
    "Monetary": g.Revenue.sum(),
})
q = lambda s: (5 * s.rank(method="first") / len(s)).map(math.ceil).astype(int)
rfm["R"], rfm["F"], rfm["M"] = 6 - q(rfm.Recency), q(rfm.Frequency), q(rfm.Monetary)


def segment(r, f):
    if r >= 4 and f >= 4:
        return "Champions"
    if r >= 3 and f >= 3:
        return "Loyal"
    if r >= 4:
        return "New or promising"
    if f >= 3:
        return "At risk"
    return "Needs attention" if r == 3 else "Lost"


rfm["Segment"] = [segment(r, f) for r, f in zip(rfm.R, rfm.F)]
got = pd.read_csv(os.path.join(work, "l-customers.csv"))
check(len(got) == len(rfm), f"{len(got)} customers vs {len(rfm)}")
mism = 0
for (cid, gr), (pid, pr) in zip(got.set_index("Customer ID").iterrows(), rfm.iterrows()):
    same = cid == pid and gr.Recency == pr.Recency and gr.Frequency == pr.Frequency and close(gr.Monetary, pr.Monetary, 1e-6) \
        and (gr.R, gr.F, gr.M) == (pr.R, pr.F, pr.M) and gr.Segment == pr.Segment
    if not same:
        mism += 1
        if mism <= 5:
            print("DIFFERS: customer", cid, dict(gr), "vs", pid, dict(pr))
    check(same, "customer row")
seg = rfm.groupby("Segment").agg(customers=("R", "size"), rev=("Monetary", "sum"), days=("Recency", "median"), orders=("Frequency", "median"))
for s, cnt, rev, days, ords in lemma("segments").values.tolist():
    w = seg.loc[s]
    check(cnt == w.customers and close(rev, round(100 * w.rev / rfm.Monetary.sum(), 1)) and close(days, w.days) and close(ords, w.orders), f"segment {s}")

print(f"retail analysis: {ok} agree, {bad} differ ({cells_checked} retention cells, {len(rfm)} customers)")
raise SystemExit(1 if bad else 0)
