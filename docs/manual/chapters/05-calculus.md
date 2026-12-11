# Calculus

Lemma differentiates and integrates symbolically, finds limits, series and
closed forms of sums, and falls back on numerical methods where no formula
exists.

## Derivatives

`D[f, x]` differentiates with respect to x, with every rule of the
textbook:

```lemma
D[x^3 + 2 x, x]
D[Sin[x]^2, x]
D[Exp[-x^2/2], x]
D[ArcTan[x/a], x]
D[x^x, x]
```

Higher derivatives and partial derivatives:

```lemma
D[x^5, {x, 3}]
D[x^2 y^3, x, y]
D[Exp[x y], {y, 2}]
```

A function defined with a pattern can be differentiated with a prime, which
gives a function you can evaluate:

```lemma
f[x_] := x^3 - 3 x
f'[x]
f'[2]
Solve[f'[x] == 0, x]
```

The last line finds where the curve is flat, the first step in finding its
maxima and minima. The second derivative tells which is which:

```lemma
f''[x] /. Solve[f'[x] == 0, x]
```

At x = −1 the second derivative is negative (a maximum), at x = 1 positive (a
minimum).

The gradient of a function of several variables is a list of partial
derivatives:

```lemma
g = x^2 y + Sin[y];
{D[g, x], D[g, y]}
```

## Integrals

`Integrate[f, x]` finds an antiderivative; `Integrate[f, {x, a, b}]` a
definite integral:

```lemma
Integrate[x^2 Sin[x], x]
Integrate[1/(x^2 - 1), x]
Integrate[Log[x], {x, 1, E}]
Integrate[Exp[-x], {x, 0, Infinity}]
Integrate[1/(1 + x^2), {x, -Infinity, Infinity}]
```

Differentiating an antiderivative should give back the integrand, which is a
good habit when an integral matters:

```lemma
F = Integrate[x/(x^2 + 2 x + 5), x]
Simplify[D[F, x]]
```

Multiple integrals take one iterator per variable, outermost first; the
inner limits can depend on the outer variable. This is the area of the
triangle under y = x between 0 and 1, and the volume under a paraboloid over
the unit square:

```lemma
Integrate[1, {x, 0, 1}, {y, 0, x}]
Integrate[x^2 + y^2, {x, 0, 1}, {y, 0, 1}]
```

Some integrals have no elementary antiderivative, the bell curve's among
them. `NIntegrate` computes their values:

```lemma
NIntegrate[Exp[-x^2], {x, 0, 1}]
NIntegrate[Sin[x^2], {x, 0, Sqrt[2 Pi]}]
NIntegrate[1/Sqrt[x], {x, 0, 1}]
```

The last integrand is infinite at 0, but the integral is finite, and the
adaptive method finds it.

## Limits

`Limit` finds the value an expression approaches:

```lemma
Limit[Sin[x]/x, x -> 0]
Limit[(1 + 1/n)^n, n -> Infinity]
Limit[(x^2 - 4)/(x - 2), x -> 2]
Limit[x Log[x], x -> 0]
```

A limit that depends on the side of approach needs a `Direction`; without
one, a limit whose two sides disagree is `Indeterminate`:

```lemma
Limit[1/x, x -> 0, Direction -> "FromAbove"]
Limit[1/x, x -> 0, Direction -> "FromBelow"]
Limit[1/x, x -> 0]
```

## Series

`Series` expands a function in powers of x − x0; `Normal` drops the order
term to give a polynomial approximation:

```lemma
Series[Exp[x], {x, 0, 5}]
Series[Log[1 + x], {x, 0, 4}]
Series[1/(1 - x)^2, {x, 0, 4}]
approx = Normal[Series[Cos[x], {x, 0, 6}]]
{approx /. x -> 0.5, Cos[0.5]}
```

Series can be combined, and Lemma tracks how many terms are still correct:

```lemma
s = Series[Sin[x], {x, 0, 7}];
s^2 + Series[Cos[x], {x, 0, 7}]^2
1/s
```

The first result is the identity sin² + cos² = 1 holding term by term; the
second is the Laurent series of csc x.

A picture shows how a series approximates its function near the point and
departs from it further away:

```lemma
Plot[Evaluate[{Sin[x], Normal[Series[Sin[x], {x, 0, 3}]], Normal[Series[Sin[x], {x, 0, 7}]]}], {x, -2 Pi, 2 Pi}, PlotRange -> {-2, 2}, PlotLegends -> {"sin x", "order 3", "order 7"}]
```

## Sums and products

`Sum` adds a finite or infinite series, in closed form when it can:

```lemma
Sum[k, {k, 1, n}]
Sum[k^3, {k, 1, n}] // Factor
Sum[1/2^k, {k, 0, Infinity}]
Sum[1/k^2, {k, 1, Infinity}]
Sum[x^k/k!, {k, 0, Infinity}]
```

When there is no closed form, a numerical sum of many terms, or `N` of the
partial sums, shows how a series behaves:

```lemma
Sum[1/k^3, {k, 1, 1000}] // N
Zeta[3] // N
```

`Product` multiplies:

```lemma
Product[k, {k, 1, 10}]
Product[(1 - 1/k^2), {k, 2, 100}]
```

## A worked example: the arc length of a parabola

The length of the curve y = x² from 0 to 1 is the integral of
√(1 + y′²):

```lemma
y = x^2;
integrand = Sqrt[1 + D[y, x]^2]
L = Integrate[integrand, {x, 0, 1}]
N[L]
NIntegrate[integrand, {x, 0, 1}]
```

The exact answer and the numerical one agree.
