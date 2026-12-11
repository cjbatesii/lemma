# Lemma and Mathematica

Lemma reads the Wolfram Language and follows Mathematica's evaluation rules,
function names, argument orders, option names and output conventions, so
code and habits carry over in both directions. It is a much smaller system,
though, written from scratch, and it differs in the ways collected here. Where
the reference describes a function, it notes the differences too.

## What is not there

- **Arbitrary-precision numbers.** Numbers are exact (integers, fractions,
  radicals, symbolic constants) or machine reals with about 16 digits.
  `N[expr, 50]` gives the machine value with a message. Do exact work
  exactly and convert at the end.
- **Assumptions.** There is no `Assuming`, `Refine` or assumptions argument
  to `Simplify` and `Integrate`, so `Sqrt[x^2]` stays as it is, and
  integrals with parameters are computed as if the parameters were generic.
- **`Reduce` and inequalities.** `Solve` solves equations and systems of
  equations, not inequalities. For equations involving inverse functions
  (`Sin`, `Exp`, powers) it gives the principal solution, with a warning,
  rather than a `ConditionalExpression` over all integers `C[1]`.
- **Curated data and the internet.** There is no `Entity`, `CountryData`,
  `FinancialData`, `WolframAlpha` or `URLFetch`: Lemma works on data you
  give it. Units (`Quantity`) are planned.
- **`Compile`, `Dynamic`, `Animate`,** notebook programming (`CreateDocument`,
  front-end options), `TemporalData` and `TimeSeries` objects,
  `NonlinearModelFit`, `Predict`, and many specialized areas: graph
  theory, image processing, sound, geography, finance, quantum, PDE solvers.
- **Some distributions and tests.** The eight distributions in the reference
  are there; gamma, beta, log-normal and multivariate distributions, and
  nonparametric tests (Mann–Whitney, Kruskal–Wallis), are not yet.
- **Picture formats.** Graphics export as SVG (vector), not PNG or PDF.

## What works differently

- **Packages.** `BeginPackage`, `Begin`, `End` and `EndPackage` work as
  markers, but Lemma has one global context: a package's private helpers are
  visible everywhere, so give them distinct names.
- **Random numbers.** `SeedRandom[n]` makes results repeatable, but the
  numbers are not those Mathematica draws from the same seed.
- **Datasets.** A query whose result is not a table (a column, or one value
  per group) gives a plain list or association, where Mathematica keeps a
  `Dataset`. `Normal` of such a result therefore gives rules, as `Normal` of
  any association does.
- **Missing values.** `Mean` and the other statistics do not skip
  `Missing[]` silently; they leave it in the result. Use `DeleteMissing` or
  `Select` first, deliberately.
- **Machine learning.** `Classify` has one method, ridge-penalized logistic
  regression, so its answers are reproducible and explainable, and match
  scikit-learn's standard pipeline. `FindClusters` and
  `ClusteringComponents` use k-means and need the number of clusters.
  Mathematica chooses among many methods and picks a number of clusters
  itself.
- **Time series.** `TimeSeriesModelFit` estimates by exact maximum
  likelihood (as statsmodels does) and chooses orders by a grid search with
  KPSS and seasonal-strength tests (as R's `auto.arima` does), so it can
  choose a different model from Mathematica's stepwise search.
  `RandomFunction` and `TimeSeriesForecast` give lists rather than
  `TemporalData`.
- **Integration and differential equations.** `Integrate` covers the
  textbook methods (rational functions, substitution, parts, trigonometric
  powers, exponentials with sines and cosines, logarithms) but not the
  special-function antiderivatives Mathematica gives (`Erf`, `ExpIntegralEi`,
  elliptic integrals); `NIntegrate` computes those values. `DSolve` covers the
  classes listed in its reference entry; Bessel, Airy and Legendre equations
  need special functions Lemma does not have yet.
- **Notebooks.** Lemma's notebooks are `.lnb` files (plain JSON), not `.nb`
  files, and input cells take text, not two-dimensional typeset input.
  Output is typeset in Mathematica's StandardForm style.
- **Small output differences.** `(-8)^(1/3)` stays as it is rather than
  becoming `2 (-1)^(1/3)`; `DateString[date]` writes `Thursday 29 February
  2024`; machine numbers in text output are written `1.5*10^-12`; a few
  simplifications come out in a different but equal form.

## What Lemma adds

- **A free, open, cross-checked core.** Lemma is open source, runs on any
  computer or in a browser without installation, and every area has been
  checked against independent software (SymPy, NumPy, SciPy, pandas,
  statsmodels, scikit-learn, Python's datetime, openpyxl and sqlite3): more
  than 17,000 comparisons, run on every change.
- **SQL databases in plain SQLite files,** opened with `OpenSQLConnection`
  and no server to set up, with `SQLExecute[..., "Dataset"]` and
  `SQLInsert[conn, table, dataset]` for moving whole tables.
- **Explainable defaults** in statistics and machine learning, documented in
  the reference down to the method and its parameters.
- **A web version** that runs entirely in the browser, with the same kernel.

## Moving code between the two

Code that uses the functions in this manual usually runs unchanged in both
systems, and Lemma's notebooks can be pasted into Mathematica cell by cell.
The most common changes when moving from Mathematica to Lemma are: replace
`N[x, n]` with exact work or machine precision; supply the number of
clusters to `FindClusters`; remove `Assumptions` options; and use
`DeleteMissing` before statistics on data with gaps.
