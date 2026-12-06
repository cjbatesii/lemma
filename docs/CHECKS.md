# Bug and security checks

Lemma is checked for bugs and security problems on a schedule as well as on
every commit. This page says what runs, and keeps a log of each review and
what it found.

## What runs automatically

| When | Check | What it catches |
|---|---|---|
| Every push | `cargo test` on Linux and Windows | Regressions in anything a test covers |
| Every push | Cross-checks against NumPy, SciPy, pandas and SymPy (`validation/run_all.py`) | Wrong answers |
| Every push | Clippy, Rust's linter; correctness lints fail the build | Code that is very likely a bug |
| Weekly, and when dependencies change | `cargo audit` against the RustSec advisory database | Dependencies with known vulnerabilities |
| Weekly | Fuzzing (`validation/fuzz.py`), with a fresh random seed each week | Inputs that crash or hang the kernel |
| Weekly | Dependabot | Outdated dependencies, proposed as pull requests |

The fuzzer feeds Lemma about 3,250 inputs per run: hand-picked edge cases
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
- **Saving.** Notebooks are written to a temporary file and then renamed, so
  a crash mid-save can't leave a half-written notebook.
- **Crashes.** The notebook catches an internal error in one evaluation and
  reports it, rather than losing the session.
- **The web version** runs entirely inside the browser's sandbox. It has no
  server and makes no network requests; uploaded files stay in the page's
  memory and are gone when the tab closes. `Export` there writes to that
  memory, never to the disk.

## Review log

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
