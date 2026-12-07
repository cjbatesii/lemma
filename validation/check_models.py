"""Predictive models: LogitModelFit against statsmodels, Classify and
ClassifierMeasurements against scikit-learn, FindClusters (k-means) and
PrincipalComponents against scikit-learn. Random problems are written to
files, Lemma fits them in one script, and every number is compared."""
import os, subprocess, tempfile
import numpy as np
import pandas as pd
import statsmodels.api as sm
from sklearn.cluster import KMeans
from sklearn.decomposition import PCA
from sklearn.linear_model import LogisticRegression
from sklearn.metrics import accuracy_score, confusion_matrix, log_loss, precision_recall_fscore_support, roc_auc_score
from sklearn.preprocessing import OneHotEncoder, StandardScaler

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CONSOLE = os.environ.get("LEMMA_CONSOLE") or os.path.join(ROOT, "target", "debug", "lemma-console")
rng = np.random.default_rng(13)
work = tempfile.mkdtemp()
ok = bad = 0


def check(cond, what):
    global ok, bad
    if cond:
        ok += 1
    else:
        bad += 1
        print("DIFFERS:", what)


def close(a, b, rel=1e-6, abs_=1e-9):
    a, b = float(a), float(b)
    return abs(a - b) <= max(abs_, rel * max(abs(a), abs(b)))


def path(name):
    return os.path.join(work, name)


script = []

# --- LogitModelFit against statsmodels -------------------------------------
LOGIT = []
for t in range(40):
    n = int(rng.integers(60, 600))
    k = int(rng.integers(1, 5))
    X = rng.normal(size=(n, k)) * rng.uniform(0.5, 3, size=k) + rng.uniform(-2, 2, size=k)
    # outcomes between 15% and 85% yes, so that no problem is (nearly)
    # perfectly separated, which no maximum-likelihood fit can settle
    while True:
        beta = rng.normal(scale=0.8, size=k + 1)
        p = 1 / (1 + np.exp(-(beta[0] + X @ beta[1:])))
        y = (rng.uniform(size=n) < p).astype(int)
        if 0.15 < y.mean() < 0.85:
            break
    pd.DataFrame(np.column_stack([X, y])).to_csv(path(f"logit{t}.csv"), header=False, index=False)
    LOGIT.append((X, y))
    vars_ = "{" + ", ".join(f"x{j}" for j in range(k)) + "}"
    script.append(f'''m = LogitModelFit[Import["logit{t}.csv"], {vars_}, {vars_}];
Export["logit{t}-out.csv", Join[Transpose[{{m["BestFitParameters"], m["ParameterErrors"], m["ParameterZStatistics"], m["ParameterPValues"]}}],
  {{m[{{"LogLikelihood", "Deviance", "NullDeviance", "AIC"}}], m[{{"BIC", "LikelihoodRatioIndex", "LikelihoodRatioStatistic", "CoxSnellPseudoRSquared"}}]}}]];
Export["logit{t}-pred.csv", List /@ m["PredictedResponse"]];''')

# --- Classify against scikit-learn's StandardScaler + LogisticRegression ----
CLS = []
for t in range(30):
    n = int(rng.integers(80, 400))
    nc = int(rng.choice([2, 2, 3, 4]))
    knum = int(rng.integers(1, 4))
    nominal = t % 3 == 0
    lam = float(rng.choice([1.0, 1.0, 0.1, 5.0]))
    Xn = rng.normal(size=(n + 60, knum)) * rng.uniform(0.5, 4, size=knum) + rng.uniform(-3, 3, size=knum)
    cat = rng.choice(["red", "green", "blue"], size=n + 60) if nominal else None
    W = rng.normal(scale=1.2, size=(nc, knum))
    s = Xn @ W.T + (np.array([[{"red": 1.0, "green": -0.5, "blue": 0.0}[c] * (j - 1) for j in range(nc)] for c in cat]) if nominal else 0)
    pr = np.exp(s - s.max(axis=1, keepdims=True))
    pr /= pr.sum(axis=1, keepdims=True)
    labels = np.array([f"k{rng.choice(nc, p=row)}" for row in pr])
    cols = {f"f{j}": Xn[:, j] for j in range(knum)}
    if nominal:
        cols["color"] = cat
    df = pd.DataFrame(cols)
    df["label"] = labels
    tr, te = df.iloc[:n], df.iloc[n:]
    if len(set(tr.label)) < 2 or not set(te.label) <= set(tr.label):
        continue
    tr.to_csv(path(f"cls{t}-train.csv"), index=False)
    te.to_csv(path(f"cls{t}-test.csv"), index=False)
    CLS.append((t, tr, te, lam, nominal, knum))
    script.append(f'''tr = Import["cls{t}-train.csv", "Dataset"]; te = Import["cls{t}-test.csv", "Dataset"];
c = Classify[tr -> "label", Method -> {{"LogisticRegression", "L2Regularization" -> {lam}}}];
Export["cls{t}-probs.csv", Values[c[Normal[te[All, KeyDrop["label"]]], "Probabilities"]]];
cm = ClassifierMeasurements[c, te -> "label"];
Export["cls{t}-meas.csv", Join[{{c["Classes"], {{cm["Accuracy"], cm["MeanCrossEntropy"]}}}}, cm["ConfusionMatrix"],
  {{Values[cm["Precision"]], Values[cm["Recall"]], Values[cm["F1Score"]], Values[cm["AreaUnderROCCurve"]]}}]];''')

# --- k-means and principal components ----------------------------------------
KM = []
for t in range(15):
    kk = int(rng.integers(2, 6))
    d = int(rng.integers(1, 4))
    centers = rng.normal(scale=4, size=(kk, d))
    X = np.vstack([c + rng.normal(scale=rng.uniform(0.3, 2), size=(int(rng.integers(10, 80)), d)) for c in centers])
    rng.shuffle(X)
    pd.DataFrame(X).to_csv(path(f"km{t}.csv"), header=False, index=False)
    KM.append((X, kk))
    script.append(f'''SeedRandom[{t}]; Export["km{t}-out.csv", List /@ ClusteringComponents[Import["km{t}.csv"], {kk}]];''')
PC = []
for t in range(15):
    n, p = int(rng.integers(20, 200)), int(rng.integers(2, 7))
    A = rng.normal(size=(p, p))
    X = rng.normal(size=(n, p)) @ A + rng.normal(size=p) * 5
    pd.DataFrame(X).to_csv(path(f"pc{t}.csv"), header=False, index=False)
    PC.append(X)
    script.append(f'''x = Import["pc{t}.csv"]; Export["pc{t}-cov.csv", PrincipalComponents[x]]; Export["pc{t}-cor.csv", PrincipalComponents[x, Method -> "Correlation"]];''')

open(path("run.wl"), "w").write("\n".join(script) + "\n")
r = subprocess.run([CONSOLE, path("run.wl")], cwd=work, capture_output=True, text=True, timeout=3600)
check(r.returncode == 0 and r.stderr == "", f"Lemma ran cleanly: exit {r.returncode}, {r.stderr[:600]!r}")


def read(name, **kw):
    return pd.read_csv(path(name), header=None, **kw).to_numpy()


# logit
for t, (X, y) in enumerate(LOGIT):
    res = sm.Logit(y, sm.add_constant(X)).fit(disp=0, method="newton", tol=1e-12, maxiter=100)
    out = read(f"logit{t}-out.csv")
    k = X.shape[1] + 1
    for j in range(k):
        for col, want in enumerate([res.params[j], res.bse[j], res.tvalues[j], res.pvalues[j]]):
            check(close(out[j][col], want, 1e-6, 1e-12), f"logit {t} parameter {j} column {col}: {out[j][col]} vs {want}")
    llnull = res.llnull
    stats = [res.llf, -2 * res.llf, -2 * llnull, res.aic, res.bic, res.prsquared, res.llr, 1 - np.exp(2 / len(y) * (llnull - res.llf))]
    got = list(out[k]) + list(out[k + 1])
    for name, g, w in zip(["LL", "deviance", "null deviance", "AIC", "BIC", "McFadden", "LR statistic", "Cox-Snell"], got, stats):
        # the LR statistic and pseudo-R2s are differences of deviances in the
        # hundreds: compared to that scale
        check(close(g, w, 1e-6, 1e-9 * abs(res.llnull)), f"logit {t} {name}: {g} vs {w}")
    pred = read(f"logit{t}-pred.csv")[:, 0]
    check(np.allclose(pred, res.predict(sm.add_constant(X)), rtol=1e-7, atol=1e-10), f"logit {t} predicted probabilities")

# classify
for t, tr, te, lam, nominal, knum in CLS:
    num = [f"f{j}" for j in range(knum)]
    sc = StandardScaler().fit(tr[num])
    parts = lambda d: [sc.transform(d[num])] + ([OneHotEncoder(handle_unknown="ignore", sparse_output=False).fit(tr[["color"]]).transform(d[["color"]])] if nominal else [])
    Xtr, Xte = np.hstack(parts(tr)), np.hstack(parts(te))
    model = LogisticRegression(C=1 / lam, tol=1e-12, max_iter=10000).fit(Xtr, tr.label)
    want = model.predict_proba(Xte)
    got = read(f"cls{t}-probs.csv")
    classes = list(model.classes_)
    meas = pd.read_csv(path(f"cls{t}-meas.csv"), header=None).to_numpy()
    check([str(c) for c in meas[0][: len(classes)]] == classes, f"classify {t} classes {meas[0]} vs {classes}")
    check(got.shape == want.shape and np.allclose(got, want, atol=2e-6), f"classify {t} probabilities (max diff {np.abs(got - want).max() if got.shape == want.shape else 'shape'})")
    # measurements from Lemma's own probabilities, against scikit-learn's metrics
    pred = np.array(classes)[got.argmax(axis=1)]
    yt = te.label.to_numpy()
    nc = len(classes)
    check(close(meas[1][0], accuracy_score(yt, pred)), f"classify {t} accuracy")
    check(close(meas[1][1], log_loss(yt, got, labels=classes), 1e-6), f"classify {t} mean cross entropy")
    cmx = confusion_matrix(yt, pred, labels=classes)
    check(np.array_equal(meas[2 : 2 + nc, :nc].astype(float), cmx.astype(float)), f"classify {t} confusion matrix")
    pr, rc, f1, _ = precision_recall_fscore_support(yt, pred, labels=classes, zero_division=np.nan)
    for row, want_row, what in zip(meas[2 + nc : 5 + nc], [pr, rc, f1], ["precision", "recall", "F1"]):
        for i in range(nc):
            g, w = float(row[i]), float(want_row[i])
            check((np.isnan(g) and np.isnan(w)) or (what == "F1" and np.isnan(w) and g == 0) or close(g, w), f"classify {t} {what} {classes[i]}: {g} vs {w}")
    for i, cl in enumerate(classes):
        pos = yt == cl
        if pos.all() or not pos.any():
            continue
        check(close(meas[5 + nc][i], roc_auc_score(pos, got[:, i])), f"classify {t} AUC {cl}")

# k-means: a local optimum, as good as scikit-learn's
GAPS = []
for t, (X, kk) in enumerate(KM):
    lab = read(f"km{t}-out.csv")[:, 0].astype(int) - 1
    check(sorted(set(lab)) == list(range(kk)), f"kmeans {t} uses {kk} clusters")
    cen = np.array([X[lab == j].mean(axis=0) for j in range(kk)])
    inertia = ((X - cen[lab]) ** 2).sum()
    nearest = ((X[:, None, :] - cen[None]) ** 2).sum(axis=2).argmin(axis=1)
    check((nearest == lab).all(), f"kmeans {t}: every point is in its nearest cluster")
    # k-means is a randomized search for a local optimum: from a single start
    # Lemma and scikit-learn reach the best one about equally often, so the
    # best of 10 starts must be within 1% of scikit-learn's best of 10
    best = KMeans(kk, n_init=10, random_state=0).fit(X).inertia_
    GAPS.append(inertia / best - 1)
    check(inertia <= best * 1.01, f"kmeans {t} within-cluster sum of squares {inertia} vs scikit-learn {best}")

# principal components, up to the sign of each axis
for t, X in enumerate(PC):
    for kind in ["cov", "cor"]:
        Z = (X - X.mean(axis=0)) / (X.std(axis=0, ddof=1) if kind == "cor" else 1)
        want = PCA().fit_transform(Z)
        got = read(f"pc{t}-{kind}.csv")
        okc = got.shape == want.shape and all(np.allclose(got[:, j], s * want[:, j], rtol=1e-6, atol=1e-8) for j in range(want.shape[1]) for s in [np.sign(got[:, j] @ want[:, j]) or 1.0])
        check(okc, f"PCA {t} ({kind}) scores")
        check(np.allclose(got.var(axis=0, ddof=1), PCA().fit(Z).explained_variance_, rtol=1e-8), f"PCA {t} ({kind}) variances")

print(f"models: {ok} agree, {bad} differ ({len(LOGIT)} logistic fits, {len(CLS)} classifiers, {len(KM)} clusterings, {len(PC)} PCAs;"
      f" k-means within {100 * max(GAPS):.2f}% of scikit-learn, better in {sum(g < -1e-9 for g in GAPS)})")
raise SystemExit(1 if bad else 0)
