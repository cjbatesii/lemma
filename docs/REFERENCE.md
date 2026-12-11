# Lemma reference

What each round of development added, with examples. The [README](../README.md)
has the overview; the example notebooks in [`examples/`](../examples) show
everything here running.

Contents: [the notebook](#the-notebook) ·
[the language](#the-language-round-one) ·
[algebra](#round-two-algebra-calculus-equations) ·
[calculus](#round-three-calculus) ·
[graphics](#round-four-graphics) ·
[linear algebra](#round-five-linear-algebra) ·
[typeset output](#round-six-typeset-output) ·
[differential equations](#round-seven-differential-equations) ·
[data and statistics](#round-eight-data-and-statistics) ·
[inference](#round-nine-probability-and-statistical-inference) ·
[programming](#round-ten-programming)

## The notebook

| Key | Action |
|---|---|
| Shift+Enter | Evaluate the cell and move to the next one (a new cell is added at the end) |
| Ctrl+Enter | Evaluate the cell and stay in it |
| Alt+. | Abort the running evaluation |
| Alt+Enter | Insert a cell below |
| Ctrl+Shift+D | Delete the cell |
| Alt+Up / Alt+Down | Move the cell |
| Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S | New, Open, Save, Save As |

- A cell can hold several lines. Each line is one input and gets its own `Out[n]`;
  the cell is labelled with the number of its last line.
  A line ending in `;` produces no output.
- The kernel runs on its own thread, so the window stays responsive during
  long computations, and `Print` output appears while a loop is still running.
- Colouring in input cells: symbols Lemma doesn't know are blue (a misspelt
  function name stands out), pattern variables like `x_` are green, comments grey.
- Messages such as `Power::infy` appear in orange above the result.
- Graphics appear in the notebook as pictures. Drag a 3D graphic to turn it
  (double-click puts it back). Right-click any graphic to save it as an SVG
  file or copy it as SVG text.
- Notebooks are saved as `.lnb` files (plain JSON: inputs, labels and outputs,
  graphics included). In `examples\`: `tour.lnb` is a short tour of the
  language, `algebra.lnb` of the round-two algebra, `calculus.lnb` of round
  three, `plotting.lnb` of the graphics, `linalg.lnb` of the linear algebra and
  `typeset.lnb` of the typeset output. Open them with File > Open, or give
  a path: `lemma.exe examples\plotting.lnb`.

## The language (round one)

It follows Mathematica's syntax and evaluation rules:

```
f[x_] := x^2 + 1                 (* definitions with patterns *)
f /@ {1, 2, a}                   (* -> {2, 5, 1 + a^2} *)
x^2 + 2 x + 1 /. x -> 3          (* rules and replacement -> 16 *)
fib[n_] := fib[n] = fib[n-1] + fib[n-2]     (* memoization *)
Select[Range[50], PrimeQ[#] && Mod[#, 4] == 1 &]
Module[{s = 0}, Do[s += k, {k, 100}]; s]
```

What works in round one:

- **Numbers:** exact big integers and rationals, machine reals, `N[...]`.
  Radicals simplify (`Sqrt[72]` gives `6 Sqrt[2]`, `Sqrt[-4]` gives `2 I`).
- **Algebra:** like terms collect and products combine powers automatically,
  in Mathematica's term order.
- **Patterns:** `_`, `__`, `___`, `x_Integer`, `x_.`, `/;`, `?test`, `|`,
  with correct matching inside `Plus` and `Times` (in any order and grouping).
- **Attributes:** `Listable`, `Orderless`, `Flat`, `OneIdentity`, `HoldAll`,
  `HoldFirst`, `HoldRest`, `Protected`, and `SetAttributes` for your own functions.
- **Programming:** `Module`, `Block`, `With`, `If`, `Which`, `Switch`, `Do`,
  `While`, `For`, `Table`, `Sum`, `Product`, `Catch`/`Throw`, `Return`, `Break`.
- **Lists:** `Part` (including `[[2;;5]]`, steps such as `[[1;;-1;;2]]` and `[[;;;;-1]]`, and part assignment), `Map`, `Apply`,
  `Select`, `Cases`, `Fold`, `Nest`, `Sort`, `Transpose`, matrix `Dot`, and more.
- **Number theory:** `FactorInteger` (Pollard rho), `PrimeQ` (Miller-Rabin),
  `Prime`, `PowerMod`, `ChineseRemainder`, `EulerPhi`, `Fibonacci`, ...
- **Strings:** `<>`, `StringReplace`, `StringSplit`, `ToString`, `ToExpression`, ...
- **Output forms:** `FullForm`, `InputForm`, `MatrixForm`, `TableForm`.
- `$RecursionLimit` (1024) and `$IterationLimit` (4096) stop runaway definitions.

## Round two: algebra, calculus, equations

```
Expand[(x + y)^3]                    (* x^3 + 3 x^2 y + 3 x y^2 + y^3 *)
Factor[x^6 - 1]                      (* (-1 + x) (1 + x) (1 - x + x^2) (1 + x + x^2) *)
Together[1/(x + 1) + 1/(x - 1)]      (* (2 x)/((-1 + x) (1 + x)) *)
Apart[1/(x^2 - 1)]                   (* 1/(2 (-1 + x)) - 1/(2 (1 + x)) *)
D[x^x, x]                            (* x^x (1 + Log[x]) *)
f[x_] := x^3 - 2 x;  f'[2]           (* 10 *)
Solve[a x^2 + b x + c == 0, x]
Solve[{x + y == 3, x y == 2}, {x, y}]
NSolve[x^5 - x + 1 == 0, x]
FindRoot[Cos[x] == x, {x, 1}]
Simplify[Sin[x]^2 + Cos[x]^2]        (* 1 *)
```

- **Polynomials:** `Expand`, `ExpandAll`, `Factor`, `FactorList`, `Together`,
  `Cancel`, `Apart`, `Collect`, `Coefficient`, `CoefficientList`, `Exponent`,
  `Variables`, `PolynomialQ`, `PolynomialGCD`, `PolynomialLCM`,
  `PolynomialQuotient`, `PolynomialRemainder`.
  `Factor` is exact over the integers, in any number of variables
  (Zassenhaus for one variable: factoring modulo a prime, Hensel lifting,
  recombination; Kronecker substitution for several). Anything that is not
  arithmetic (`Sin[x]`, `Sqrt[2]`) is treated as a variable, so
  `Factor[Sin[x]^2 - 1]` works.
- **Calculus:** `D` (including `D[f, {x, n}]` and mixed partials) with the
  chain, product and quotient rules and derivatives of the elementary
  functions; `f'`, `f''` and `Derivative` for your own and built-in functions.
- **Equations:** `Solve` for polynomial and rational equations and systems.
  Single equations are factored, then solved with the linear and quadratic
  formulas or n-th roots; higher-degree irreducible factors come back as
  `Root[...]` objects, which `N` evaluates. Systems are solved by elimination.
  Solutions that would divide by zero are dropped. `NSolve` gives all complex
  roots numerically; `FindRoot` uses Newton's method from a starting point.
- **Simplify** tries the combined, factored and expanded forms plus a few
  trigonometric identities and keeps the simplest.

## Round three: calculus

```
(1 + I) (2 - I)                      (* 3 + I *)
E^(I Pi)                             (* -1 *)
Series[Tan[x], {x, 0, 7}]            (* x + x^3/3 + (2 x^5)/15 + (17 x^7)/315 + O[x]^8 *)
Limit[(1 + 1/x)^x, x -> Infinity]    (* E *)
Limit[1/x, x -> 0, Direction -> "FromBelow"]   (* -Infinity *)
Integrate[x E^x, x]                  (* E^x (-1 + x) *)
Integrate[E^x Sin[x], x]             (* (E^x (-Cos[x] + Sin[x]))/2 *)
Integrate[1/(1 + x^2), {x, -Infinity, Infinity}]   (* Pi *)
NIntegrate[E^(-x^2), {x, -Infinity, Infinity}]     (* 1.77245 *)
Sum[i^2, {i, 1, n}]                  (* (n (1 + n) (1 + 2 n))/6 *)
Sum[1/i^2, {i, 1, Infinity}]         (* Pi^2/6 *)
```

- **Complex numbers** are a real number type: exact (`2 + 3 I`) and machine
  (`0.54 + 0.84 I`). `Re`, `Im`, `Abs`, `Arg`, `Conjugate`; complex powers,
  `Sqrt` of negatives, `Log` of negatives, `E^(I Pi)`; the elementary
  functions evaluate numerically at complex arguments.
- **Series** gives a truncated power (or Laurent) series about a point or at
  `Infinity`, including `Log` terms where needed; `Normal` turns it back into
  an ordinary expression.
- **Limit** tries substitution, then the leading term of a series, then
  L'Hôpital's rule and rules for sums, products and powers. `Direction`
  picks a one-sided limit; two-sided limits that disagree come back
  `Indeterminate`.
- **Integrate:** rational functions (partial fractions, with `Log` and
  `ArcTan` terms), substitution, integration by parts, powers of trig
  functions, `E^x` times `Sin`/`Cos`, square roots of quadratics.
  Definite integrals use limits at the endpoints and check for poles inside
  the interval (`Integrate::idiv` if the integral does not converge);
  `Integrate[f, {x, ...}, {y, ...}]` does multiple integrals.
  `NIntegrate` is adaptive Gauss–Kronrod and handles infinite ranges.
- **Sum** with a symbolic or infinite bound: polynomials (Faulhaber),
  geometric series, `1/i^p` (`Zeta`, `HarmonicNumber`), `x^i/i!`, and
  telescoping rational sums. Also `Zeta`, `BernoulliB`, `HarmonicNumber`.

Integrals were checked against SymPy by differentiating Lemma's answer and
comparing with the integrand; limits, series and sums against SymPy's own.

## Round four: graphics

```
Plot[Sin[x], {x, 0, 2 Pi}]
Plot[{Sin[x], Cos[x]}, {x, -Pi, Pi}, PlotLegends -> Automatic, Filling -> Axis]
Plot[Tan[x], {x, -3, 3}]                     (* breaks at the poles *)
ParametricPlot[{Sin[3 t], Cos[4 t]}, {t, 0, 2 Pi}]
PolarPlot[Sin[5 t], {t, 0, 2 Pi}]
ListPlot[Table[Prime[n], {n, 40}]]
ContourPlot[Sin[x] Cos[y], {x, -3, 3}, {y, -3, 3}]
ContourPlot[x^2 + y^2 == 4, {x, -3, 3}, {y, -3, 3}]   (* implicit curves *)
DensityPlot[Sin[x y], {x, -3, 3}, {y, -3, 3}, ColorFunction -> "SunsetColors"]
Plot3D[Sin[x] Cos[y], {x, -3, 3}, {y, -3, 3}]
ParametricPlot3D[{Cos[t], Sin[t], t/5}, {t, 0, 6 Pi}]
Graphics[{Red, Disk[{0, 0}, 1], Blue, Thick, Circle[{1, 0}, 1]}, Axes -> True]
Show[Plot[Sin[x], {x, 0, 6}], ListPlot[Table[{x, Sin[x]}, {x, 0, 6, 0.5}]]]
Export["E:/Pictures/wave.svg", Plot[Sin[x], {x, 0, 10}]]
```

- **Plots** are ordinary `Graphics[...]` and `Graphics3D[...]` expressions
  (they print as `-Graphics-`), so they can be combined with `Show`, put in
  lists (shown side by side), or built by hand from primitives.
- **Plot** samples adaptively: it adds points where the curve bends, leaves
  gaps where the function is not real (`Sqrt[x]` for x < 0), and breaks the
  line at jumps and poles (`Tan`, `Floor`, `1/x`). When there are spikes, the
  vertical range follows the bulk of the curve; `PlotRange -> All` shows
  everything. Functions are compiled to fast machine arithmetic when
  possible; anything else (`NIntegrate`, `FindRoot`, your own definitions with
  `_?NumericQ`) is evaluated point by point.
- **Also:** `ParametricPlot`, `PolarPlot`, `ListPlot`, `ListLinePlot`,
  `ContourPlot` (filled bands, or curves for equations), `DensityPlot`,
  `Plot3D`, `ParametricPlot3D` (surfaces and space curves).
- **Primitives:** `Point`, `Line`, `Polygon`, `Rectangle`, `Circle`, `Disk`,
  `Arrow`, `Text`, `GraphicsComplex`; in 3D `Sphere`, `Cuboid`, `Cylinder`.
  **Directives:** colors (`Red`, `RGBColor`, `Hue`, `GrayLevel`, `Lighter`,
  `Darker`, `Blend`), `Opacity`, `Thickness`, `Thick`, `Dashed`, `Dotted`,
  `PointSize`, `EdgeForm`, `FaceForm`, `Directive`.
- **Options:** `PlotRange`, `AspectRatio`, `Axes`, `AxesLabel`, `AxesOrigin`,
  `PlotLabel`, `Frame`, `FrameLabel`, `GridLines`, `ImageSize`, `Background`,
  `PlotStyle`, `PlotPoints`, `MaxRecursion`, `PlotLegends`, `Filling`,
  `Exclusions`, `Contours`, `ColorFunction` (`"Rainbow"`, `"TemperatureMap"`,
  `"SunsetColors"`, `"GrayTones"`, ... or a function), `Mesh`, `MeshStyle`,
  `BoxRatios`, `Boxed`, `ViewPoint`.
- **Export** writes graphics as SVG (`Export["file.svg", g]`), which opens in
  any browser and scales without blurring; it also writes plain text. A file
  name without a folder goes in the folder Lemma was started from.
- `Gamma` is new, and `Cases` and `Count` now take a level, as in
  `Cases[expr, _Line, Infinity]`.

## Round five: linear algebra

```
m = {{1, 2}, {3, 4}};
Det[m]                               (* -2 *)
Inverse[m]                           (* {{-2, 1}, {3/2, -1/2}} *)
LinearSolve[m, {5, 6}]               (* {-4, 9/2} *)
Eigenvalues[m]                       (* {(5 + Sqrt[33])/2, -(-5 + Sqrt[33])/2} *)
Eigenvectors[m]                      (* {{(-3 + Sqrt[33])/6, 1}, {-(3 + Sqrt[33])/6, 1}} *)
CharacteristicPolynomial[m, x]       (* -2 - 5 x + x^2 *)
Inverse[{{a, b}, {c, d}}]            (* {{d/(-b c + a d), -b/(-b c + a d)}, ...} *)
NullSpace[{{1, 2, 3}, {4, 5, 6}, {7, 8, 9}}]    (* {{1, -2, 1}} *)
MatrixExp[{{0, t}, {-t, 0}}]         (* {{Cos[t], Sin[t]}, {-Sin[t], Cos[t]}} *)
Eigenvalues[N[HilbertMatrix[4]]]     (* {1.50021, 0.169141, 0.00673827, 0.0000967023} *)
```

- **Exact or numerical, by the entries.** Integer and fractional matrices are
  computed exactly; matrices with symbols or radicals exactly too, keeping
  entries as simplified rational expressions; matrices of machine numbers
  (`1.5`, or `N[m]`) with numerical methods.
- **Building matrices:** `IdentityMatrix`, `DiagonalMatrix`, `Diagonal`,
  `HilbertMatrix`, `UnitVector`, `UpperTriangularize`, `LowerTriangularize`,
  `ConjugateTranspose`, `KroneckerProduct`, `Cross`, `Dimensions`, `ArrayDepth`,
  `Tr`; `Dot` takes any number of factors (`a . b . c`).
- **Systems:** `Det`, `Inverse`, `LinearSolve` (also for singular and
  rectangular systems that have solutions), `RowReduce`, `MatrixRank`,
  `NullSpace`, `PseudoInverse`, `LeastSquares`, `MatrixPower` (negative powers
  too).
- **Eigensystems:** `Eigenvalues`, `Eigenvectors`, `Eigensystem`,
  `CharacteristicPolynomial`, `MatrixExp`. For rational matrices the
  characteristic polynomial is factored; eigenvalues come out as radicals or
  `Root` objects, and eigenvectors are computed exactly in the number field
  of each eigenvalue. They are sorted by decreasing absolute value; repeated
  eigenvalues are listed as often as they occur, with zero vectors where a
  matrix has too few eigenvectors. Numerically: Jacobi rotations for
  symmetric matrices, Hessenberg reduction and the shifted QR algorithm
  otherwise, then inverse iteration for unit eigenvectors.
- **Norms and decompositions:** `Norm` (vectors: 2, p, Infinity; matrices:
  2, 1, Infinity, "Frobenius"), `Normalize`, `Projection`, `Orthogonalize`,
  `SingularValueList`, `SingularValueDecomposition`, `QRDecomposition`,
  `CholeskyDecomposition`; tests `SymmetricMatrixQ`, `HermitianMatrixQ`,
  `PositiveDefiniteMatrixQ`, `SquareMatrixQ`.
- Checked against SymPy (exact) and NumPy/SciPy (numeric) on 320 random
  matrices, about 3,700 results.
- Along the way: radicals are tidied as Mathematica does (`10/Sqrt[10]` is
  `Sqrt[10]`, `Sqrt[2]/2` is `1/Sqrt[2]`); `Abs`, `Conjugate`, `Re` and `Im` of
  real constants like `Sqrt[2]` evaluate; `Solve` takes square factors out of a
  discriminant, so `Solve[x^2 + t^2 == 0, x]` gives `x -> -I t, I t`.

## Round six: typeset output

Results in the notebook are drawn as two-dimensional mathematics: fractions
with a bar, exponents raised, square and higher roots with a radical sign,
matrices in parentheses, ∫, ∑ and lim with their limits, and π, e, i, ∞ as
symbols. It uses the STIX fonts (SIL Open Font License; the license is in
`notebook/assets/fonts`), built into the program.

- The style is Mathematica's StandardForm: function brackets and names as you
  type them (`Sin[x]`), with 2D fractions, powers and radicals.
  `TraditionalForm[expr]` uses textbook conventions instead: sin²(x), |x|,
  tan⁻¹(x), binomial coefficients, conjugate bars.
- `TeXForm[expr]` gives LaTeX source; right-click any result for **Copy**
  (the text form, which you can paste back in as input) or **Copy as LaTeX**.
- Long results are broken into lines at `+`, `−` and commas to fit the window;
  anything that cannot be broken (a 160-digit integer, say) is shown as text.
- **Evaluation > Typeset Output** turns it off, showing every result as text.
- Notebooks save the typeset form with each result, so outputs look the same
  when you open them again.

## Round seven: differential equations

`DSolve` finds exact solutions; `NDSolve` finds numerical ones that you can
evaluate, differentiate and plot.

```
DSolve[y''[x] + y[x] == Sin[x], y[x], x]
DSolveValue[{y''[x] + 4 y'[x] + 13 y[x] == 0, y[0] == 1, y'[0] == 0}, y[x], x]
DSolve[{x'[t] == y[t], y'[t] == -x[t]}, {x[t], y[t]}, t]
s = NDSolveValue[{th''[t] == -Sin[th[t]], th[0] == 2.5, th'[0] == 0}, th, {t, 0, 20}]
Plot[{s[t], s'[t]}, {t, 0, 20}]
```

- `DSolve` handles linear equations with constant coefficients of any order
  (with right-hand sides by undetermined coefficients, or by variation of
  parameters), first-order linear equations, Cauchy–Euler equations,
  equations without `y` itself, `y''` in terms of `y` and `y'` alone, and
  nonlinear first-order equations that are exact, separable, Bernoulli or
  homogeneous. Linear first-order systems with constant coefficients are
  solved through the matrix exponential.
- The arbitrary constants are `C[1]`, `C[2]`, …, shown as c₁, c₂ in typeset
  output. Initial and boundary conditions fix them; conditions no solution
  meets give `{}` with a message.
- Asking for `y` instead of `y[x]` gives pure functions,
  `{{y -> Function[{x}, …]}}`, that work at any argument and with `y'`.
- When a solution cannot be made explicit, `DSolve` returns the implicit
  equation, with a message.
- Every general solution is substituted back into its equation and checked
  before it is returned. The round was cross-checked by substituting all
  results with SymPy: 138 equations and systems, none wrong.
- `NDSolve` uses an adaptive Dormand–Prince 5(4) method, with
  `PrecisionGoal`, `AccuracyGoal` and `MaxSteps` options. It integrates in
  both directions from the initial point, solves boundary value problems by
  shooting, and reports singularities (`y' == y^2` blows up at x = 1).
- Its results are `InterpolatingFunction` objects, accurate to about 8 digits
  between the steps; derivatives `f'`, `f''` are available. `Interpolation`
  builds one from data.
- Also new: `TrigReduce`, `Quiet`; `Solve` inverts `Log`, `Exp`, powers and
  trigonometric functions (giving principal solutions, with a warning);
  `E^(2 Log[x])` simplifies to `x^2`; more integrals (polynomial times
  exponential times sine, rational functions of `E^x`, `Log[x]` times any
  power of `x`).

## Round eight: data and statistics

Lemma reads data files, summarizes them, groups them, fits models and draws
statistical charts. `examples/data-analysis.lnb` works through a real study:
442 diabetes patients (from Efron, Hastie, Johnstone and Tibshirani, "Least
Angle Regression", 2004, as distributed with scikit-learn;
`examples/data/diabetes.csv`),
asking which baseline measurements predict how far the disease progressed a
year later.

```
ds = Import["data/diabetes.csv", "Dataset"]
ds[Mean, "bmi"]
ds[GroupBy["sex"], Mean, "progression"]
ds[Select[#age > 60 &], {"age", "bmi"}]
m = LinearModelFit[Values[Normal[ds[All, {"bmi", "progression"}]]], x, x]
m["ParameterTable"]
Histogram[ds[All, "progression"]]
```

- **Files:** `Import` reads CSV and TSV (numbers as numbers, quoted fields,
  empty cells as `Missing[]`); `"Dataset"` uses the first row as column
  names. `Export` writes CSV and TSV from lists of rows or datasets.
  Relative file names are read from the notebook's folder; `Directory[]` and
  `SetDirectory[...]` change that.
- **Associations:** `<|key -> value, ...|>`, `a[key]`, `Keys`, `Values`,
  `Lookup`, `KeyTake`, `KeyDrop`, `KeySort`, `AssociationThread`,
  `KeyValueMap`; `Map`, `Select`, `Sort` and `Total` work on them; `#name` in
  a pure function is the value of `"name"`.
- **Datasets:** shown as tables; `ds[op1, op2, ...]` queries as in
  Mathematica: `ds[All, "col"]`, `ds[Mean, "col"]`,
  `ds[GroupBy["key"], Mean, "col"]`, `ds[Select[...], {...}]`, `ds[n]`.
- **Statistics:** `Mean`, `Median`, `Variance`, `StandardDeviation`,
  `Quantile` (with Mathematica's parameters), `Quartiles`,
  `InterquartileRange`, `Skewness`, `Kurtosis`, `MeanDeviation`,
  `MedianDeviation`, `CentralMoment`, `GeometricMean`, `HarmonicMean`,
  `RootMeanSquare`, `Standardize`, `Covariance`, `Correlation` (also as
  matrices), `MinMax`, `Commonest`. Exact data give exact answers. A matrix
  is treated as columns.
- **Grouping and counting:** `Tally`, `Counts`, `CountsBy`, `Gather`,
  `GatherBy`, `GroupBy` (with `f -> g` and a reducer), `BinCounts`,
  `DeleteMissing`; operator forms such as `Select[crit]` and `GroupBy[f]`.
- **Models:** `Fit` gives the least-squares expression; `LinearModelFit`
  gives a `FittedModel` with `"ParameterTable"` (estimates, standard
  errors, t-statistics, p-values), `"RSquared"`, `"AdjustedRSquared"`,
  `"FitResiduals"`, `"PredictedResponse"` and more; `model[x]` evaluates it.
- **Charts:** `Histogram` (automatic or given bins, counts, `"Probability"`
  or `"PDF"`, several data sets overlaid), `HistogramList`, `BarChart`
  (from lists, grouped lists or associations, with `ChartLabels` and
  `ChartLegends`), `BoxWhiskerChart` (with `"Outliers"`). Graphics take a
  `Ticks` option.
- Results were cross-checked against NumPy, SciPy and pandas: 1,736 values
  across descriptive statistics on 120 random data sets, group-by
  aggregates, a correlation matrix, histogram counts, a CSV round trip, and
  four regression models (coefficients, standard errors, t-statistics,
  p-values and R²), with no differences.
- Fixed: `Sqrt[0]` (and any exact zero to a fractional power) hung the
  kernel; `Factor` with decimals in a denominator returned `1`.

## Round nine: probability and statistical inference

Lemma now answers "is this difference real, or chance?" The data-analysis
notebook continues with it: the 7-point difference between the sexes is not
significant (Welch's t-test, p = 0.37), the BMI bands differ strongly
(ANOVA, F = 86.7, p < 10^-31), and BMI band is not independent of high or
low progression (chi-square, p < 10^-18).

```
TTest[{group1, group2}, 0, "TestDataTable"]
ANOVA[{{"a", 5.1}, {"a", 4.8}, {"b", 6.2}, ...}]
IndependenceTest[{categories1, categories2}, "ContingencyTable"]
MeanCI[data, ConfidenceLevel -> 0.99]
InverseCDF[StudentTDistribution[10], 0.975]
RandomVariate[NormalDistribution[5, 2], 1000]
```

- **Distributions:** `NormalDistribution`, `StudentTDistribution`,
  `ChiSquareDistribution`, `FRatioDistribution`, `ExponentialDistribution`,
  `UniformDistribution`, `BinomialDistribution`, `PoissonDistribution`, with
  `PDF` and `CDF` (formulas, as in Mathematica, that evaluate for numbers),
  `InverseCDF` and `Quantile`, `Mean`, `Variance`, `StandardDeviation`,
  `Median`, and `RandomVariate` (single values, lists or arrays). Moments that
  do not exist come out `Indeterminate` or `Infinity`.
- **Tests:** `TTest` (one sample against a mean, or two samples; Welch's test
  unless `VerifyTestAssumptions -> {"EqualVariance" -> True}`), `PairedTTest`,
  `ANOVA` (one-way, from `{group, value}` pairs or a list of samples),
  `CorrelationTest` (Pearson), `IndependenceTest` (Pearson correlation for
  numbers, Pearson's chi-square on the contingency table for categories).
  A test gives its p-value; ask for `"TestStatistic"`, `"TestData"`,
  `"TestDataTable"`, `"DegreesOfFreedom"`, `"TestConclusion"` or `All`.
  `AlternativeHypothesis -> "Less"` or `"Greater"` gives one-sided tests;
  `SignificanceLevel` sets the level used in the conclusion.
- **Confidence intervals:** `MeanCI`, `MeanDifferenceCI` (with
  `ConfidenceLevel` and `EqualVariances`), and for fitted models
  `"ParameterConfidenceIntervals"` and `"ParameterConfidenceIntervalTable"`.
- **Special functions:** `Erf`, `Erfc`, `InverseErf`, `InverseErfc`,
  `GammaRegularized`, `BetaRegularized`, `Beta`, `LogGamma`; `Piecewise` now
  evaluates and plots.
- Cross-checked against SciPy: 614 values (PDF, CDF and quantiles of the
  eight families at many points, the special functions, one- and two-sample,
  paired and one-sided t-tests, ANOVA, correlation and chi-square tests,
  confidence intervals, and goodness-of-fit tests on samples from
  `RandomVariate`), none different. The earlier cross-checks still pass.

## Not yet

More distributions (gamma, beta, log-normal, multivariate), nonparametric tests (Mann–Whitney, Kruskal–Wallis), `NonlinearModelFit`, `PieChart`, JSON import, `DSolve` for linear equations with variable coefficients other than
the cases above (Airy, Bessel and Legendre equations, which need special
functions), Riccati equations, higher-order systems, partial differential
equations; `NDSolve` methods for stiff systems (they run slowly) and
differential-algebraic equations; event location (`WhenEvent`); integrals
with no elementary answer (`E^(-x^2)`, `Sin[x^2]`; use `NIntegrate`) and some
that need a substitution the integrator does not try (`x Sqrt[x + 1]`,
`x/(1 + x^4)`, `x^5 E^(x^2)`); `Solve` giving every branch of inverse
functions (`ConditionalExpression` with `C[1]` in the integers); `Apart` with
symbolic parameters; `Abs` and `Sign` in limits; arbitrary-precision `N`;
typing 2D math in input cells; PNG export; animation (`Animate`); legends for contour and density plots; `LUDecomposition`,
`JordanDecomposition` and exact singular value decompositions.

## Round ten: programming

The math has always been built-in functions of one language, so your own
functions mix freely with it. This round adds what's needed to write real
programs in that language, not just notebook cells.

Code in files, and packages:

```
Get["mycode.wl"]                       (* or << mycode.wl: run a file of code *)
Needs["Stats`Tools`"]                  (* load Stats/Tools.wl once *)
Needs["Stats`Tools`", "scripts/Stats/Tools.wl"]
```

A package file looks like Mathematica's:

```
BeginPackage["Stats`Tools`"]
summary::usage = "summary[list] gives the count, mean and standard deviation."
Options[summary] = {Digits -> 2};
Begin["`Private`"]
summary[x_List, OptionsPattern[]] := ... OptionValue[Digits] ...
End[]
EndPackage[]
```

Lemma has a single global context: `BeginPackage`, `Begin`, `End` and
`EndPackage` are accepted and recorded (`$Packages`, `$Context`), but a
package's private helper functions are visible everywhere, so give them
distinct names.

Scripts. `lemma-console script.wl args...` runs a file without the In/Out
display: only `Print` output appears, messages go to standard error with the
file and line (`analyze.wl:12: Power::infy: ...`), `$ScriptCommandLine` holds
the script name and arguments, and `Exit[n]` ends it with exit code n (a
syntax error exits with 1). `lemma-console -code "expr"` prints one result.
[`examples/scripts/analyze.wl`](../examples/scripts/analyze.wl) loads a CSV,
summarizes a column with the `Stats`Tools`` package, and exports its outliers:

```
cd examples/scripts
lemma-console analyze.wl ../data/diabetes.csv bmi
```

Usage messages and information: `f::usage = "..."`, `?f` (usage,
definitions, options and attributes), `Information[f]`, your own messages
with `f::tag = "Value `1` is too big."` and `Message[f::tag, x]`.

Options for your own functions: `Options[f] = {name -> default, ...}`, a
definition with `OptionsPattern[]` reads them with `OptionValue[name]`;
`SetOptions` changes the defaults.

Patterns: `p..` (`Repeated`, one or more) and `p...` (`RepeatedNull`), with
`Repeated[p, n]` and `Repeated[p, {min, max}]`; `x : patt` names a pattern.

`Reap` and `Sow` collect values while a computation runs, by tag:
`Reap[Do[If[PrimeQ[n], Sow[n, "prime"], Sow[n, "other"]], {n, 20}], _, Rule]`.

`Trace[expr]` lists every step of an evaluation, with argument evaluations
nested as in Mathematica; `Trace[expr, form]` keeps only the steps that match
`form`. Long traces stop after 20,000 steps.

`Manipulate[expr, {u, min, max}, {{v, init, "label"}, min, max, step},
{w, {choice1, choice2}}]` draws sliders and choice buttons above the result;
moving them re-evaluates `expr` and redraws it (in the browser version too).

Also new: `Pick`, `Chop`, and arithmetic on associations with the same keys.

Not yet: `Compile`, true package contexts, `Dynamic`, debugging breakpoints.

## Round eleven: real-world data

Real data has dates in it, lives in spreadsheets and databases, and comes in
more than one table. [`examples/co2-analysis.lnb`](../examples/co2-analysis.lnb)
works through 44 years of weekly CO2 readings from Mauna Loa with all of it,
and [`examples/sql.lnb`](../examples/sql.lnb) shows the SQL functions.

Dates. A CSV column of ISO dates (`2001-12-29`) comes in as dates, and dates
sort, compare (`<`, `Max`), group and plot:

```
DateObject[{2024, 2, 29}]              (* Thu 29 Feb 2024 *)
DateObject["March 5, 2024"]            (* also "2024-03-05", "3/5/2024" *)
DatePlus[d, {1, "Month"}]              (* 31 Jan + 1 month = 29 Feb *)
DateDifference[d1, d2, "Year"]         (* or {"Year", "Month", "Day"} *)
DateRange[d1, d2, {1, "Week"}]
DateValue[d, "Month"], DayName[d], DateString[d, "ISODate"], DateList[d]
AbsoluteTime[d], UnixTime[d], FromAbsoluteTime[t], Now, Today, LeapYearQ
DateListPlot[{{date, value}, ...}]     (* several series, Missing[] skipped *)
```

Dates run from 100 million years before 1900 to 100 million after.

Time series: `MovingAverage[v, n]`, `MovingMedian[v, n]`,
`ExponentialMovingAverage[v, a]`, `Ratios`, `Differences`.

Excel files (`.xlsx`, and reading `.xls`, `.xlsb`, `.ods`):

```
Import["sales.xlsx"]                   (* every sheet's rows *)
Import["sales.xlsx", "Sheets"]         (* the sheet names *)
Import["sales.xlsx", {"Data", "2024"}] (* one sheet, by name or number *)
Import["sales.xlsx", {"Dataset", 1}]   (* first row as column names *)
Export["out.xlsx", ds]                 (* a Dataset: bold header row, frozen *)
Export["out.xlsx", {"Summary" -> table, "Raw" -> ds}]   (* several sheets *)
```

Dates in cells come in as dates and go out as Excel dates; empty cells are
`""` in rows and `Missing[]` in a Dataset. The browser version reads and
writes Excel files too (upload one with File > Upload Data File).

SQL databases (SQLite; desktop only), with Mathematica's DatabaseLink
functions:

```
conn = OpenSQLConnection[JDBC["SQLite", "sales.db"]]    (* or JDBC["SQLite(Memory)"] *)
SQLExecute[conn, "SELECT region, SUM(units) FROM sales GROUP BY region"]
SQLExecute[conn, "SELECT * FROM sales WHERE units > `1`", {10}]   (* bound safely *)
SQLExecute[conn, query, "ShowColumnHeadings" -> True]
SQLExecute[conn, query, "Dataset"]      (* Lemma extra: a Dataset *)
SQLInsert[conn, "sales", {"region", "units"}, {{"West", 12}, {"East", 7}}]
SQLInsert[conn, "sales", ds]            (* Lemma extra: a whole Dataset *)
SQLTableNames[conn], SQLColumnNames[conn, "sales"], CloseSQLConnection[conn]
```

`NULL` comes back as `Null` (`Missing[]` in a Dataset), ISO date text as
dates. Parameters are passed to SQLite separately from the query, so a value
can never change what the query does.

Joins: `JoinAcross[a, b, "key"]` joins two tables (lists of associations or
Datasets) on rows whose keys agree; the key may be `{"k1", "k2"}` or
`"ka" -> "kb"`, and a fourth argument `"Left"`, `"Right"` or `"Outer"` keeps
unmatched rows, with `Missing[]` in the other table's columns.

Pivot tables are two `GroupBy`s: `ds[GroupBy["decade"], GroupBy["season"],
Mean, "co2"]` shows decades down and seasons across.

Also new: `list[[All, "col"]]` takes a column from a list of associations
and `assoc[[2]]` is the second value, as in Mathematica; `Mod[m, n, d]`;
dates in notebook output; and data is no longer rebuilt each time it is used,
so a formula that refers to a big table row by row runs more than 20 times faster
and in a fraction of the memory.

Cross-checks: `validation/check_realdata.py` compares 5,695 answers with
Python's datetime and dateutil (400 random dates moved, differenced and
named), pandas (CO2 monthly and yearly means, rolling and exponential
averages, all four joins, a pivot table), openpyxl (a random three-sheet
workbook read and written back) and sqlite3 (the CO2 table written by Lemma,
six queries with parameters and NULLs); none differ.

Not yet: time zones, `TimeSeries` objects, other databases (MySQL,
PostgreSQL), SQL in the browser version, `PivotTable`-style totals rows.

## Round twelve: data at scale

A real business's data runs to a million rows, so this round made Lemma fast
and lean enough for that, then used it on one.
[`examples/retail-analysis.lnb`](../examples/retail-analysis.lnb) analyzes
every sale of a UK online gift shop over two years: 1,067,371 invoice lines
read from a 43 MB Excel workbook. It covers data quality, cleaning, revenue by
month and year, countries and products, order sizes, how concentrated sales
are, cohort retention, RFM customer segments, and returns. The whole notebook
runs in about 75 seconds on the full data.

Speed and memory, measured on the same machine before and after:

| On the retail data | Before | After |
|---|---|---|
| Memory to hold one year's sheet (525,461 rows) | 2,076 MB | 497 MB |
| Grouping 805,000 lines into 36,969 invoices | 66 s | 2.5 s |
| Using a big table in a formula (`Length[ds]`) | 0.42 s | 0.02 s |
| A cleaning-to-segments pipeline on all 1,067,371 rows | 104 s, 1.9 GB | 29 s, 1.2 GB |

The changes behind them:

- Importing a table shares repeated cells: a column's `"Country" ->
  "United Kingdom"` is one object, not 485,852 copies.
- Every value takes 32 bytes rather than 56 (exact fractions, rare in data,
  now live behind a pointer).
- A big table that is plain data is checked once and remembered, not
  rescanned each time it is used.
- `GroupBy`, `Association`, `DeleteDuplicates` and the data check find keys
  by hashing, not by searching, and the kernel's own tables use a fast hash.

New functions, all with Mathematica's syntax:

```
TakeLargest[assoc, 5], TakeSmallest, TakeLargestBy[list, f, n], TakeSmallestBy
MaximalBy[list, f], MinimalBy, CountDistinct, Ordering, Rescale
AssociationMap[f, keys], Merge[{a1, a2}, Total], MapThread, Inner, Split, SplitBy
MatrixPlot[m]                      (* heat maps: a cohort table, say *)
```

String patterns, for cleaning text. They work in `StringMatchQ`,
`StringCases`, `StringCount`, `StringReplace`, `StringSplit`, `StringTrim`,
`StringContainsQ`, `StringStartsQ` and `StringEndsQ`, with `IgnoreCase ->
True`:

```
StringMatchQ[code, DigitCharacter.. ~~ ___]        (* starts with digits *)
StringCases["x=1, y=22", k : LetterCharacter ~~ "=" ~~ v : DigitCharacter.. :> k -> ToExpression[v]]
StringReplace[s, d : DigitCharacter.. :> "<" <> d <> ">"]
StringMatchQ[s, RegularExpression["\\d{4}-\\d{2}"]]
```

Pattern pieces: text, `_`, `__`, `___`, named parts (`x_`, `x : p`), `~~`,
`|`, `..`, `...`, `DigitCharacter`, `LetterCharacter`, `WhitespaceCharacter`,
`WordCharacter`, `StartOfString`, `EndOfString`, `StartOfLine`, `EndOfLine`,
`WordBoundary`, `NumberString`, `CharacterRange`, `Except[class]`,
`Shortest`, `RegularExpression`. Also `DigitQ`, `LetterQ`, `UpperCaseQ`,
`LowerCaseQ`, `StringPadLeft`, `StringPadRight`, `StringRiffle`, and
`IntegerString[n, base, length]`.

Also fixed: `Lookup[assoc, Key[{a, b}]]` (a list as a key), `StringSplit`
now keeps empty pieces between separators (`"a::b"` gives `{"a", "", "b"}`),
and a table wider than the notebook scrolls sideways instead of wrapping.
The notebook moved to egui 0.38.

Cross-check: `validation/check_retail.py` redoes the whole analysis in pandas
from the same workbook and compares 6,548 numbers: the cleaning counts, every
month's revenue, every country, the top products before and after returns,
the two cancelled bulk orders net of returns, order statistics, the concentration curve, all 300 cells of the retention
table, and each of the 5,852 customers' recency, frequency, spend, scores and
segment. None differ.

One difference from Mathematica to know: a `Dataset` query whose result is
not a table (a column, or one value per group) gives a plain list or
association, where Mathematica keeps a `Dataset`. So `Normal` of such a
result gives a list of rules (as `Normal` of any association does); use the
association directly instead.

The retail notebook is desktop only: the browser version does not carry the
43 MB workbook, though it can read it if you upload it.

Not yet: string patterns with conditions (`_?LetterQ`, `/;`) or a name used
twice; `PivotTable`-style totals; a `Dataset` that stays a `Dataset` through
every query.

## Round thirteen: predictive modeling

Lemma now fits and checks predictive models.
[`examples/churn-model.lnb`](../examples/churn-model.lnb) uses the same retail
data as round twelve to ask a question a business would pay to answer: which
customers will order again next quarter? From each of the 5,224 customers'
history before 1 September 2011 it builds recency, tenure, orders, spend,
products and country, and labels whether they ordered in the next three
months. Then it fits a logistic regression to see what matters, holds back 30%
of customers to test a classifier on, compares it with simple rules, ranks the
customers least likely to return, and finds four customer groups with k-means,
shown on their principal components. It runs in about 45 seconds.

Logistic regression, with the statistics of `LinearModelFit`:

```
lm = LogitModelFit[data, {x1, x2}, {x1, x2}]     (* data rows end in a 0/1 response *)
lm["ParameterTable"]      (* estimates, standard errors, z-statistics, p-values *)
lm[2.5]                   (* the fitted probability *)
lm["BestFitParameters"], lm["ParameterConfidenceIntervals"], lm["CovarianceMatrix"]
lm["Deviance"], lm["NullDeviance"], lm["AIC"], lm["BIC"], lm["LogLikelihood"]
lm["LikelihoodRatioStatistic"], lm["LikelihoodRatioIndex"]   (* McFadden's R² *)
lm["CoxSnellPseudoRSquared"], lm["NagelkerkePseudoRSquared"]
lm["PredictedResponse"], lm["DevianceResiduals"], lm["LinearPredictor"]
```

Perfectly separated data (where the estimates run off to infinity) gives a
`LogitModelFit::sep` message rather than a wrong answer.

Classifiers and how good they are:

```
c = Classify[train, Method -> "LogisticRegression"]
c = Classify[Dataset[train] -> "Buys"]           (* predict one column from the rest *)
c[x], c[{x1, x2}], c[x, "Probabilities"], c[x, "Probability" -> "yes"]
cm = ClassifierMeasurements[c, test]
cm["Accuracy"], cm["ConfusionMatrix"], cm["ConfusionMatrixPlot"]
cm["Precision"], cm["Recall"], cm["F1Score"], cm["Specificity"]
cm["AreaUnderROCCurve"], cm["ROCCurve"], cm["MeanCrossEntropy"]
```

Training data take Mathematica's forms: `{x -> class, ...}`,
`{xs} -> {classes}`, `<|class -> {xs}, ...|>`, or a dataset (or list of
associations) `-> "column"`. An example can be a number, a list, or an
association whose values are numbers or text. Numbers are standardized and
text is one-hot encoded; a missing value counts as the column's mean.

Splitting data, clusters and components:

```
SeedRandom[1]; {train, test} = TakeDrop[RandomSample[data], Round[0.7 Length[data]]]
RandomChoice[list, n]                         (* with replacement *)
FindClusters[data, 4], FindClusters[data -> labels, 4], ClusteringComponents[data, 4]
PrincipalComponents[m], PrincipalComponents[m, Method -> "Correlation"]
Log10, Log2, Boole
```

How Lemma's versions differ from Mathematica's, on purpose:

- `Classify` has one method, logistic regression with a ridge penalty
  (`Method -> {"LogisticRegression", "L2Regularization" -> 1}` is the
  default). It does not search among methods, so the answer is reproducible
  and explainable. It matches scikit-learn's `StandardScaler` followed by
  `LogisticRegression(C = 1/λ)`.
- `FindClusters` and `ClusteringComponents` use k-means (k-means++ seeding,
  ten starts, the best kept) and need the number of clusters. Mathematica
  picks one itself; Lemma asks, because the number of groups is a choice the
  analyst should make and defend.
- Results with random steps repeat exactly after `SeedRandom`, but are not
  the numbers Mathematica would draw.

Cross-check: `validation/check_models.py` builds random problems and compares
1,504 numbers with statsmodels and scikit-learn. 40 logistic fits against
statsmodels' `Logit` (estimates, errors, p-values, deviances, AIC/BIC,
pseudo-R²); 30 classifiers against scikit-learn's pipeline (every probability,
accuracy, log loss, the confusion matrix, precision, recall, F1 and AUC);
15 k-means problems, where each answer must be a stable clustering within 1%
of scikit-learn's best (Lemma's are within 0.16%, and better in one); and 15
PCAs, equal up to sign. None differ.

Also fixed: `ConstantArray` and `RandomChoice` with billions of elements now
give a message instead of stopping the program, `Log10[0]` is `-Infinity`,
and a plot's y-axis label no longer runs off the left edge.

Like the retail notebook, the churn notebook is desktop only, since it reads
the 43 MB workbook, though the browser version can read it if you upload it.

Since 0.13.1, functions that build lists (`Table`, `Array`, `ConstantArray`,
`Range`, the random-number functions and others) refuse more than 50 million
elements with a `toolong` message rather than run the computer out of memory.
`Sum` over a huge numeric range uses its closed form, and says so when it has
none instead of trying to add the terms one by one.

Not yet: other `Classify` methods (trees, nearest neighbours, boosting),
`Predict`, cross-validation, and choosing the number of clusters
automatically.

## Round fourteen: forecasting

Lemma now fits time-series models and forecasts with them.
[`examples/forecast.lnb`](../examples/forecast.lnb) uses the retail data
once more: standing on 1 September 2011, it forecasts weekly revenue through
the autumn rush from the 92 weeks before, compares a seasonal ARIMA with
models that ignore the season and with "the same week last year", and checks
the forecasts and their 95% prediction limits against what happened. It runs
in about 30 seconds.

Processes, in Mathematica's form, with a constant c first when there is one:

```
ARProcess[{a1, a2}, v]            (* x[t] = a1 x[t-1] + a2 x[t-2] + e[t], Var[e] = v *)
MAProcess[{b1}, v]                (* x[t] = e[t] + b1 e[t-1] *)
ARMAProcess[c, {a1}, {b1}, v]
ARIMAProcess[{a1}, d, {b1}, v]    (* the ARMA process of the d-th differences *)
SARMAProcess[{a1}, {b1}, {s, {alpha1}, {beta1}}, v]
SARIMAProcess[{a1}, d, {b1}, {s, {alpha1}, D, {beta1}}, v]
RandomFunction[process, {n}]      (* a simulated path: a list of n values *)
CorrelationFunction[process or data, {hmax}], PartialCorrelationFunction[...]
```

Fitting, forecasting and diagnostics:

```
m = TimeSeriesModelFit[data]                              (* ARIMA, orders chosen *)
m = TimeSeriesModelFit[data, {"ARIMA", {1, 1, 1}}]
m = TimeSeriesModelFit[data, {"SARIMA", 12}]              (* seasonal, orders chosen *)
m = TimeSeriesModelFit[data, {"SARIMA", {{1, 0, 0}, {0, 1, 1}, 52}}]
m["Process"], m["ParameterTable"], m["ErrorVariance"], m["AIC"], m["BIC"], m["AICc"]
m["CandidateSelectionTable"], m["FitResiduals"], m["LjungBoxValues"]
m[t]                                   (* the data at t, or a forecast beyond the end *)
m["PredictionLimits"][t]               (* 95% limits; ConfidenceLevel -> 0.9 for others *)
TimeSeriesForecast[m, {13}]            (* {t, forecast} pairs, t a date for dated data *)
TimeSeriesForecast[process, data, {n}]
AutocorrelationTest[data, k]           (* Ljung-Box p-value; also "BoxPierce" *)
```

The families are "AR", "MA", "ARMA", "ARIMA", "SARMA" and "SARIMA"; each
order can be a number, `Automatic`, a list or a span of numbers to choose
among. Data can be a list of numbers or `{date, value}` pairs spaced evenly in
days or months; then forecasts carry dates, and a model can be evaluated at a
date. `Method -> {"SelectionCriterion" -> "BIC"}` chooses by BIC instead of
AIC (AIC tends to choose bigger models).

How the fitting works, and how it differs from Mathematica:

- Estimates maximize the exact Gaussian likelihood of the differenced series
  (a Kalman filter on the state-space form), as statsmodels' `ARIMA` does; a
  constant (the mean) is included only when nothing is differenced.
  Standard errors come from the outer product of the score vectors. Forecasts
  and prediction limits account for the uncertainty in the filter's last
  state, which matters when the model is near a unit root.
- Orders that are `Automatic` are searched over a grid (p, q up to 3, or up
  to 2 with seasonal terms, which go up to 1), not by Mathematica's stepwise
  search; d comes from the KPSS test and the seasonal difference from the
  seasonal strength (over 0.64), as R's `auto.arima` does, and models with a
  root within 1% of the unit circle are passed over. Lemma may therefore
  choose a different model than Mathematica would.
- `RandomFunction` and `TimeSeriesForecast` return lists, not `TemporalData`
  objects, which Lemma does not have.
- The likelihood does not depend on the data's units. statsmodels' default
  start for differenced models does: on data in the hundreds of thousands it
  reports a different seasonal fit than on the same data in thousands (found
  while building the forecast notebook, and checked in the validation).

Cross-check: `validation/check_forecast.py` compares 1,511 numbers with
statsmodels: 42 ARIMA and seasonal ARIMA fits (log-likelihood, every
coefficient within 2% of its standard error, standard errors, AIC, BIC, AICc,
residuals, 12 forecasts and their prediction limits), forecasts from given
processes, sample and theoretical autocorrelations and partial
autocorrelations, and the Ljung-Box and Box-Pierce tests. Where Lemma found a
higher likelihood than statsmodels (2 fits), statsmodels' own likelihood
function confirms it at Lemma's estimates. None differ.

Also new: `DateListPlot` puts only as many date labels on the axis as fit,
at even steps of months; `Now` uses the jiff library for the local time zone
(chrono is no longer maintained); and a test's message for an unknown
property now names the function (`TTest::nprop`).

Not yet: GARCH, exponential smoothing (Holt-Winters), regression with ARIMA
errors, and missing values in time series.

## Round fifteen: the user's manual

The manual lives in `docs/manual`: fifteen guide chapters (`chapters/`) and
eighteen function-reference pages (`reference/`), in Markdown. `build.py`
(Python, standard library only) turns them into a website and a PDF:

- **Every example is run.** Each ```` ```lemma ```` block goes through the
  console; the output shown is Lemma's own, graphics included (exported as
  SVG). A guide chapter runs in one session, like a notebook; each reference
  example runs in a session of its own. Block classes mark the exceptions:
  `noeval` (shown, not run), `nocheck` (random or timing output), `noweb`
  (needs a file the web version lacks), `messages` (expects a message) and
  `unevaluated` (an unevaluated result is the point).
- **Outputs are locked.** `examples.lock.json` records every output, and
  `build.py check` (in CI) fails if one changes, if an example sends an
  unexpected message or comes back unevaluated, or if any name in `Names[]`
  lacks a reference entry. `build.py update` accepts the changes.
- **Pages.** Pandoc makes one HTML page per chapter with a side menu,
  client-side search, an A to Z list of functions, and inline names linked to
  their entries; each example has a **Try it** link that opens it in the web
  version (`#lnb=` in the address carries the notebook). The PDF is set with
  XeLaTeX in TeX Gyre Pagella, justified, with internal links.
- The Web workflow builds both and publishes them at `/lemma/manual/`.

`Names[]` and `Names["patt"]` were added to list the built-in and defined
symbols (696 built-ins).

Writing an example for every function was an audit of the whole system.
These gaps were found and fixed along the way (each covered by
`kernel/tests/manual.rs`):

- Sin/Cos/Tan/Cot/Sec/Csc of a multiple of Degree are exact when the angle is a multiple of 15 degrees (Sin[30 Degree] = 1/2); others stay, as in Mathematica
- Floor[x, a] and Ceiling[x, a] (multiples of a)
- RandomInteger, RandomReal and RandomChoice take dimensions {m, n, ...}
- RandomChoice[weights -> list, n] draws in proportion to the weights
- Zeta at negative integers (Zeta[-1] = -1/12); Gamma at negative half-integers and Factorial at half-integers ((1/2)! = Sqrt[Pi]/2)
- NextPrime[n, k] (the k-th prime after n); GCD and LCM of fractions
- ExpandAll expands denominators too, as Mathematica does
- FindRoot solves systems: FindRoot[{eqns}, {{x, x0}, {y, y0}}] (Newton's method with the exact Jacobian and step halving)
- D of a Piecewise function differentiates each piece
- Arithmetic on series: sums, products, powers and quotients of SeriesData (s^2, 1/s, s + O[x]^3), and O[x] is a series
- NIntegrate does multiple integrals: NIntegrate[f, {x, a, b}, {y, c, d}], inner limits may depend on x
- Total[list, n] and Total[list, Infinity]; Differences[list, n]; Subsets[list, k], Subsets[list, {k}] and {kmin, kmax}
- Subsets of four or more elements now come in Mathematica's order ({a, b}, {a, c}, {a, d}, {b, c}, ...); before, {b, c} came before {a, d}
- assoc[key] = value changes or adds a key of an association held in a variable
- CharacterRange["a", "f"] evaluates to the list of characters (it still works in string patterns)
- Unevaluated[expr] as an argument passes expr unevaluated (Length[Unevaluated[1 + 2]] is 2), and comes back if nothing applies
- Replace[expr, rules, levelspec] (n, {n}, {m, n}, Infinity, All)
- Two definitions with the same left side but different conditions (f[x_] := a /; x > 0 and f[x_] := b /; x < 0) are both kept; the second used to replace the first
- Operator forms MatchQ[patt], FreeQ[patt] and StringMatchQ[patt]
- FileNames[patt, dir] lists files in another folder
- Exact quantiles and medians of exponential, uniform and t distributions (Median[ExponentialDistribution[2]] = Log[2]/2)
- IndependenceTest[v1, v2] (Mathematica's form) as well as IndependenceTest[{v1, v2}]
- LinearModelFit takes IncludeConstantBasis -> False (a fit through the origin, with the uncentered R², as in Mathematica)
- NestWhileList
- First and Last of an association give values, as in Mathematica (they gave rules)
- ToUpperCase, ToLowerCase, StringLength, StringReverse and Characters are Listable

## The web version

The same kernel and notebook, compiled to WebAssembly and running in the
browser page, with no server. It is built and published by
`.github/workflows/web.yml` on every push to `main`.

- The kernel runs in the page and evaluates one queued cell per frame, so the
  notebook stays responsive between cells. A single long evaluation can't be
  aborted (Alt+. works only on the desktop); reload the page to stop it.
- Files live in memory: the example data is built in, File > Upload Data File
  adds your own, `Import` reads them, `Export` writes there, and File >
  Download File saves any of them to your computer.
- File > Download Notebook saves the notebook as a `.lnb` file, which opens
  in the desktop version too; File > Open from Your Computer loads one.

## Planned: physics and chemistry

Not scheduled yet.

- **Units:** `Quantity[9.8, "Meters"/"Seconds"^2]`, arithmetic that carries
  units through, `UnitConvert`, and dimension checks that catch adding metres
  to seconds. Everything below builds on this, and so will the planned
  Mathcad-style front end, which works in units throughout.
- **Physical constants:** the CODATA values published by NIST, as quantities.
- **Special functions physics needs:** Bessel, Legendre, Hermite, spherical
  harmonics. These also unlock the `DSolve` cases listed above.
- **Vector calculus:** `Grad`, `Div`, `Curl` and `Laplacian` in Cartesian,
  cylindrical and spherical coordinates.
- **Chemistry:** the periodic table as a dataset (`ElementData`), molar mass
  from a formula, balancing reactions (a null-space problem the linear-algebra
  round already solves) and stoichiometry.

Mathematica's coverage of these fields rests on Wolfram's curated knowledge
base. Lemma will cover the self-contained parts (units, constants, element
properties) rather than try to rebuild that database.
