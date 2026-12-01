"""Cross-check Lemma's distributions, hypothesis tests and confidence
intervals against SciPy."""
import random, re, subprocess
import numpy as np
from scipy import stats, special

import os as _os
_ROOT = _os.path.dirname(_os.path.dirname(_os.path.abspath(__file__)))
CONSOLE = _os.environ.get("LEMMA_CONSOLE") or _os.path.join(_ROOT, "target", "debug", "lemma-console")


def run(lines):
    src = "\n".join(lines) + "\n"
    out = subprocess.run([CONSOLE], input=src, capture_output=True, text=True, timeout=1200).stdout
    return {int(m.group(1)): m.group(2) for m in re.finditer(r"Out\[(\d+)\]= (.*)", out)}


def parse(s):
    s = s.replace("*^", "e").replace("{", "[").replace("}", "]")
    s = re.sub(r"(\d)\.(?=[,\]\s]|$)", r"\1.0", s)
    return eval(s, {"Indeterminate": float("nan"), "Infinity": float("inf")})


ok = bad = 0
fails = []


def check(name, got, want, tol):
    global ok, bad
    try:
        g, w = np.asarray(got, dtype=float), np.asarray(want, dtype=float)
        good = g.shape == w.shape and bool(np.all(np.abs(g - w) <= tol * np.maximum(1e-300, np.abs(w)) + 1e-300))
    except Exception:
        good = False
    if good:
        ok += 1
    else:
        bad += 1
        fails.append((name, got, want))


def lst(v):
    return "{" + ", ".join(repr(float(x)) for x in v) + "}"


rnd = random.Random(5)
lines, plan = [], []

# ---- distributions: PDF, CDF, InverseCDF at many points
dists = []
for _ in range(6):
    m, s = rnd.uniform(-5, 5), rnd.uniform(0.3, 4)
    dists.append((f"NormalDistribution[{m!r}, {s!r}]", stats.norm(m, s), (m - 4 * s, m + 4 * s), False))
for nu in [1, 2, 3.5, 7, 30]:
    dists.append((f"StudentTDistribution[{nu}]", stats.t(nu), (-6, 6), False))
for nu in [1, 2, 4.5, 10, 50]:
    dists.append((f"ChiSquareDistribution[{nu}]", stats.chi2(nu), (0.01, 3 * nu + 10), False))
for n, m in [(1, 5), (3, 12), (8, 30), (20, 4.5)]:
    dists.append((f"FRatioDistribution[{n}, {m}]", stats.f(n, m), (0.01, 6), False))
for lam in [0.5, 2.0]:
    dists.append((f"ExponentialDistribution[{lam}]", stats.expon(scale=1 / lam), (0, 5 / lam), False))
dists.append(("UniformDistribution[{-1., 3.}]", stats.uniform(-1, 4), (-1, 3), False))
for n, p in [(10, 0.3), (40, 0.65)]:
    dists.append((f"BinomialDistribution[{n}, {p}]", stats.binom(n, p), (0, n), True))
for mu in [0.7, 4.0, 25.0]:
    dists.append((f"PoissonDistribution[{mu}]", stats.poisson(mu), (0, int(mu * 3 + 5)), True))

for spec, ref, (lo, hi), disc in dists:
    if disc:
        xs = list(range(int(lo), int(hi) + 1))
    else:
        xs = [lo + (hi - lo) * i / 11 for i in range(1, 11)]
    qs = [0.001, 0.025, 0.1, 0.5, 0.9, 0.975, 0.999]
    xt = "{" + ", ".join(str(x) if disc else repr(float(x)) for x in xs) + "}"
    lines.append(f"InputForm[N[PDF[{spec}, {xt}]]]")
    plan.append(("pdf", spec, (ref, xs, disc)))
    lines.append(f"InputForm[N[CDF[{spec}, {xt}]]]")
    plan.append(("cdf", spec, (ref, xs, disc)))
    lines.append(f"InputForm[N[InverseCDF[{spec}, {lst(qs)}]]]")
    plan.append(("ppf", spec, (ref, qs, disc)))
    lines.append(f"InputForm[N[{{Mean[{spec}], Variance[{spec}]}}]]")
    plan.append(("mv", spec, (ref, None, disc)))

# ---- special functions
zs = [-2.5, -0.7, 0.0001, 0.3, 1.1, 2.9, 5.5]
lines.append(f"InputForm[Erf[{lst(zs)}]]"); plan.append(("erf", None, zs))
lines.append(f"InputForm[Erfc[{lst(zs)}]]"); plan.append(("erfc", None, zs))
ys = [-0.99, -0.5, 0.01, 0.6, 0.999]
lines.append(f"InputForm[InverseErf[{lst(ys)}]]"); plan.append(("ierf", None, ys))
for a, x in [(0.5, 0.2), (2, 1.0), (7.5, 3.0), (30, 35.0), (3, 12.0)]:
    lines.append(f"InputForm[GammaRegularized[{a!r}, {x!r}]]"); plan.append(("gq", None, (a, x)))
for z, a, b in [(0.2, 2.0, 3.0), (0.9, 0.5, 0.5), (0.5, 10.0, 2.5), (0.01, 1.5, 40.0)]:
    lines.append(f"InputForm[BetaRegularized[{z!r}, {a!r}, {b!r}]]"); plan.append(("bi", None, (z, a, b)))

# ---- tests on random data
for i in range(40):
    n1, n2 = rnd.randint(3, 40), rnd.randint(3, 40)
    x = [round(rnd.gauss(10, rnd.uniform(0.5, 3)), 4) for _ in range(n1)]
    y = [round(rnd.gauss(10 + rnd.uniform(-2, 2), rnd.uniform(0.5, 3)), 4) for _ in range(n2)]
    mu = round(rnd.uniform(8, 12), 2)
    lines.append(f"InputForm[TTest[{lst(x)}, {mu}, {{\"TestStatistic\", \"PValue\"}}]]"); plan.append(("t1", None, (x, mu)))
    lines.append(f"InputForm[TTest[{{{lst(x)}, {lst(y)}}}, 0, {{\"TestStatistic\", \"PValue\"}}]]"); plan.append(("welch", None, (x, y)))
    lines.append(f"InputForm[TTest[{{{lst(x)}, {lst(y)}}}, 0, {{\"TestStatistic\", \"PValue\"}}, VerifyTestAssumptions -> {{\"EqualVariance\" -> True}}]]"); plan.append(("pooled", None, (x, y)))
    for alt in ["Less", "Greater"]:
        lines.append(f"InputForm[TTest[{lst(x)}, {mu}, \"PValue\", AlternativeHypothesis -> \"{alt}\"]]"); plan.append(("t1alt", alt, (x, mu)))
    m = min(n1, n2)
    lines.append(f"InputForm[PairedTTest[{{{lst(x[:m])}, {lst(y[:m])}}}, 0, {{\"TestStatistic\", \"PValue\"}}]]"); plan.append(("paired", None, (x[:m], y[:m])))
    z = [round(rnd.gauss(9, 2), 4) for _ in range(rnd.randint(3, 30))]
    lines.append(f"InputForm[ANOVA[{{{lst(x)}, {lst(y)}, {lst(z)}}}, \"FRatio\"]]"); plan.append(("anovaF", None, (x, y, z)))
    lines.append(f"InputForm[ANOVA[{{{lst(x)}, {lst(y)}, {lst(z)}}}, \"PValue\"]]"); plan.append(("anovaP", None, (x, y, z)))
    yy = [round(a * rnd.uniform(-1, 1) + rnd.gauss(0, 2), 4) for a in x]
    lines.append(f"InputForm[CorrelationTest[{{{lst(x)}, {lst(yy)}}}, {{\"TestStatistic\", \"PValue\"}}]]"); plan.append(("corr", None, (x, yy)))
    cl = rnd.choice([0.9, 0.95, 0.99])
    lines.append(f"InputForm[MeanCI[{lst(x)}, ConfidenceLevel -> {cl}]]"); plan.append(("mci", cl, x))
    lines.append(f"InputForm[MeanDifferenceCI[{lst(x)}, {lst(y)}, ConfidenceLevel -> {cl}]]"); plan.append(("mdci", cl, (x, y)))
    # chi-square independence on random categories
    cats_a = [rnd.choice("abc") for _ in range(60)]
    cats_b = [rnd.choice("xyz" if rnd.random() < 0.7 else "xx") for _ in range(60)]
    if len(set(cats_a)) > 1 and len(set(cats_b)) > 1:
        ta = "{" + ", ".join(f'"{c}"' for c in cats_a) + "}"
        tb = "{" + ", ".join(f'"{c}"' for c in cats_b) + "}"
        lines.append(f"InputForm[IndependenceTest[{{{ta}, {tb}}}, {{\"TestStatistic\", \"PValue\", \"DegreesOfFreedom\"}}]]"); plan.append(("chi", None, (cats_a, cats_b)))

# ---- model confidence intervals
xs = [rnd.uniform(0, 10) for _ in range(30)]
ysm = [2 + 0.5 * a + rnd.gauss(0, 1) for a in xs]
pts = "{" + ", ".join(f"{{{a!r}, {b!r}}}" for a, b in zip(xs, ysm)) + "}"
lines.append(f"lm = LinearModelFit[{pts}, x, x];"); plan.append(("skip", None, None))
lines.append('InputForm[lm["ParameterConfidenceIntervals"]]'); plan.append(("lmci", None, (xs, ysm)))

# ---- random variates: Kolmogorov-Smirnov against the distribution
rv = [("NormalDistribution[3, 2]", stats.norm(3, 2).cdf), ("StudentTDistribution[4]", stats.t(4).cdf), ("ChiSquareDistribution[3]", stats.chi2(3).cdf),
      ("FRatioDistribution[5, 12]", stats.f(5, 12).cdf), ("ExponentialDistribution[1.5]", stats.expon(scale=1 / 1.5).cdf),
      ("UniformDistribution[{2, 5}]", stats.uniform(2, 3).cdf), ("ChiSquareDistribution[0.7]", stats.chi2(0.7).cdf)]
lines.append("SeedRandom[2026];"); plan.append(("skip", None, None))
for spec, cdf in rv:
    lines.append(f"InputForm[RandomVariate[{spec}, 4000]]"); plan.append(("ks", spec, cdf))
for spec, ref in [("PoissonDistribution[3.5]", stats.poisson(3.5)), ("BinomialDistribution[20, 0.3]", stats.binom(20, 0.3))]:
    lines.append(f"InputForm[RandomVariate[{spec}, 4000]]"); plan.append(("chigof", spec, ref))

res = run(lines)
for i, (kind, spec, info) in enumerate(plan):
    if kind == "skip":
        continue
    got = res.get(i + 1)
    if got is None:
        bad += 1; fails.append((kind, spec, "no output")); continue
    try:
        g = parse(got)
    except Exception:
        bad += 1; fails.append((kind, spec, "unparsed " + got[:100])); continue
    if kind == "pdf":
        ref, xs, disc = info
        check(f"PDF {spec}", g, ref.pmf(xs) if disc else ref.pdf(xs), 1e-9)
    elif kind == "cdf":
        ref, xs, disc = info
        check(f"CDF {spec}", g, ref.cdf(xs), 1e-9)
    elif kind == "ppf":
        ref, qs, disc = info
        check(f"InverseCDF {spec}", g, ref.ppf(qs), 1e-8)
    elif kind == "mv":
        ref, _, _ = info
        mv = [ref.mean(), ref.var()]
        if all(np.isfinite(mv)):
            check(f"moments {spec}", g, mv, 1e-12)
        else:
            # undefined or infinite moments: the same pattern
            # SciPy reports an undefined mean as inf, Mathematica as Indeterminate
            same = all((np.isnan(a) and (np.isnan(b) or np.isinf(b))) or a == b or (np.isfinite(a) and np.isfinite(b) and abs(a - b) < 1e-12) for a, b in zip(g, mv))
            check(f"moments {spec}", [1.0 if same else 0.0], [1.0], 0)
    elif kind == "erf":
        check("Erf", g, special.erf(info), 1e-13)
    elif kind == "erfc":
        check("Erfc", g, special.erfc(info), 1e-12)
    elif kind == "ierf":
        check("InverseErf", g, special.erfinv(info), 1e-12)
    elif kind == "gq":
        check(f"GammaRegularized{info}", g, special.gammaincc(*info), 1e-12)
    elif kind == "bi":
        z, a, b = info
        check(f"BetaRegularized{info}", g, special.betainc(a, b, z), 1e-12)
    elif kind == "t1":
        x, mu = info
        r = stats.ttest_1samp(x, mu)
        check("one-sample t", g, [r.statistic, r.pvalue], 1e-9)
    elif kind == "t1alt":
        x, mu = info
        r = stats.ttest_1samp(x, mu, alternative=spec.lower())
        check(f"one-sample t {spec}", g, r.pvalue, 1e-9)
    elif kind == "welch":
        r = stats.ttest_ind(*info, equal_var=False)
        check("Welch t", g, [r.statistic, r.pvalue], 1e-9)
    elif kind == "pooled":
        r = stats.ttest_ind(*info, equal_var=True)
        check("pooled t", g, [r.statistic, r.pvalue], 1e-9)
    elif kind == "paired":
        r = stats.ttest_rel(*info)
        check("paired t", g, [r.statistic, r.pvalue], 1e-9)
    elif kind == "anovaF":
        check("ANOVA F", g, stats.f_oneway(*info).statistic, 1e-9)
    elif kind == "anovaP":
        check("ANOVA p", g, stats.f_oneway(*info).pvalue, 1e-8)
    elif kind == "corr":
        r = stats.pearsonr(*info)
        check("Pearson r test", g, [r.statistic, r.pvalue], 1e-8)
    elif kind == "mci":
        x = info
        check("MeanCI", g, stats.t.interval(spec, len(x) - 1, loc=np.mean(x), scale=stats.sem(x)), 1e-9)
    elif kind == "mdci":
        x, y = info
        r = stats.ttest_ind(x, y, equal_var=False)
        ci = r.confidence_interval(confidence_level=spec)
        check("MeanDifferenceCI", g, [ci.low, ci.high], 1e-9)
    elif kind == "chi":
        a, b = info
        ra, rb = sorted(set(a)), sorted(set(b))
        tab = np.array([[sum(1 for p, q in zip(a, b) if p == u and q == v) for v in rb] for u in ra])
        chi2, p, dof, _ = stats.chi2_contingency(tab, correction=False)
        check("chi-square independence", g, [chi2, p, dof], 1e-9)
    elif kind == "lmci":
        X = np.column_stack([np.ones(len(info[0])), info[0]])
        y = np.array(info[1])
        b, *_ = np.linalg.lstsq(X, y, rcond=None)
        r = y - X @ b
        s2 = r @ r / (len(y) - 2)
        se = np.sqrt(np.diag(s2 * np.linalg.inv(X.T @ X)))
        t = stats.t.ppf(0.975, len(y) - 2)
        check("model confidence intervals", g, [[b[0] - t * se[0], b[0] + t * se[0]], [b[1] - t * se[1], b[1] + t * se[1]]], 1e-8)
    elif kind == "ks":
        p = stats.kstest(g, info).pvalue
        check(f"RandomVariate {spec} (KS p > 0.001)", [1.0 if p > 0.001 else 0.0], [1.0], 0)
        if p <= 0.001:
            fails[-1] = (fails[-1][0], p, "KS")
    elif kind == "chigof":
        ref = info
        vals, counts = np.unique(g, return_counts=True)
        expected = ref.pmf(vals) * len(g)
        keep = expected >= 5
        obs, exp = counts[keep], expected[keep]
        exp = exp * obs.sum() / exp.sum()
        p = stats.chisquare(obs, exp).pvalue
        check(f"RandomVariate {spec} (chi-square p > 0.001)", [1.0 if p > 0.001 else 0.0], [1.0], 0)

print(f"TOTAL {ok} agree, {bad} differ")
for f in fails[:20]:
    print("DIFF", f[0], str(f[1])[:160], "| want", str(f[2])[:160])
raise SystemExit(1 if bad else 0)
