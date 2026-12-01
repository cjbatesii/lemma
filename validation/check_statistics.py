"""Cross-check Lemma's statistics, grouping, CSV and regression against
NumPy, SciPy and pandas."""
import random, re, subprocess, sys
import numpy as np, pandas as pd
from scipy import stats

import os as _os
_ROOT = _os.path.dirname(_os.path.dirname(_os.path.abspath(__file__)))
CONSOLE = _os.environ.get("LEMMA_CONSOLE") or _os.path.join(_ROOT, "target", "debug", "lemma-console")
DATA = _os.path.join(_ROOT, "examples", "data", "diabetes.csv").replace("\\", "/")


def run(lines):
    src = "\n".join(lines) + "\n"
    out = subprocess.run([CONSOLE], input=src, capture_output=True, text=True, timeout=900).stdout
    res = {int(m.group(1)): m.group(2) for m in re.finditer(r"Out\[(\d+)\]= (.*)", out)}
    msgs = [l for l in out.splitlines() if "::" in l]
    return res, msgs


def parse(s):
    s = s.replace("*^", "e").replace("{", "[").replace("}", "]")
    s = re.sub(r"<\|", "{", s).replace("|>", "}").replace("->", ":")
    s = re.sub(r"(\d)\.(?=[,\]\}\s]|$)", r"\1.0", s)
    s = s.replace("True", "True").replace("False", "False")
    return eval(s, {"Missing": None})


def close(a, b, tol=1e-9):
    a, b = np.asarray(a, dtype=float), np.asarray(b, dtype=float)
    if a.shape != b.shape:
        return False
    return bool(np.all(np.abs(a - b) <= tol * np.maximum(1.0, np.abs(b))))


ok = bad = 0
fails = []


def check(name, got, want, tol=1e-9):
    global ok, bad
    try:
        good = close(got, want, tol)
    except Exception as e:
        good = False
    if good:
        ok += 1
    else:
        bad += 1
        fails.append((name, got, want))


# ---------------------------------------------------------------- statistics
rnd = random.Random(11)
datasets = []
for i in range(120):
    n = rnd.choice([2, 3, 4, 5, 7, 10, 13, 25, 60, 101])
    if i % 3 == 0:
        d = [rnd.randint(-20, 50) for _ in range(n)]
        text = "{" + ", ".join(map(str, d)) + "}"
    else:
        d = [round(rnd.gauss(10, 4) * rnd.choice([1, 1, 10]), 4) for _ in range(n)]
        text = "{" + ", ".join(repr(x) for x in d) + "}"
    datasets.append((d, text))

funcs = ["Mean", "Median", "Variance", "StandardDeviation", "MeanDeviation", "MedianDeviation", "Skewness", "Kurtosis",
         "RootMeanSquare", "InterquartileRange"]
lines = []
plan = []
for d, text in datasets:
    for f in funcs:
        lines.append(f"InputForm[N[{f}[{text}]]]")
        plan.append(("f", f, d))
    lines.append(f"InputForm[N[Quantile[{text}, {{0.1, 0.25, 0.5, 0.9, 1}}]]]")
    plan.append(("q", "Quantile", d))
    lines.append(f"InputForm[N[Quartiles[{text}]]]")
    plan.append(("qs", "Quartiles", d))
    if min(d) > 0:
        for f in ["GeometricMean", "HarmonicMean"]:
            lines.append(f"InputForm[N[{f}[{text}]]]")
            plan.append(("f", f, d))
# correlation and covariance on pairs
pairs = []
for i in range(30):
    n = rnd.choice([3, 5, 8, 20, 50])
    x = [round(rnd.gauss(0, 1), 5) for _ in range(n)]
    y = [round(xi * rnd.uniform(-2, 2) + rnd.gauss(0, 1), 5) for xi in x]
    pairs.append((x, y))
    tx, ty = "{" + ", ".join(map(repr, x)) + "}", "{" + ", ".join(map(repr, y)) + "}"
    lines.append(f"InputForm[N[{{Correlation[{tx}, {ty}], Covariance[{tx}, {ty}]}}]]")
    plan.append(("cc", "Correlation", (x, y)))

res, msgs = run(lines)


def ref(f, d):
    a = np.array(d, dtype=float)
    n = len(a)
    if f == "Mean":
        return a.mean()
    if f == "Median":
        return np.median(a)
    if f == "Variance":
        return a.var(ddof=1)
    if f == "StandardDeviation":
        return a.std(ddof=1)
    if f == "MeanDeviation":
        return np.mean(np.abs(a - a.mean()))
    if f == "MedianDeviation":
        return np.median(np.abs(a - np.median(a)))
    if f == "Skewness":
        return stats.skew(a, bias=True)
    if f == "Kurtosis":
        return stats.kurtosis(a, fisher=False, bias=True)
    if f == "RootMeanSquare":
        return np.sqrt(np.mean(a * a))
    if f == "InterquartileRange":
        q = np.quantile(a, [0.25, 0.75], method="hazen")
        # Mathematica clamps the positions to the data
        return q[1] - q[0]
    if f == "GeometricMean":
        return stats.gmean(a)
    if f == "HarmonicMean":
        return stats.hmean(a)


def hazen(a, q):
    # Mathematica {{1/2,0},{0,1}}: position 1/2 + n q, clamped to [1, n]
    s = np.sort(a)
    n = len(s)
    r = 0.5 + n * q
    fl = int(np.floor(r))
    at = lambda i: s[min(max(i, 1), n) - 1]
    return at(fl) + (at(int(np.ceil(r))) - at(fl)) * (r - fl)


for i, (kind, f, d) in enumerate(plan):
    got = res.get(i + 1)
    if got is None:
        bad += 1
        fails.append((f, "no output", d))
        continue
    try:
        g = parse(got)
    except Exception:
        bad += 1
        fails.append((f, got, "unparsed"))
        continue
    if kind == "f":
        if f in ("Skewness", "Kurtosis") and np.std(d) == 0:
            continue
        if f == "InterquartileRange":
            a = np.array(d, dtype=float)
            check(f, g, hazen(a, 0.75) - hazen(a, 0.25))
        else:
            check(f, g, ref(f, d))
    elif kind == "q":
        check(f, g, np.quantile(np.array(d, dtype=float), [0.1, 0.25, 0.5, 0.9, 1], method="inverted_cdf"))
    elif kind == "qs":
        a = np.array(d, dtype=float)
        check(f, g, [hazen(a, q) for q in (0.25, 0.5, 0.75)])
    elif kind == "cc":
        x, y = d
        check(f, g, [np.corrcoef(x, y)[0, 1], np.cov(x, y, ddof=1)[0, 1]])
print(f"descriptive statistics: {ok} agree, {bad} differ")
n_desc = ok + bad

# ---------------------------------------------------------------- diabetes data
df = pd.read_csv(DATA)
cols = list(df.columns)
lines = [f'ds = Import["{DATA}", "Dataset"];', "Length[ds]"]
plan = [("skip", None), ("len", None)]
for col in cols:
    for f in ["Mean", "Median", "StandardDeviation", "Variance", "Skewness", "Kurtosis"]:
        lines.append(f'InputForm[N[ds[{f}, "{col}"]]]')
        plan.append(("col", (f, col)))
    lines.append(f'InputForm[N[ds[GroupBy["sex"], Mean, "{col}"]]]')
    plan.append(("grp", ("mean", col)))
    lines.append(f'InputForm[N[ds[GroupBy["sex"], StandardDeviation, "{col}"]]]')
    plan.append(("grp", ("std", col)))
    lines.append(f'InputForm[N[ds[GroupBy["sex"], Median, "{col}"]]]')
    plan.append(("grp", ("median", col)))
lines.append('InputForm[ds[GroupBy["sex"], Length]]')
plan.append(("count", None))
lines.append('m = Values[Normal[ds]]; InputForm[N[Correlation[m]]]')
plan.append(("corr", None))
lines.append('InputForm[Counts[ds[All, "tch"]]]')
plan.append(("counts", "tch"))
# CSV round trip
import tempfile as _tf
_RT = _os.path.join(_tf.mkdtemp(), "round.csv").replace("\\", "/")
lines.append(f'Export["{_RT}", ds]; InputForm[Import["{_RT}", "Dataset"] === ds]')
plan.append(("same", None))
# regressions
models = [["bmi"], ["bmi", "bp"], ["bmi", "bp", "ltg"], ["age", "sex", "bmi", "bp", "tc", "ldl", "hdl", "tch", "ltg", "glu"]]
for preds in models:
    vars_ = "{" + ", ".join("v" + p for p in preds) + "}"
    keys = "{" + ", ".join(f'"{p}"' for p in preds + ["progression"]) + "}"
    lines.append(f"lm = LinearModelFit[Values[Normal[ds[All, {keys}]]], {vars_}, {vars_}];")
    plan.append(("skip", None))
    lines.append('InputForm[N[{lm["BestFitParameters"], lm["ParameterErrors"], lm["ParameterTStatistics"], lm["ParameterPValues"], {lm["RSquared"], lm["AdjustedRSquared"], lm["EstimatedVariance"]}}]]')
    plan.append(("lm", preds))
# HistogramList with explicit bins against numpy.histogram
for col, spec in [("bmi", (15, 45, 2.5)), ("progression", (0, 400, 25)), ("age", (10, 80, 5))]:
    lines.append(f'InputForm[HistogramList[ds[All, "{col}"], {{{spec[0]}, {spec[1]}, {spec[2]}}}][[2]]]')
    plan.append(("hist", (col, spec)))
lines.append('InputForm[N[Quartiles[ds[All, "progression"]]]]')
plan.append(("quart", "progression"))

res, msgs = run(lines)
start_ok, start_bad = ok, bad
for i, (kind, info) in enumerate(plan):
    got = res.get(i + 1)
    if kind == "skip":
        continue
    if got is None:
        bad += 1
        fails.append((kind, "no output", info))
        continue
    g = parse(got)
    if kind == "len":
        check("rows", g, len(df))
    elif kind == "col":
        f, col = info
        a = df[col].to_numpy(dtype=float)
        want = {"Mean": a.mean(), "Median": np.median(a), "StandardDeviation": a.std(ddof=1), "Variance": a.var(ddof=1),
                "Skewness": stats.skew(a), "Kurtosis": stats.kurtosis(a, fisher=False)}[f]
        check(f"{f}[{col}]", g, want)
    elif kind == "grp":
        how, col = info
        grp = df.groupby("sex")[col]
        want = {"mean": grp.mean(), "std": grp.std(ddof=1), "median": grp.median()}[how]
        check(f"groupby {how} {col}", [g[k] for k in sorted(g)], [want[k] for k in sorted(g)])
    elif kind == "count":
        vc = df["sex"].value_counts()
        check("group counts", [g[k] for k in sorted(g)], [vc[k] for k in sorted(g)])
    elif kind == "corr":
        check("correlation matrix", g, df.corr().to_numpy())
    elif kind == "counts":
        vc = df[info].value_counts()
        check("Counts", [g[k] for k in sorted(g)], [vc[k] for k in sorted(g)])
    elif kind == "same":
        check("CSV round trip", [1.0 if g else 0.0], [1.0])
    elif kind == "lm":
        X = np.column_stack([np.ones(len(df))] + [df[p].to_numpy(dtype=float) for p in info])
        y = df["progression"].to_numpy(dtype=float)
        b, *_ = np.linalg.lstsq(X, y, rcond=None)
        r = y - X @ b
        n, p = X.shape
        s2 = r @ r / (n - p)
        se = np.sqrt(np.diag(s2 * np.linalg.inv(X.T @ X)))
        t = b / se
        pv = 2 * stats.t.sf(np.abs(t), n - p)
        r2 = 1 - (r @ r) / np.sum((y - y.mean()) ** 2)
        adj = 1 - (1 - r2) * (n - 1) / (n - p)
        # Mathematica orders the basis {1, v1, v2, ...}; BestFit terms are sorted, parameters are not
        check(f"OLS coefficients {info}", g[0], b, 1e-8)
        check(f"OLS standard errors {info}", g[1], se, 1e-8)
        check(f"OLS t {info}", g[2], t, 1e-8)
        check(f"OLS p-values {info}", g[3], pv, 1e-6)
        check(f"OLS R2/adjR2/s2 {info}", g[4], [r2, adj, s2], 1e-9)
    elif kind == "hist":
        col, (lo, hi, w) = info
        edges = np.arange(lo, hi + w / 2, w)
        cnt, _ = np.histogram(df[col].to_numpy(dtype=float), bins=edges)
        check(f"histogram {col}", g, cnt)
    elif kind == "quart":
        a = df[info].to_numpy(dtype=float)
        check("Quartiles", g, [hazen(a, q) for q in (0.25, 0.5, 0.75)])
print(f"dataset, grouping, CSV, regression: {ok - start_ok} agree, {bad - start_bad} differ")
print(f"\nTOTAL {ok} agree, {bad} differ")
for f in fails[:15]:
    print("DIFF", f[0], str(f[1])[:150], "| want", str(f[2])[:150])
if msgs:
    print("messages:", msgs[:5])
raise SystemExit(1 if bad else 0)
