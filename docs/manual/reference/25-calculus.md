# Calculus

## Derivatives

### D
`D[f, x]` is the derivative of f with respect to x. `D[f, {x, n}]` is the
n-th derivative, and `D[f, x, y, ...]` a mixed partial derivative. The usual
rules apply (sum, product, quotient, chain), with the derivatives of all the
elementary functions; functions Lemma does not know are left as `f'[x]`.

```lemma
D[x^x, x]
D[Sin[x y], x, y]
D[x^5, {x, 3}]
D[f[x]^2, x]
D[{x^2, Log[x]}, x]
```

### Derivative
`f'` is `Derivative[1][f]`, and `f''` is `Derivative[2][f]`. They work for
your own functions and built-in ones, and give pure functions when no
argument is supplied.

```lemma
g[x_] := x^3 - 2 x
g'[2]
g''[x]
Sin'
Derivative[2][h][x]
```

## Integrals

### Integrate
`Integrate[f, x]` is an antiderivative (without the constant);
`Integrate[f, {x, a, b}]` is a definite integral, and
`Integrate[f, {x, a, b}, {y, c, d}]` a multiple integral. As in
Mathematica, the first iterator is the outermost, so the limits of y may
depend on x.

The integrator handles rational functions (partial fractions, giving `Log`
and `ArcTan` terms), substitution, integration by parts, powers of
trigonometric functions, exponentials times sines and cosines, polynomials
times exponentials and logarithms, and square roots of quadratics. Definite
integrals are found from the antiderivative's limits at the endpoints, with a
check for poles inside the interval.

```lemma
Integrate[x E^x, x]
Integrate[E^x Sin[x], x]
Integrate[1/(x^3 + 1), x]
Integrate[1/(1 + x^2), {x, -Infinity, Infinity}]
Integrate[x y, {x, 0, 1}, {y, 0, x}]
```

An integral with no elementary antiderivative, or one the integrator does not
find, is returned unevaluated; `NIntegrate` gives its value. An integral that
diverges gives a message:

```{.lemma .messages}
Integrate[E^(-x^2), x]
Integrate[1/x, {x, -1, 1}]
```

### NIntegrate
`NIntegrate[f, {x, a, b}]` computes a definite integral numerically by
adaptive Gauss–Kronrod quadrature. Infinite limits are allowed, and more
iterators give a multiple integral, the first outermost.

```lemma
NIntegrate[E^(-x^2), {x, -Infinity, Infinity}]
NIntegrate[Sin[x]/x, {x, 0, 10}]
NIntegrate[Exp[-x^2 - y^2], {x, -Infinity, Infinity}, {y, -Infinity, Infinity}]
```

## Sums and products

### Sum
`Sum[f, {i, a, b}]` adds f for i from a to b (in steps of 1, or of s with
`{i, a, b, s}`); `{i, n}` means 1 to n, and `{i, {v1, v2, ...}}` takes the
values given. Several iterators give a multiple sum.

Sums with a symbolic or infinite upper limit are found in closed form for
polynomials (Faulhaber's formulas), geometric series, `1/i^p` (giving `Zeta`
and `HarmonicNumber`), the exponential series and telescoping rational
functions.

```lemma
Sum[i, {i, 1, 100}]
Sum[i^2, {i, 1, n}]
Sum[1/i^2, {i, 1, Infinity}]
Sum[x^i/i!, {i, 0, Infinity}]
Sum[1/(i (i + 1)), {i, 1, n}]
Sum[i j, {i, 3}, {j, i}]
```

### Product
`Product[f, {i, a, b}]` multiplies, with the same iterators as `Sum`.

```lemma
Product[i, {i, 1, 10}]
Product[x - i, {i, 1, 3}]
Product[1 - 1/i^2, {i, 2, 10}]
```

## Series and limits

### Series
`Series[f, {x, x0, n}]` is the power series of f about x0 up to order n,
with an `O` term for the rest. Laurent series (negative powers) and series at
`Infinity` work too, and `Log` terms appear where they are needed.

```lemma
Series[Tan[x], {x, 0, 7}]
Series[Exp[x], {x, 1, 3}]
Series[Exp[x]/x, {x, 0, 2}]
Series[Sqrt[1 + x], {x, 0, 3}]
```

### SeriesData, O
A series is held as `SeriesData[x, x0, {coefficients}, nmin, nmax, den]`,
which prints with an `O[x]^n` term at the end. `O[x]^n` on its own is a
series with no terms. Series can be added, multiplied, divided and raised to
powers, and the result is kept to the order the operands justify.

```lemma
s = Series[Sin[x], {x, 0, 5}];
FullForm[s]
s^2
1/s
s + O[x]^3
```

### Normal
`Normal[series]` drops the `O` term, leaving an ordinary expression. It also
turns an association into a list of rules and a `Dataset` into lists and
associations.

```lemma
Normal[Series[Cos[x], {x, 0, 4}]]
Normal[<|"a" -> 1, "b" -> 2|>]
```

### Limit
`Limit[f, x -> a]` is the limit of f as x approaches a, which may be
`Infinity`. It tries substitution, then the leading term of a series, then
L'Hôpital's rule. `Direction -> "FromBelow"` (or `1`) and `"FromAbove"` (or
`-1`) give one-sided limits; a two-sided limit whose sides disagree is
`Indeterminate`.

```lemma
Limit[Sin[x]/x, x -> 0]
Limit[(1 + 1/x)^x, x -> Infinity]
Limit[1/x, x -> 0, Direction -> "FromBelow"]
Limit[1/x, x -> 0]
```

### Direction
The option of `Limit` that picks a side: `"FromBelow"`, `"FromAbove"`,
`"TwoSided"` (the default), or Mathematica's older `1` and `-1`.

## Piecewise functions

### Piecewise
`Piecewise[{{v1, c1}, {v2, c2}, ...}, default]` is v1 where c1 is true, else
v2 where c2 is true, and so on, else the default (0 if left out). It
evaluates when its conditions do, plots, and differentiates piece by piece.

```lemma
p = Piecewise[{{x^2, x < 0}, {x, x < 1}}, 1];
p /. x -> -3
p /. x -> 1/2
D[p, x]
```

## Differential equations

### DSolve, DSolveValue
`DSolve[eqn, y[x], x]` solves an ordinary differential equation, giving rules
for `y[x]`; asking for `y` instead of `y[x]` gives a pure function that works
at any argument and with `y'`. A list of equations can include initial or
boundary conditions, or be a system. `DSolveValue` gives the solution itself
rather than rules.

`DSolve` handles linear equations with constant coefficients of any order
(right-hand sides by undetermined coefficients or variation of parameters),
first-order linear equations, Cauchy–Euler equations, equations missing `y`
or `x`, and first-order equations that are separable, exact, Bernoulli or
homogeneous. Linear first-order systems with constant coefficients are
solved with the matrix exponential. Every general solution is substituted back
into its equation before it is returned.

```lemma
DSolve[y''[x] + y[x] == Sin[x], y[x], x]
DSolveValue[{y''[x] + 4 y'[x] + 13 y[x] == 0, y[0] == 1, y'[0] == 0}, y[x], x]
DSolve[{x'[t] == y[t], y'[t] == -x[t]}, {x[t], y[t]}, t]
DSolve[y'[x] == y[x]^2, y, x]
```

### C
`C[1]`, `C[2]`, … are the arbitrary constants of a general solution. Replace
them with values to pick one solution:

```lemma
sol = DSolveValue[y'[x] == 2 y[x], y[x], x]
sol /. C[1] -> 5
```

### NDSolve, NDSolveValue
`NDSolve[{eqns}, y, {x, a, b}]` solves an initial value problem numerically
on the interval from a to b, giving rules for `y` as an
`InterpolatingFunction`; `NDSolveValue` gives the function itself. The method
is an adaptive Dormand–Prince 5(4) Runge–Kutta, run both ways from the
initial point. Boundary value problems (conditions at both ends) are solved by
shooting. Systems and higher orders work; a solution that blows up stops with
a message at the singularity.

```lemma
s = NDSolveValue[{th''[t] == -Sin[th[t]], th[0] == 2.5, th'[0] == 0}, th, {t, 0, 20}]
{s[1.], s'[1.]}
sol = NDSolve[{y'[x] == -2 y[x], y[0] == 1}, y, {x, 0, 2}];
y[1.] /. sol[[1]]
Plot[s[t], {t, 0, 20}]
```

```{.lemma .messages}
NDSolve[{y'[x] == y[x]^2, y[0] == 1}, y, {x, 0, 2}]
```

### PrecisionGoal, AccuracyGoal, MaxSteps
Options of `NDSolve`: the relative and absolute error to aim for, in digits
(8 each by default), and the most steps it may take (100,000).

```lemma
f = NDSolveValue[{y'[x] == Cos[x] y[x], y[0] == 1}, y, {x, 0, 10}, PrecisionGoal -> 12, AccuracyGoal -> 12];
f[10.] - Exp[Sin[10.]]
```

### InterpolatingFunction, Interpolation
An `InterpolatingFunction` is a function given by values at points, which
`NDSolve` returns and `Interpolation[data]` builds from `{x, y}` pairs (cubic
between the points, by default). It can be evaluated, differentiated and
plotted.

```lemma
f = Interpolation[{{0, 0}, {1, 1}, {2, 4}, {3, 9}}]
{f[1.5], f'[1.5]}
```
