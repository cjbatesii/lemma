# Lemma

[![CI](https://github.com/cjbatesii/lemma/actions/workflows/ci.yml/badge.svg)](https://github.com/cjbatesii/lemma/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/cjbatesii/lemma?label=Windows%20download)](https://github.com/cjbatesii/lemma/releases/latest)

**A Mathematica-style math and data-analysis engine, written from scratch in Rust.**

Lemma reads the Wolfram Language and runs it in a notebook, as a Windows
app or [in the browser](https://cjbatesii.github.io/lemma/). It loads a CSV
file, queries it like a dataframe, summarizes and groups it, fits regression
models, runs hypothesis tests and draws the charts. It also does the symbolic
math underneath: exact arithmetic, algebra, calculus, differential equations
and linear algebra. Results are cross-checked against NumPy, SciPy, pandas and
SymPy on every commit.

![Loading and summarizing a dataset in the Lemma notebook](docs/images/data.png)

## A worked analysis: what predicts diabetes progression?

[`examples/data-analysis.lnb`](examples/data-analysis.lnb) analyzes a
real clinical dataset: 442 patients, ten baseline measurements each, and a
measure of how far the disease had progressed a year later (Efron, Hastie,
Johnstone and Tibshirani, *Least Angle Regression*, 2004).

![Histogram of progression, and box plots by BMI band](docs/images/charts.png)

| Question | Method | Finding |
|---|---|---|
| Do men and women progress differently? | Welch's two-sample t-test | No. The 7-point gap in means is within chance (t = 0.90, p = 0.37). |
| Does progression differ by BMI band (normal, overweight, obese)? | One-way ANOVA | Yes, strongly: F = 86.7, p ≈ 2 × 10⁻³². |
| Is high or low progression independent of BMI band? | Pearson chi-square on the contingency table | No: χ² = 84.4, p ≈ 5 × 10⁻¹⁹. |
| How much does BMI alone explain? | Linear regression | Each BMI point adds about 10.2 to progression (p < 10⁻⁴¹); R² = 0.34. |
| How much do all ten measurements explain? | Multiple regression | Adjusted R² = 0.51. Besides BMI, blood pressure and the serum marker `ltg` matter most (t ≈ 5 and 4.4). |
| So does sex matter after all? | The same multiple regression | Yes, once the other measurements are held fixed (t = −3.9, p = 0.0001). Group 2 has higher BMI, blood pressure and `ltg`, which hid its lower progression in the raw comparison. |

![Fitting a model, its parameter table, the fit line and a t-test](docs/images/model.png)

Every number in that table was also computed independently with SciPy,
NumPy and pandas, and they agree; see [Validation](#validation).

## What it can do

- **Data:** CSV and TSV import and export, associations, and `Dataset`
  queries with Mathematica's syntax (`ds[GroupBy["sex"], Mean, "bmi"]`,
  `ds[Select[#age > 60 &], {"age", "bmi"}]`); missing values; tallies, counts
  and group-by.
- **Statistics:** descriptive statistics with Mathematica's quantile
  definitions, covariance and correlation matrices, least-squares `Fit` and
  `LinearModelFit` with standard errors, t-statistics, p-values, R² and
  confidence intervals (solved by Householder QR).
- **Inference:** eight probability distributions with exact PDF/CDF formulas,
  quantiles and random sampling; t-tests (one-sample, Welch, pooled, paired,
  one-sided), ANOVA, correlation and chi-square independence tests,
  confidence intervals.
- **Charts:** histograms, bar charts, box-and-whisker charts, scatter plots
  with fitted lines, 2D and 3D function plots; SVG export.
- **Symbolic math:** exact big-integer and rational arithmetic, polynomial
  factoring (Zassenhaus with Hensel lifting), `Solve`, derivatives,
  integrals, limits, series, `DSolve` and `NDSolve`, exact and numerical
  linear algebra.
- **Programming:** the full Wolfram-style language: pattern-based
  definitions, local variables, loops, pure functions, rules, options for
  your own functions, `Reap`/`Sow`, `Trace`, packages loaded with `Needs`,
  and scripts run from the command line (`lemma-console analyze.wl data.csv
  bmi`). `Manipulate` adds sliders that redraw a plot as you drag them.
- **Notebook:** typeset output (real fractions, radicals, matrices),
  syntax colouring, a kernel on its own thread so the window never freezes,
  Copy as LaTeX.

![Integrals, differential equations, series, eigenvalues and a 3D plot](docs/images/calculus.png)

![Manipulate: picking a sample size and dragging the bins slider redraws the histogram](docs/images/manipulate.png)

The [reference](docs/REFERENCE.md) lists every function by area, with
examples.

## Try it

**In your browser:** [cjbatesii.github.io/lemma](https://cjbatesii.github.io/lemma/)
opens the notebook on the diabetes analysis; choose Evaluation > Evaluate
Notebook. Everything runs on your own machine, compiled to WebAssembly: there
is no server, and nothing you type or upload leaves the browser. File >
Open Example has the other notebooks, and File > Upload Data File lets you
`Import` your own CSV.

**On Windows, without installing anything:** download the zip from the
[latest release](https://github.com/cjbatesii/lemma/releases/latest), unzip
it, run `lemma.exe`, and open `examples\data-analysis.lnb` with File > Open.
Shift+Enter evaluates a cell; Evaluation > Evaluate Notebook runs them all.

**From source** (Windows or Linux, with [Rust](https://rustup.rs) installed):

```
git clone https://github.com/cjbatesii/lemma
cd lemma
cargo run --release -p lemma -- examples/data-analysis.lnb
```

`cargo run --release -p lemma-console` gives a text prompt instead.

A few lines to try:

```
ds = Import["data/diabetes.csv", "Dataset"];
ds[GroupBy["sex"], Mean, "progression"]
TTest[Values[ds[GroupBy["sex"], All, "progression"]], 0, "TestDataTable"]
m = LinearModelFit[Values[Normal[ds[All, {"bmi", "progression"}]]], x, x];
m["RSquared"]
DSolve[y''[x] + y[x] == Sin[x], y[x], x]
Factor[x^6 - 1]
```

(Relative file names are read from the notebook's folder, so the first line
works from a notebook saved in `examples/`.)

## Validation

Correctness is checked two ways on every push, by
[GitHub Actions](https://github.com/cjbatesii/lemma/actions/workflows/ci.yml):

1. **Regression tests** (`cargo test`) on Linux and Windows.
2. **Cross-checks against reference libraries**
   ([`validation/`](validation)): Python scripts feed Lemma thousands of
   inputs and compare its answers with established libraries.

| Area | Compared with | Values checked | Differences |
|---|---|---:|---:|
| Descriptive statistics, group-by, CSV round trip, four regression models | NumPy, pandas, SciPy | 1,736 | 0 |
| Distributions, hypothesis tests, confidence intervals, random sampling | SciPy | 614 | 0 |
| Differential equations (each solution substituted back into its equation) | SymPy | 138 | 0 |
| Antiderivatives (each result differentiated back) | SymPy | 48 | 0 |
| A command-line analysis script run on every column of the dataset | pandas | 124 | 0 |

Run them yourself with `cargo build -p lemma-console` and then
`python validation/run_all.py` (needs the packages in
`validation/requirements.txt`).

A weekly job also audits the dependencies for known vulnerabilities and
fuzzes the kernel with thousands of malformed inputs; the
[checks page](docs/CHECKS.md) describes it and logs each review.
Clippy, Rust's linter, runs on every push.

## How it's built

About 30,000 lines of Rust in three crates, with no computer-algebra or
statistics libraries underneath: the parser, pattern matcher, evaluator,
polynomial algebra, statistics and plotting are all written here. The only
mathematical dependency is `dashu` for big-integer arithmetic.

```
kernel/       the language and all the mathematics (lemma_kernel library)
  src/parse.rs, eval.rs, pattern.rs   Wolfram-syntax parser, evaluator, pattern matcher
  src/algebra/    polynomials, factoring, Solve, series, limits, integrals
  src/linalg/     matrices, eigensystems, decompositions
  src/ode/        DSolve, NDSolve (adaptive Dormand–Prince)
  src/stats/      datasets, CSV, statistics, regression, distributions, tests, charts
  src/graphics/   plots, 2D/3D layout, SVG
  src/typeset/    results as typeset mathematics, and LaTeX
  tests/          regression tests
notebook/     the notebook window (egui)
console/      a text front end
validation/   cross-checks against NumPy, SciPy, pandas and SymPy
examples/     sample notebooks, data, and a script with a package (examples/scripts)
```

Lemma is developed by [@cjbatesii](https://github.com/cjbatesii), who sets
its direction, design and testing, with AI pair-programming (Claude) for much
of the implementation.

## License

Copyright © 2026 cjbatesii. All rights reserved. The source is published
here so it can be read and evaluated; it is not licensed for reuse or
redistribution. The diabetes dataset in `examples/data` is from Efron et al.
(2004), as distributed with scikit-learn.
