# Lemma

A symbolic mathematics system with a Wolfram-style language, written in Rust.

- **Round one:** the kernel (parser, evaluator, pattern matcher, exact
  arithmetic, about 200 built-in functions) and a notebook window.
- **Round two:** polynomial algebra (Expand, Factor, Together, Apart,
  Simplify), derivatives, and equation solving (Solve, NSolve, FindRoot).

## Build and run

From `E:\Programming\lemma`:

```
cbr
cd target\release
lemma.exe
```

`cbr` is the usual `cargo build --release`. It builds two programs:

| Program | What it is |
|---|---|
| `lemma.exe` | The notebook window. Pass a file to open it: `lemma.exe ..\..\examples\tour.lnb` |
| `lemma-console.exe` | A text front end. Run it with no arguments for an `In[1]:=` prompt, or give it a file of input lines: `lemma-console.exe test.m` |

Ready-built copies of both are in `prebuilt\` if you want to try Lemma before building.

Run the test suite with `cargo test`.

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

- A cell can hold several lines. Each line is one input and gets its own `Out[n]`.
  A line ending in `;` produces no output.
- The kernel runs on its own thread, so the window stays responsive during
  long computations, and `Print` output appears while a loop is still running.
- Colouring in input cells: symbols Lemma doesn't know are blue (a misspelt
  function name stands out), pattern variables like `x_` are green, comments grey.
- Messages such as `Power::infy` appear in orange above the result.
- Notebooks are saved as `.lnb` files (plain JSON: inputs, labels and outputs).
  `examples\tour.lnb` is a short tour of the language, `examples\algebra.lnb`
  of the round-two algebra. Open them with File > Open, or give the full path:
  `lemma.exe E:\Programming\lemma\examples\algebra.lnb`.

## The language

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
- **Lists:** `Part` (including `[[2;;5]]` and part assignment), `Map`, `Apply`,
  `Select`, `Cases`, `Fold`, `Nest`, `Sort`, `Transpose`, matrix `Dot`, and more.
- **Number theory:** `FactorInteger` (Pollard rho), `PrimeQ` (Miller-Rabin),
  `Prime`, `PowerMod`, `ChineseRemainder`, `EulerPhi`, `Fibonacci`, ...
- **Strings:** `<>`, `StringReplace`, `StringSplit`, `ToString`, `ToExpression`, ...
- **Output forms:** `FullForm`, `InputForm`, `MatrixForm`, `TableForm`.
- `$RecursionLimit` (1024) and `$IterationLimit` (4096) stop runaway definitions.

### Round two: algebra, calculus, equations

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

### Round three: calculus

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

Not yet: integrals with no elementary answer (`E^(-x^2)`, `Sin[x^2]`; use
`NIntegrate`), integrands like `1/(x^4 + 1)` whose denominator has irreducible
factors of degree 3 or more; `Solve` for equations with `Sin`, `Log` and the
like; `Apart` with symbolic parameters; `Abs` and `Sign` in limits;
arbitrary-precision `N`; typeset 2D output; plotting.

## Source layout

```
kernel/            the kernel library (lemma_kernel)
  src/expr.rs        expression type and canonical ordering
  src/parse.rs       Wolfram-syntax tokenizer and parser
  src/eval.rs        evaluation loop, attributes, assignment, scoping
  src/pattern.rs     pattern matcher (backtracking, Flat/Orderless)
  src/format.rs      output text: StandardForm-like, InputForm, FullForm
  src/num.rs         exact and machine arithmetic helpers
  src/builtins/      built-in functions by area
  src/algebra/       polynomials, factoring, rational functions,
                     derivatives, Solve and numerical roots
  tests/             regression tests (cargo test)
notebook/          the notebook window (eframe/egui)
console/           the text front end
examples/          sample notebooks (tour.lnb, algebra.lnb)
```

Big-number arithmetic uses the `dashu` crates (MIT/Apache licensed).
