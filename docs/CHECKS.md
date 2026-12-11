# Bug and security checks

Lemma is checked for bugs and security problems on a schedule as well as on
every commit. This page says what runs, and keeps a log of each review and
what it found.

## What runs automatically

| When | Check | What it catches |
|---|---|---|
| Every push | `cargo test` on Linux and Windows | Regressions in anything a test covers |
| Every push | Cross-checks against NumPy, SciPy, pandas, SymPy, Python's datetime, openpyxl and sqlite3, including the million-row retail analysis (`validation/run_all.py`) | Wrong answers |
| Every push | Clippy, Rust's linter; correctness lints fail the build | Code that is very likely a bug |
| Every push | The manual's 594 examples run and compared with their recorded outputs; every built-in must be documented (`docs/manual/build.py check`) | Changed answers, and documentation that has gone out of date |
| Weekly, and when dependencies change | `cargo audit` against the RustSec advisory database | Dependencies with known vulnerabilities |
| Weekly | Fuzzing (`validation/fuzz.py`), with a fresh random seed each week | Inputs that crash or hang the kernel |
| Weekly | Dependabot | Outdated dependencies, proposed as pull requests |

The fuzzer feeds Lemma about 3,450 inputs per run: hand-picked edge cases
(division by zero, empty lists, huge numbers, broken syntax, missing files),
every example notebook, and 3,000 mutations, each replaying a notebook up to
one line and then garbling that line so the damage meets real data. A crash
fails the run; an input slower than 20 seconds is reported as a warning,
since a big symbolic computation can legitimately take that long and the
notebook can abort it.

## Security model

- **No network, no shell, no deletion.** The kernel never opens a network
  connection, never runs other programs, and never deletes files. There is no
  `unsafe` code in the project.
- **Files.** `Import` reads and `Export` writes wherever a path points, like
  Mathematica's. A notebook from someone else could therefore overwrite a
  file *if you evaluate it*. Opening a notebook never evaluates anything;
  read an untrusted notebook before running it.
- **Databases.** `SQLExecute` runs the SQL it is given on the database it
  opened, as any SQL client does, so a statement can change or drop tables
  in that file. Values passed as parameters (`` `1` ``, `` `2` ``) are bound
  by SQLite, never pasted into the query text, so data can't inject SQL.
  SQLite itself is C code compiled into the desktop app (through `rusqlite`);
  the weekly audit covers it with the Rust crates.
- **Saving.** Notebooks are written to a temporary file and then renamed, so
  a crash mid-save can't leave a half-written notebook.
- **Crashes.** The notebook catches an internal error in one evaluation and
  reports it, rather than losing the session.
- **The web version** runs entirely inside the browser's sandbox. It has no
  server and makes no network requests; uploaded files stay in the page's
  memory and are gone when the tab closes. `Export` there writes to that
  memory, never to the disk.

## Review log

### 11 December 2026, round fifteen (the user's manual)

Writing the manual meant running an example of every one of the 696
built-in functions, 594 examples in all, and reading each output against
what Mathematica gives. It found 26 groups of gaps and wrong answers, all fixed and
listed in the reference ("Round fifteen"), with regression tests in
`kernel/tests/manual.rs`. The ones that gave wrong answers rather than no
answer:

| Finding | Severity | Status |
|---|---|---|
| A second conditional definition with the same pattern (`f[x_] := a /; x > 0`, then `f[x_] := b /; x < 0`) silently replaced the first. | Bug (wrong answer) | Fixed: both are kept |
| `Subsets` of four or more elements came out of order ({b, c} before {a, d}). | Bug (wrong order) | Fixed, and `Subsets[list, {k}]` added |
| `First` and `Last` of an association gave rules, not values. | Bug (incompatibility) | Fixed |
| `ExpandAll` left denominators unexpanded. | Bug (incompatibility) | Fixed |
| `D` of a `Piecewise` function differentiated its conditions as well as its pieces. | Bug (wrong answer) | Fixed |
| `NextPrime[n, k]` ignored k. | Bug (wrong answer) | Fixed |

The manual's own checks now run on every push (a new CI job): every
example's output must match the lock file, no example may send an unexpected
message or come back unevaluated, and every name in `Names[]` must have a
reference entry. After the fixes: all tests pass, clippy is clean, the
cross-checks show 0 differences, and the fuzzer finds no crashes in 3,573
cases (seed 1515).

### 2 December 2026, first review

Scope: the whole codebase at version 0.9.0, plus the new automated checks.

| Finding | Severity | Status |
|---|---|---|
| `NIntegrate[1/x, {x, 0, 1}]` crashed the kernel: the integrator sorted error estimates with a comparison that panics on NaN. The same pattern appeared in 13 other places (sorting in statistics, charts, plots, eigenvalues, ODE output). | Bug (crash) | Fixed in all 14 places |
| A forced linear system with complex eigenvalues, `DSolve[{x'[t] == c - y[t], y'[t] == x[t] + y[t]}, ...]`, hung for minutes. Cause: a single pattern such as `c_?NumberQ` in a long sum tried every one of the 2^n sub-sums; Simplify's trigonometric rules hit this. | Bug (hang) | Fixed: in sums or products of more than 8 terms, such a pattern tries each term and the whole rest. Now 11 seconds, and the answer was checked by substituting it back. |
| `Chop` did not exist, though numerical work needs it. | Missing feature | Added |
| `Orthogonalize` of a 3×3 matrix containing a symbol takes over 20 seconds (the symbolic expressions grow very large). | Performance | Known; abortable in the notebook |
| Clippy flagged hand-typed values of Euler's constant and the golden ratio. They were correct, but now use Rust's built-in constants. | Style | Fixed |
| `cargo audit`: no known vulnerabilities in the 422 dependencies. Four are marked unmaintained (`ttf-parser`, used by egui for fonts; `zbus_names`, `zvariant` and `zvariant_derive`, used by egui for Linux screen-reader support). | Advisory | No action available; they will change when egui updates |
| Code review of file, process and network access: no shell execution, no network, no deletion, no `unsafe`; notebooks are never evaluated on opening. | — | No issues |

All four regressions are covered by `kernel/tests/robustness.rs`. After the
fixes: all tests pass, the cross-checks still show 0 differences, and the
fuzzer finds no crashes in 3,254 cases.

**Same day, first automated run.** The scheduled job's fuzzer, with a new
random seed (1796200667), found one more crash within minutes:
`DSolve[#y'[x] == y[x], y[x], x]` reached variation of parameters with no
solution basis and indexed an empty list. Fixed, with a regression test;
the same seed now runs clean. Dependabot opened its first four update
pull requests (eframe 0.37, rfd 0.18, and two GitHub Actions), all passing CI.

### 6 December 2026, round ten (programming)

New code paths were added to the fuzzer: 37 edge cases for packages,
`Get`, `Needs`, options, `Reap`/`Sow`, `Trace`, `Manipulate` and the new
syntax (`::`, `..`, `?`, `<<`), plus the new example notebook in the
mutation pool. 3,255 cases: no crashes. A new cross-check runs the example
script from the command line on every column of the dataset and compares
its output with pandas (124 values, 0 differences), and checks exit codes.
Found and fixed while testing: `x : patt` was read as an optional argument
instead of a named pattern; `Pick` was missing; definitions with a compound
right-hand side printed back without their parentheses.
The first scheduled fuzz run after the round, with a fresh seed
(1796590365), found an older crash: an empty iterator list, as in
`Sum[f, {}, ...]`, was indexed. Fixed with a regression test. The same run
also showed that the Windows test threads' 2 MB stack is too small for the
recursion-limit test once the evaluator gained Trace support, so CI now gives
test threads 64 MB (the apps run the kernel on 512 MB).

### 6 December 2026, round eleven (real-world data)

The round added three file-format libraries: `calamine` (reading Excel and
OpenDocument), `rust_xlsxwriter` (writing Excel) and `rusqlite` (SQLite,
including SQLite's own C code). Before anything was pushed, `cargo audit`
found 19 advisories in the versions first chosen: crafted `.xls`, `.xlsb`
and `.ods` files could make calamine panic or allocate without limit, the
bundled SQLite had a CVE, and the zip and XML parsers underneath had
path-traversal, symlink and memory issues. All three were moved to current
releases (calamine 0.40, rust_xlsxwriter 0.105, rusqlite 0.43), which clears
every one; the audit reports no vulnerabilities.

The fuzzer gained 69 edge cases for dates, time series, Excel, SQL and joins,
and both new notebooks joined its mutation pool. Its first run found five
crashes, all fixed with regression tests:

| Found | Cause | Fix |
|---|---|---|
| `DateObject[{10^20, 1, 1}]`, `DatePlus[d, {10^18, "Month"}]`, `FromAbsoluteTime[1.*^308]`, `FromUnixTime[-10^30]` | Calendar arithmetic overflowed 64-bit integers | Dates are limited to 100 million years either side of 1900; beyond that they stay unevaluated |
| A garbled CO2 notebook line put the whole 2,284-row table into each of 2,225 rows | Every use of a value holding a table re-evaluated and copied the whole table: 200 rows took 4.4 s and 1.6 GB, and the full case ran out of memory | Data that can only evaluate to itself is now returned as it is: the same 200 rows take 0.18 s and 13 MB |

The data shortcut is checked so it can never change an answer: a symbol
inside the data that later gets a value, an association with a repeated key,
a date out of range, and a redefined `List` all still take the ordinary route
(tests in `kernel/tests/realdata.rs`). Its first version also made two old
fuzz cases slow (`Nest[{#} &, 1, 100000]`), by rescanning deep nests at every
level; deep nests now take the ordinary route, and those cases are fast again.

After the fixes: 81 tests pass, the six cross-checks show 0 differences in
8,355 comparisons (5,695 of them new: dates against Python's datetime and
dateutil, time series, joins and pivots against pandas, Excel against
openpyxl, SQL against sqlite3), and three fuzz runs with different seeds
(8,589 cases) find no crashes.

### 7 December 2026, round twelve (data at scale)

This round's dependency changes are `regex` (new, for string patterns),
eframe and egui 0.36 to 0.38, and rfd 0.17 to 0.18; the last two were the
open Dependabot proposals, checked in the running notebook before being
taken. The audit also caught two advisories published the day before in
`serde_json`, which reads notebook files: a crafted `.lnb` could overflow the
stack while being parsed. It moved to 1.0.157, and the audit again reports
no vulnerabilities. The two GitHub Actions bumps Dependabot proposed
(checkout and setup-python to v7) were applied too.

The new code paths gained 79 fuzzer edge cases (ranking, string patterns,
`MapThread` and friends, `MatrixPlot`). The retail notebook joined the
mutation pool on a 1,000-row sample of each sheet, since replaying the full
workbook thousands of times would take days. Three runs with different seeds
(8,817 cases) found no crashes. One input was slow: a garbled line that left
a variable undefined, so `Correlation` ran on 442 symbolic values. That is
the known slow case from round eleven (symbolic correlation grows with the
cube of its length), and the notebook can abort it.

Measuring Lemma on a million rows turned up three faults beyond plain
slowness, all fixed with tests:

| Found | Cause | Fix |
|---|---|---|
| A new module answered for every function name, so `LinearModelFit` stopped working | Its dispatcher returned "handled" for names it did not know | It now answers only for its own names; the test suite caught this before it shipped |
| `Lookup[assoc, Key[{a, b}]]` gave the default | `Key[...]` was not unwrapped for list keys | Unwrapped in the shared lookup |
| Hashing told `0.` and `-0.` apart while equality did not | Raw bit patterns were hashed | Equal reals hash alike, so grouping can rely on hashing |

After the fixes: 88 tests pass, and the seven cross-checks show 0
differences in 14,903 comparisons, 6,548 of them new (the retail analysis
redone in pandas from the same workbook).

### 7 December 2026, round thirteen (predictive modeling)

No Rust dependencies were added this round: logistic regression, k-means and
PCA are written in the kernel on its existing linear algebra. The Python
cross-checks gained statsmodels 0.15.0 and scikit-learn 1.9.1 as reference
libraries (validation only; they are not part of Lemma). The audit reports no
vulnerabilities. It did report two new notices: `pin-project-lite` 0.2.18
(used by egui on Linux) had been yanked, so it moved to 0.2.19; and `chrono`,
which Lemma uses for date arithmetic, is now marked unmaintained
(RUSTSEC-2026-0543). That notice is informational, with no known flaw and no
fixed version to move to; replacing `chrono` is a self-contained job for a
later round, since the date code goes through a few helper functions.

The new functions gained 53 fuzzer edge cases (degenerate and separated
logistic fits, one-class and mismatched training data, unknown classes,
empty test sets, k-means with more clusters than distinct points, PCA of a
single row or constant columns), and the churn notebook joined the mutation
pool on the 1,000-row retail sample, where every customer falls before the
cutoff and the fits meet one-class data. Three runs with different seeds
(10,479 cases) found no crashes in Lemma. One case was killed by the test
machine running out of memory while three fuzzers each built a
1,000,000,000-character string at once; alone it passes, using 1.9 GB. One
mutation was slow: the known symbolic `Correlation` case.

The edge cases turned up three faults, all fixed with tests:

| Found | Cause | Fix |
|---|---|---|
| `RandomChoice[{1}, 10^12]` and `ConstantArray[1, 10^12]` stopped the program | They tried to allocate the whole result | Above 50 million elements they give a message, as `Range` already did |
| `Log10[0]` gave `-Infinity/Log[10]` | `Log10[x]` became `Log[x]/Log[10]` before the infinity was simplified | `Log10[0]` and `Log2[0]` give `-Infinity` directly |
| A bad `"L2Regularization"` or an unknown class in `c[x, "Probability" -> class]` returned unevaluated with no message | No message was written for those cases | Each now says what is wrong |

Checking the churn notebook in the window also showed a plot's y-axis label
running off the left edge when it is wider than the tick labels (the ROC
curve's "true positive rate"); the layout now leaves room for it. And
`FindClusters[data -> labels, k]`, Mathematica's form for clustering labels by
their data, was added when the tests found it missing.

After the fixes: 93 tests pass, clippy's notes on the new code are style lints of kinds the
codebase already has (index loops in numeric code), and
the eight cross-checks show 0 differences in 16,407 comparisons, 1,504 of
them new (logistic regression against statsmodels; classifiers, k-means and
PCA against scikit-learn).

### 8 December 2026, follow-up review (0.13.1)

Prompted by a crash seen but not followed up in the round-thirteen review
(`Table[1, {10^12}]`), this pass swept every function that builds a list for
the same fault, cleared the clippy backlog, and ran the fuzzer again. It found
four wrong answers and five kinds of crash or hang, all present before this
round and all now fixed with tests:

| Found | Cause | Fix |
|---|---|---|
| `Table`, `Array`, `RandomReal`, `RandomInteger`, `RandomVariate`, `DiagonalMatrix`, `UnitVector` and `BinCounts` with a trillion elements stopped the program | They built the whole result before checking its size | One shared check refuses more than 50 million elements with a `toolong` message (as `Range` always did); `Table` checks each iterator against the elements it may still build, before building any |
| **Wrong answer:** `Sum[i, {i, 10^30}]` gave 0 and `Product[i, {i, 10^30}]` gave 1 | An iterator count beyond 2^63 became zero steps | Huge numeric sums use the closed form (the exact 60-digit answer here); with none, `Sum` and `Product` give a message and stay unevaluated. `Do` with such a count now really loops, as in Mathematica, and can be stopped |
| **Wrong answer:** `N[Sum[1/i^2, {i, 1, 10^20}]]` gave 46.63, not 1.645 | `N` turned the order of `HarmonicNumber[n, 2]` into 2.0, which was read as order 1 | The order is read correctly; generalized harmonic numbers of real argument evaluate through the Hurwitz zeta (checked against mpmath). `HarmonicNumber[5, 1/2]`, which gave 137/60, now stays unevaluated |
| **Wrong answer:** `Range[10][[1 ;; 10 ;; 2]]` gave `{1, 2}` | `a ;; b ;; c` was parsed as a span inside a span, and `Part` had no steps | It parses as `Span[a, b, c]`; `Part` and part assignment take steps, including negative ones and `;; ;; -1` to reverse |
| `list[[1 ;; {}]]` crashed (fuzzer) | A span ending in an empty list was indexed | Such a span is refused |
| `Orthogonalize` of a 3 × 3 matrix with one symbol never finished (fuzzer) | Each vector was normalized before the next projection, nesting square roots, and every symbolic entry was simplified | Gram–Schmidt projects on the unnormalized vectors and simplifies only exact numeric results; a fully symbolic 3 × 3 takes 0.3 s. Exact results are unchanged, and a complex example now comes out simplified |
| `BarChart[<||>]` crashed (fuzzer) | No data sets, and the first was indexed | Returns unevaluated |

Clippy: the 120 warnings (all style, none flagged as a likely bug) are
cleared, 60 by clippy's own fixes (reviewed) and the rest by hand: negated
comparisons that deliberately catch NaN now say so with `is_nan()`, long types
got names, and the arithmetic methods on the complex type keep their names
with a note. One lint, `needless_range_loop`, is allowed for the kernel: the
matrix code indexes several arrays with the same i and j, as the formulas do,
and iterator chains would make it harder to check. CI now fails on any clippy
warning, so new ones cannot pile up. (A new Rust release can add lints; if one
turns CI red with no code change, that is the cause.)

After the fixes: 98 tests pass; clippy reports nothing; the eight
cross-checks show 0 differences in 16,407 comparisons. The fuzzer ran seven
times (24,683 cases) as the fixes went in; its three crash or hang findings
are in the table, and the last run, on the final build with 43 more edge
cases for everything above, found nothing. The only other slow case was the
known symbolic `Correlation` one. The audit still reports no vulnerabilities.

### 8 December 2026, round fourteen (forecasting)

Dependencies: `chrono` (marked unmaintained, RUSTSEC-2026-0543) is replaced
by `jiff` 1.1, used only to read the local time for `Now`; `jiff` reads the
system time zone on Linux, macOS and Windows. The audit now reports no
vulnerabilities and the four older notices only (unmaintained font and Linux
desktop crates under the window toolkit). statsmodels was already among the
validation libraries; nothing else was added.

The new time-series functions gained 36 fuzzer edge cases (empty, constant
and enormous series; impossible orders and periods; explosive and
non-invertible processes; dates of uneven spacing; forecasts of zero or a
billion steps), and the forecast notebook joined the mutation pool on the
1,000-row retail sample, where most weeks are empty. The edge cases and the
new tests found three faults before release, all fixed:

| Found | Cause | Fix |
|---|---|---|
| `TimeSeriesForecast[..., {0}]` stopped the program | The step range 1 to 0 underflowed | Fewer than one step gives a message |
| `TimeSeriesModelFit[Range[20], {"SARIMA", 400}]` never finished | A 400-step season gave a state of about 800 numbers, filtered at every step | A season at least as long as the data is refused; candidates whose state is longer than the data (or 200) are skipped |
| A bad `ConfidenceLevel` returned unevaluated without a word | No message was written | It says what is wrong |

Checking the new code against statsmodels also showed one thing about
statsmodels itself: its default start for differenced models (an
"approximately diffuse" variance of one million) makes the fit depend on the
data's units once the numbers run into the hundreds of thousands. On the
retail weekly revenue it gives a seasonal error variance of 6.6 × 10^8; on the
same data in thousands of pounds, scaled back, 9.708 × 10^8, which is the
exact value and Lemma's. Lemma's likelihood of the differenced series has no
such dependence, and the cross-check now verifies that multiplying the data by
10,000 leaves Lemma's coefficients unchanged.

Two older display faults were fixed: `DateListPlot` crowded up to twelve
date labels into a 400-pixel axis, where they overlapped (it now fits the
count to the width, at even steps of months), and a hypothesis test's message
for an unknown property was named after the test's description
(`T test::nprop`) instead of the function (`TTest::nprop`).

After the fixes: 107 tests pass; clippy reports nothing (it caught five
NaN-guard and style lapses in the new code first, under the new rule that
fails the build on any warning); the nine cross-checks show 0 differences in
17,918 comparisons, 1,511 of them new; and three fuzz runs (10,719 cases) found
no crashes, the one slow case being the known symbolic `Correlation` one.
