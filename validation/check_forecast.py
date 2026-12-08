"""Time series: TimeSeriesModelFit, TimeSeriesForecast, CorrelationFunction,
PartialCorrelationFunction and AutocorrelationTest against statsmodels.

Random ARMA, ARIMA and seasonal ARIMA series are fitted with the same orders
by Lemma and by statsmodels' ARIMA (exact maximum likelihood). Two optimizers
stop at slightly different points near the same maximum, so the
log-likelihoods must agree to 1e-6 (relative), each coefficient to within 2%
of its standard error, and the rest (standard errors, AIC, forecasts,
prediction limits) to 0.5%. Correlation functions and the portmanteau tests
are computed exactly and must agree to 1e-9."""
import os, subprocess, tempfile, warnings
import numpy as np
import pandas as pd
from statsmodels.tsa.arima.model import ARIMA
from statsmodels.tsa.arima_process import arma_generate_sample, arma_acf
from statsmodels.tsa.stattools import acf, pacf
from statsmodels.stats.diagnostic import acorr_ljungbox

warnings.filterwarnings("ignore")
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CONSOLE = os.environ.get("LEMMA_CONSOLE") or os.path.join(ROOT, "target", "debug", "lemma-console")
rng = np.random.default_rng(14)
work = tempfile.mkdtemp()
ok = bad = 0
H = 12  # forecast steps checked per model


def check(cond, what):
    global ok, bad
    if cond:
        ok += 1
    else:
        bad += 1
        print("DIFFERS:", what)


def path(name):
    return os.path.join(work, name)


def stationary(p):
    """Random stationary AR coefficients (x[t] = sum a x[t-k]) via partial autocorrelations."""
    r = rng.uniform(-0.8, 0.8, size=p)
    phi = []
    for k, rk in enumerate(r):
        phi = [phi[i] - rk * phi[k - 1 - i] for i in range(k)] + [rk]
    return np.array(phi)


def polymul(a, b):
    return np.convolve(a, b)


def lags(coef, step, sign):
    p = np.zeros(len(coef) * step + 1)
    p[0] = 1
    for i, c in enumerate(coef):
        p[(i + 1) * step] = sign * c
    return p


def lemma_list(v):
    return "{" + ", ".join(repr(float(x)) for x in v) + "}"


script = []
FITS = []
# (p, d, q, P, D, Q, s): plain ARMA/ARIMA first, then seasonal models
shapes = []
for t in range(30):
    p, q = int(rng.integers(0, 3)), int(rng.integers(0, 3))
    if p + q == 0:
        p = 1
    shapes.append((p, int(rng.integers(0, 2)), q, 0, 0, 0, 0))
for t in range(12):
    s = int(rng.choice([4, 7, 12]))
    P, Q = int(rng.integers(0, 2)), int(rng.integers(0, 2))
    if P + Q == 0:
        Q = 1
    shapes.append((int(rng.integers(0, 2)), int(rng.integers(0, 2)), int(rng.integers(0, 2)), P, int(rng.integers(0, 2)), Q, s))

for t, (p, d, q, P, D, Q, s) in enumerate(shapes):
    n = int(rng.integers(90, 260)) if s == 0 else int(rng.integers(12 * s, 22 * s))
    ar, ma = stationary(p), -stationary(q)
    sar, sma = stationary(P), -stationary(Q)
    arpoly = polymul(lags(ar, 1, -1), lags(sar, max(s, 1), -1))
    mapoly = polymul(lags(ma, 1, 1), lags(sma, max(s, 1), 1))
    x = arma_generate_sample(arpoly, mapoly, n + 50, scale=float(rng.uniform(0.5, 3)), distrvs=rng.standard_normal)[50:]
    for _ in range(D):
        y = np.zeros(n)
        for i in range(n):
            y[i] = x[i] + (y[i - s] if i >= s else 0)
        x = y
    for _ in range(d):
        x = np.cumsum(x)
    if d == 0 and D == 0:
        x = x + rng.uniform(-20, 20)
    FITS.append((x, (p, d, q), (P, D, Q, s)))
    pd.DataFrame(x).to_csv(path(f"ts{t}.csv"), header=False, index=False)
    spec = f'{{"ARIMA", {{{p}, {d}, {q}}}}}' if s == 0 else f'{{"SARIMA", {{{{{p}, {d}, {q}}}, {{{P}, {D}, {Q}}}, {s}}}}}'
    script.append(f'''y = Flatten[Import["ts{t}.csv"]]; m = TimeSeriesModelFit[y, {spec}];
Export["ts{t}-out.csv", List /@ Flatten[{{m[{{"LogLikelihood", "ErrorVariance", "AIC", "BIC", "AICc"}}], m["BestFitParameters"], m["ParameterStandardErrors"],
  Table[m[{n} + h], {{h, {H}}}], Table[m["PredictionLimits"][{n} + h], {{h, {H}}}]}}]];
Export["ts{t}-res.csv", List /@ m["FitResiduals"]];''')
    if t % 7 == 0:
        # the same data in other units must give the same model
        script.append(f'''m2 = TimeSeriesModelFit[10^4 y, {spec}];
Export["ts{t}-scaled.csv", List /@ Flatten[{{m2["LogLikelihood"], m2["ErrorVariance"], m2["BestFitParameters"]}}]];''')

# forecasts from a given process (no fitting): TimeSeriesForecast[process, data, {n}]
GIVEN = []
for t in range(8):
    p, d, q = int(rng.integers(0, 3)), int(rng.integers(0, 2)), int(rng.integers(0, 3))
    ar, ma = stationary(p), -stationary(q)
    v = float(rng.uniform(0.5, 2))
    n = int(rng.integers(40, 120))
    x = arma_generate_sample(np.r_[1, -ar], np.r_[1, ma], n, scale=np.sqrt(v), distrvs=rng.standard_normal)
    if d:
        x = np.cumsum(x)
    GIVEN.append((x, ar, d, ma, v))
    pd.DataFrame(x).to_csv(path(f"given{t}.csv"), header=False, index=False)
    proc = f"ARIMAProcess[{lemma_list(ar)}, {d}, {lemma_list(ma)}, {v!r}]"
    script.append(f'''Export["given{t}-out.csv", List /@ TimeSeriesForecast[{proc}, Flatten[Import["given{t}.csv"]], {{{H}}}][[All, 2]]];''')

# correlation functions and portmanteau tests on data, and theoretical ACFs
SERIES = []
for t in range(12):
    n = int(rng.integers(30, 400))
    x = arma_generate_sample(np.r_[1, -stationary(int(rng.integers(0, 3)))], np.r_[1, -stationary(int(rng.integers(0, 3)))], n, distrvs=rng.standard_normal)
    lag = int(rng.integers(1, min(25, n - 1)))
    SERIES.append((x, lag))
    pd.DataFrame(x).to_csv(path(f"s{t}.csv"), header=False, index=False)
    script.append(f'''x = Flatten[Import["s{t}.csv"]];
Export["s{t}-out.csv", List /@ Flatten[{{CorrelationFunction[x, {{20}}], PartialCorrelationFunction[x, {{20}}],
  AutocorrelationTest[x, {lag}, "TestStatistic"], AutocorrelationTest[x, {lag}], AutocorrelationTest[x, {lag}, "BoxPierce"], AutocorrelationTest[x, Automatic, "TestStatistic"]}}]];''')
PROCS = []
for t in range(10):
    ar, ma = stationary(int(rng.integers(0, 4))), -stationary(int(rng.integers(0, 4)))
    PROCS.append((ar, ma))
    script.append(f'''Export["p{t}-out.csv", List /@ Flatten[{{CorrelationFunction[ARMAProcess[{lemma_list(ar)}, {lemma_list(ma)}, 1.7], {{15}}],
  PartialCorrelationFunction[ARMAProcess[{lemma_list(ar)}, {lemma_list(ma)}, 1.7], {{15}}]}}]];''')

open(path("run.wl"), "w").write("\n".join(script) + "\n")
r = subprocess.run([CONSOLE, path("run.wl")], cwd=work, capture_output=True, text=True, timeout=3600)
check(r.returncode == 0 and r.stderr == "", f"Lemma ran cleanly: exit {r.returncode}, {r.stderr[:600]!r}")


def col(name):
    return pd.read_csv(path(name), header=None).to_numpy().ravel()


def near(a, b, rel, abs_=1e-12):
    return abs(a - b) <= max(abs_, rel * max(abs(a), abs(b)))


better = 0
boundary = 0
for t, (x, order, sorder) in enumerate(FITS):
    p, d, q = order
    P, D, Q, s = sorder
    res = ARIMA(x, order=order, seasonal_order=(P, D, Q, s) if s else (0, 0, 0, 0)).fit()
    out = col(f"ts{t}-out.csv")
    const = d == 0 and D == 0
    names = list(res.model.param_names)
    k = (1 if const else 0) + p + q + P + Q
    ll, s2, aic, bic, aicc = out[:5]
    est, se = out[5:5 + k], out[5 + k:5 + 2 * k]
    fc, lim = out[5 + 2 * k:5 + 2 * k + H], out[5 + 2 * k + H:].reshape(H, 2)
    label = f"fit {t} {order}{(P, D, Q, s) if s else ''}"
    # the maximum: Lemma's may be (slightly) higher, never lower
    check(ll >= res.llf - 1e-6 * abs(res.llf), f"{label} log-likelihood {ll} vs {res.llf}")
    par, cov = res.params, res.cov_params()
    idx = {nm: i for i, nm in enumerate(names)}
    if ll > res.llf + 1e-6 * abs(res.llf):
        # a higher maximum than statsmodels found: confirm it with statsmodels'
        # own likelihood at Lemma's estimates (c turned back into the mean)
        better += 1
        mine = np.zeros(len(names))
        j = 0
        nar, nsar = [f"ar.L{i + 1}" for i in range(p)], [f"ar.S.L{s * (i + 1)}" for i in range(P)]
        if const:
            j = 1
        for nm in nar + [f"ma.L{i + 1}" for i in range(q)] + nsar + [f"ma.S.L{s * (i + 1)}" for i in range(Q)]:
            mine[idx[nm]] = est[j]
            j += 1
        if const:
            mine[idx["const"]] = est[0] / ((1 - sum(mine[idx[n]] for n in nar)) * (1 - sum(mine[idx[n]] for n in nsar)))
        mine[idx["sigma2"]] = s2
        check(near(res.model.loglike(mine), ll, 1e-8), f"{label} statsmodels' likelihood at Lemma's estimates {res.model.loglike(mine)} vs Lemma's {ll}")
        continue  # a different maximum: the rest need not match
    # statsmodels' parameters -> Lemma's (c instead of the mean), with the delta method for c's error
    want, J = [], []
    def row(nm):
        e = np.zeros(len(names)); e[idx[nm]] = 1; return e
    ar_n = [f"ar.L{i + 1}" for i in range(p)]
    ma_n = [f"ma.L{i + 1}" for i in range(q)]
    sar_n = [f"ar.S.L{s * (i + 1)}" for i in range(P)]
    sma_n = [f"ma.S.L{s * (i + 1)}" for i in range(Q)]
    if const:
        mu = par[idx["const"]]
        sa, ss = sum(par[idx[n]] for n in ar_n), sum(par[idx[n]] for n in sar_n)
        want.append(mu * (1 - sa) * (1 - ss))
        g = np.zeros(len(names)); g[idx["const"]] = (1 - sa) * (1 - ss)
        for n_ in ar_n: g[idx[n_]] = -mu * (1 - ss)
        for n_ in sar_n: g[idx[n_]] = -mu * (1 - sa)
        J.append(g)
    for n_ in ar_n + ma_n + sar_n + sma_n:
        want.append(par[idx[n_]]); J.append(row(n_))
    J = np.array(J)
    wse = np.sqrt(np.diag(J @ cov @ J.T))
    # a fitted root on (or within 1% of) the unit circle leaves the model
    # unidentified there: the standard errors mean nothing in either program
    full_ar = polymul(lags([par[idx[n]] for n in ar_n], 1, -1), lags([par[idx[n]] for n in sar_n], max(s, 1), -1))
    full_ma = polymul(lags([par[idx[n]] for n in ma_n], 1, 1), lags([par[idx[n]] for n in sma_n], max(s, 1), 1))
    roots = np.r_[np.roots(full_ar[::-1]) if len(full_ar) > 1 else [], np.roots(full_ma[::-1]) if len(full_ma) > 1 else []]
    edge = len(roots) > 0 and np.abs(roots).min() < 1.01
    boundary += edge
    for i in range(k):
        check(abs(est[i] - want[i]) <= 0.02 * wse[i] + 1e-7, f"{label} coefficient {i}: {est[i]} vs {want[i]} (se {wse[i]})")
        if not edge:
            check(near(se[i], wse[i], 5e-3), f"{label} standard error {i}: {se[i]} vs {wse[i]}")
    check(near(s2, par[idx["sigma2"]], 2e-3), f"{label} error variance {s2} vs {par[idx['sigma2']]}")
    for nm, a, b in [("AIC", aic, res.aic), ("BIC", bic, res.bic), ("AICc", aicc, res.aicc)]:
        check(abs(a - b) <= 1e-5 * abs(b) + 1e-6, f"{label} {nm} {a} vs {b}")
    f = res.get_forecast(H)
    sd = f.se_mean
    ci = f.conf_int(alpha=0.05)
    for h in range(H):
        check(abs(fc[h] - f.predicted_mean[h]) <= 0.005 * sd[h], f"{label} forecast {h + 1}: {fc[h]} vs {f.predicted_mean[h]}")
        check(abs(lim[h, 0] - ci[h, 0]) <= 0.005 * sd[h] and abs(lim[h, 1] - ci[h, 1]) <= 0.005 * sd[h], f"{label} prediction limits {h + 1}: {lim[h]} vs {ci[h]}")
    if t % 7 == 0:
        sc = col(f"ts{t}-scaled.csv")
        neff = len(x) - d - D * s
        coef_ok = all(abs(sc[2 + i] - est[i] * (1e4 if (const and i == 0) else 1)) <= 1e-5 * max(1, abs(est[i]) * (1e4 if (const and i == 0) else 1)) for i in range(k))
        check(coef_ok and near(sc[1], s2 * 1e8, 1e-5) and abs(sc[0] - (ll - neff * np.log(1e4))) <= 1e-6 * abs(ll), f"{label} unchanged by units (x 10^4)")
    lead = d + D * s
    got_res, want_res = col(f"ts{t}-res.csv"), res.resid[lead:]
    check(len(got_res) == len(want_res) and np.allclose(got_res, want_res, atol=0.005 * np.sqrt(par[idx["sigma2"]])), f"{label} residuals")

for t, (x, ar, d, ma, v) in enumerate(GIVEN):
    mod = ARIMA(x, order=(len(ar), d, len(ma)), trend="n")
    res = mod.filter(np.r_[ar, ma, v])
    check(np.allclose(col(f"given{t}-out.csv"), res.get_forecast(H).predicted_mean, rtol=1e-8, atol=1e-8), f"forecast from a given process {t}")

for t, (x, lag) in enumerate(SERIES):
    out = col(f"s{t}-out.csv")
    a, pa = out[:21], out[21:41]
    check(np.allclose(a, acf(x, nlags=20, adjusted=False), rtol=1e-9, atol=1e-12), f"series {t} autocorrelations")
    check(np.allclose(pa, pacf(x, nlags=20, method="ywm")[1:], rtol=1e-8, atol=1e-11), f"series {t} partial autocorrelations")
    lb = acorr_ljungbox(x, lags=[lag], boxpierce=True)
    check(near(out[41], lb["lb_stat"].iloc[0], 1e-9), f"series {t} Ljung-Box statistic")
    check(near(out[42], lb["lb_pvalue"].iloc[0], 1e-8, 1e-15), f"series {t} Ljung-Box p-value")
    check(near(out[43], lb["bp_pvalue"].iloc[0], 1e-8, 1e-15), f"series {t} Box-Pierce p-value")
    auto = int(np.ceil(np.log(len(x))))
    check(near(out[44], acorr_ljungbox(x, lags=[auto])["lb_stat"].iloc[0], 1e-9), f"series {t} Ljung-Box with the automatic lag")

for t, (ar, ma) in enumerate(PROCS):
    out = col(f"p{t}-out.csv")
    want = arma_acf(np.r_[1, -ar], np.r_[1, ma], 16)
    check(np.allclose(out[:16], want, rtol=1e-8, atol=1e-10), f"process {t} autocorrelations")
    from statsmodels.tsa.arima_process import arma_pacf
    check(np.allclose(out[16:], arma_pacf(np.r_[1, -ar], np.r_[1, ma], 16)[1:], rtol=1e-6, atol=1e-9), f"process {t} partial autocorrelations")

print(f"time series: {ok} agree, {bad} differ ({len(FITS)} fits, {len(GIVEN)} forecasts from given processes, "
      f"{len(SERIES)} series, {len(PROCS)} processes; Lemma found a higher likelihood in {better}; "
      f"{boundary} fits ended on the edge of invertibility, where standard errors are not compared)")
raise SystemExit(1 if bad else 0)
