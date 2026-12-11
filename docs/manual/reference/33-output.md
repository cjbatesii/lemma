# Output forms

A form changes how a result is shown, not what it is. In the notebook,
results are typeset as two-dimensional mathematics (Mathematica's
StandardForm): fractions with a bar, raised exponents, radical signs,
matrices in brackets. The text console and this manual show the same results
as text, in the form you would type them. Right-click a result in the
notebook to copy it as text or as LaTeX.

### StandardForm
The notebook's usual typeset form, with function names and square brackets
as you type them (`Sin[x]`). Asking for it explicitly is only needed inside
other forms.

```lemma
StandardForm[x^2/3 + Sqrt[y]]
```

### TraditionalForm
Textbook notation in the notebook: sin²(x), |x|, tan^−1^(x), binomial
coefficients and conjugate bars. The console shows it as text.

```lemma
TraditionalForm[Sin[x]^2 + ArcTan[x] + Abs[y]]
```

### InputForm
One line of text that can be typed back in as input: strings keep their
quotes, and machine numbers show all their digits.

```lemma
InputForm[x^2/3 + Sqrt[y]]
InputForm[{"a", 1/3., Pi}]
```

### TeXForm
LaTeX source for an expression, ready for a paper or a slide.

```lemma
TeXForm[x^2/3 + Sqrt[y]]
TeXForm[HoldForm[Integrate[f[x], {x, 0, 1}]]]
TeXForm[MatrixForm[{{1, 2}, {3, 4}}]]
```

### MatrixForm
A matrix or vector in rows and columns, between brackets.

```lemma
MatrixForm[{{1, 2}, {3, 4}}]
MatrixForm[{1, 2, 3}]
```

### TableForm
A list of lists as a table, without brackets.

```lemma
TableForm[{{"x", "x^2"}, {1, 1}, {2, 4}, {3, 9}}]
```

### Other forms
See [FullForm](29-language.html#ref-FullForm), which shows the internal form;
[HoldForm](29-language.html#ref-HoldForm), which shows an expression without
evaluating it; and [Style](31-graphics.html#ref-Style), for styled text in
graphics.

```lemma
HoldForm[1 + 1] == 2
```
