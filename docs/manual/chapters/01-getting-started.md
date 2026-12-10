# Getting started

Lemma reads the Wolfram Language, the language of Mathematica, and runs it in
a notebook: a document of cells, each holding some input and, once it has
been evaluated, the output. This chapter shows how to get Lemma, how the
notebook works, and what a first session looks like.

## Three ways to run Lemma

**In a browser.** The web version at
<https://cjbatesii.github.io/lemma/> runs the whole of Lemma inside the page;
nothing is sent to a server. It opens on a worked data analysis, and the
File menu has more examples. It can read files you upload and offers results
as downloads. It is the quickest way to try the examples in this manual: the
**Try it** link above each one opens it there.

**On Windows.** Each release on the
[releases page](https://github.com/cjbatesii/lemma/releases) has a zip file
with `lemma.exe` (the notebook), `lemma-console.exe` (a text prompt) and the
example notebooks. Unzip it anywhere and run `lemma.exe`; there is nothing
to install.

**From the source.** With [Rust](https://www.rust-lang.org/tools/install)
installed, on Windows, macOS or Linux:

```
git clone https://github.com/cjbatesii/lemma
cd lemma
cargo run --release -p lemma -- examples/tour.lnb
```

`cargo run --release -p lemma-console` gives the text prompt instead.

## The notebook

A notebook is a column of cells. Click in a cell, type, and press
**Shift+Enter**: Lemma evaluates the cell, shows the output underneath, and
moves on to a new cell below. **Ctrl+Enter** evaluates a cell and stays in
it. A cell can hold several lines; each line that ends without a semicolon
shows its result, so ending a line with `;` hides an output you do not need.

The menus:

| Menu | What it holds |
|---|---|
| File | New (Ctrl+N), Open (Ctrl+O), Open Example, Save (Ctrl+S), Save As (Ctrl+Shift+S) |
| Cell | Insert Cell Below (Alt+Enter) or Above, Delete Cell (Ctrl+Shift+D), Move Cell Up or Down (Alt+Up, Alt+Down) |
| Evaluation | Evaluate Cell, Evaluate in Place, Evaluate Notebook, Abort Evaluation (Alt+.), Delete All Output, Restart Kernel, Typeset Output |
| Help | About Lemma |

Evaluation happens in a separate *kernel* that remembers everything defined
so far: a variable set in one cell can be used in any later one. **Abort
Evaluation** stops a long calculation; **Restart Kernel** forgets every
definition and starts afresh. With **Typeset Output** on, results are drawn
as mathematics (fractions, roots, matrices) rather than as plain text.

Notebooks are saved as `.lnb` files, which are plain JSON: they can be kept
in version control and read by other programs. Relative file names, such as
`"data/diabetes.csv"`, are read from the folder the notebook is saved in.

## A first session

Arithmetic is exact unless you ask otherwise. Fractions stay fractions and
roots stay roots:

```lemma
2^100
1/3 + 1/6
Sqrt[72]
```

`N` gives a numerical value. Numbers are computed in double precision (about
16 digits) and shown to six significant digits; `InputForm` shows them in
full:

```lemma
N[Pi]
N[10^20/3]
InputForm[N[Pi]]
```

Functions are written with capital letters and square brackets, and their
arguments are separated by commas. Lists are written in braces, and most
functions work on every element of a list at once:

```lemma
Table[Sin[k Pi/6], {k, 0, 6}]
Sqrt[{1, 4, 9, 16}]
```

Symbols without a value stay symbolic, so algebra comes for free:

```lemma
Expand[(x + 1)^5]
Factor[x^4 - 1]
D[x^3 Sin[x], x]
Integrate[x Exp[-x], {x, 0, Infinity}]
```

A function of your own is a pattern and a definition. The underscore in `x_`
means "anything, called `x`":

```lemma
f[x_] := x^2 + 1
f[3]
f /@ {1, 2, a}
```

Pictures are one function call away:

```lemma
Plot[{Sin[x], Cos[x]}, {x, 0, 2 Pi}, PlotLegends -> {"sin", "cos"}]
```

And data work happens in the same notebook. This reads the 442-patient
diabetes study that comes with Lemma and averages the disease's progression
by sex:

```lemma
ds = Import["data/diabetes.csv", "Dataset"];
Length[ds]
ds[GroupBy["sex"], Mean, "progression"]
```

## The text prompt and scripts

`lemma-console` is the same kernel at a text prompt. Typed input is
evaluated line by line, with numbered `In` and `Out` lines as in Mathematica.
Given a file, it runs it as a script instead: `lemma-console analyze.wl
data.csv` runs `analyze.wl`, and the script can read its arguments from
`$ScriptCommandLine`. The chapter on [programming](12-programming.html)
covers scripts and packages.

## Getting help

This manual is the main help. In it:

- the **guide** chapters teach one area each, with worked examples;
- the **function reference** has an entry for every built-in function;
- every name in `code font` that is a built-in links to its entry.

Lemma also explains its own errors. Messages name the function and say what
went wrong:

```{.lemma .messages}
1/0
Take[{1, 2, 3}, 5]
```

Where Lemma differs from Mathematica, the reference says so. The chapter
[Lemma and Mathematica](14-differences.html) collects the differences in one
place.
