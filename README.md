# Lemma

A symbolic mathematics system with a Wolfram-style language, written in Rust.
This is round one: the kernel (parser, evaluator, pattern matcher, exact
arithmetic, about 200 built-in functions) and a notebook window.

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
  `examples\tour.lnb` is a short tour.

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
  in Mathematica's term order. `Expand`, `Factor`, `D` and `Solve` arrive in round two.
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

Not yet: complex arithmetic beyond `I` powers, arbitrary-precision `N`,
typeset 2D output, plotting, and the symbolic algebra and calculus functions.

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
  tests/kernel.rs    regression tests
notebook/          the notebook window (eframe/egui)
console/           the text front end
examples/tour.lnb  sample notebook
```

Big-number arithmetic uses the `dashu` crates (MIT/Apache licensed).
