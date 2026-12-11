# Output and formatting

Lemma computes with expressions and shows them in a *form*. The notebook's
form is typeset mathematics; the console's is one-dimensional text that can be
typed back in. Other forms give the internal structure, LaTeX for papers, or
tables.

## Typeset output in the notebook

In the notebook, results are drawn as mathematics: fractions with a bar,
raised exponents, radical signs, sums and integrals with their limits,
matrices in brackets, and π, e, i and ∞ as symbols. The style follows
Mathematica's StandardForm, keeping function names and brackets as typed,
`Sin[x]`. Long results break into lines at + and − signs and commas.

**Evaluation > Typeset Output** switches typesetting off, showing every
result as text. Right-click any result for **Copy** (the text form, which
can be pasted back as input) or **Copy as LaTeX**.

This manual shows results as the console does, as text.

## The forms

`InputForm` is text that can be typed back in: strings keep their quotes and
machine numbers show every digit:

```lemma
InputForm[{"Ann", 2/3, 1/3.}]
```

`FullForm` shows the expression's structure, every operator written as a
function. It answers questions such as why a pattern does not match:

```lemma
FullForm[x - y]
FullForm[1/x]
FullForm[Sqrt[x]]
```

`x - y` is `Plus[x, Times[-1, y]]`, so a rule for `Subtract` would never
apply; and `1/x` is a power, which is why `Cases[expr, Power[_, -1]]` finds
denominators.

`TraditionalForm` gives textbook notation in the notebook, sin²(x) rather
than `Sin[x]^2`, |x| for `Abs[x]` and tan^−1^(x) for `ArcTan[x]`.

`TeXForm` gives LaTeX source, ready to paste into a paper:

```lemma
TeXForm[Integrate[Exp[-x^2/2], x] // HoldForm]
TeXForm[(a + b)^n/Sqrt[x^2 + 1]]
TeXForm[Series[Exp[x], {x, 0, 3}]]
```

`MatrixForm` and `TableForm` lay out lists in rows and columns:

```lemma
MatrixForm[{{1, 2, 3}, {4, 5, 6}}]
TableForm[Table[{n, n^2, n!}, {n, 1, 6}]]
```

A form only affects how the result looks. The value underneath is unchanged,
so `%` after a `MatrixForm` result is still a list of lists, but a form
wrapped around a value stays in the expression if you store it; apply forms
at the end, when showing a result, not to values you will compute with.

## Showing work without evaluating it

`HoldForm` displays an expression without evaluating it, which is useful for
an equation's two sides:

```lemma
HoldForm[Integrate[x^2, {x, 0, 1}]] == Integrate[x^2, {x, 0, 1}]
```

## Numbers in output

Machine numbers are shown to six significant digits, very large and small
ones with a power of ten. `Round[x, 0.01]` rounds for display; `N[x]` turns
exact results into decimals:

```lemma
{N[Pi], N[10^-8 Pi], N[10^12 Pi]}
Round[N[Pi], 0.01]
N[1/7]
InputForm[N[1/7]]
```

## Text and messages

`Print` writes a line of text while a computation runs; `Echo` shows a value
and passes it on. Messages appear above the result, in orange in the
notebook, and say which function sent them:

```lemma
Print["The answer is ", 6 7, "."]
Total[Echo[Range[5]]]
```

```{.lemma .messages}
Sqrt[4, 2]
Part[{1, 2, 3}, 5]
```
