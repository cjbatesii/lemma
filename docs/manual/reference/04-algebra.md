# Algebra

Polynomials and rational functions are worked on exactly, in any number of
variables. Anything that is not arithmetic, such as `Sin[x]` or `Sqrt[2]`, is
treated as one more variable.

## Expanding and factoring

### Expand
`Expand[expr]` multiplies out products and positive integer powers in the
numerator. Lists, equations and other containers are expanded element by
element.

```lemma
Expand[(x + y)^3]
Expand[(x + 1)/(x - 1)^2]
Expand[{(a + b)^2, (x - 1) (x + 1) == 0}]
```

### ExpandAll
`ExpandAll[expr]` expands everywhere: denominators and the arguments of
functions too.

```lemma
ExpandAll[(x + 1)/(x - 1)^2]
ExpandAll[Sin[(x + 1)^2]]
```

### Factor
`Factor[poly]` factors a polynomial over the integers, in any number of
variables, and a rational function's numerator and denominator. For one
variable it uses the Zassenhaus method (factoring modulo a prime, Hensel
lifting and recombination); for several, Kronecker substitution.

```lemma
Factor[x^6 - 1]
Factor[x^2 y - y^3]
Factor[(x^2 - 1)/(x^2 + 2 x + 1)]
Factor[Sin[x]^2 - 1]
Factor[x^4 + 1]
```

`x^4 + 1` has no factors with integer coefficients, so it is returned as it
is.

### FactorList
`FactorList[poly]` gives the factors and their multiplicities as a list, the
numeric factor first.

```lemma
FactorList[2 x^3 - 2 x]
FactorList[(x + 1)^3 (x - 2)]
```

### Collect
`Collect[expr, x]` gathers the terms with the same power of x. With a list of
variables it collects by the first, then the second within each coefficient.

```lemma
Collect[a x + b x + c x^2 + d x^2 + e, x]
Collect[Expand[(x + y + 1)^2], {x, y}]
```

## Rational functions

### Together
`Together[expr]` puts a sum of fractions over a common denominator and
cancels common factors.

```lemma
Together[1/(x + 1) + 1/(x - 1)]
Together[a/b + c/d]
```

### Cancel
`Cancel[expr]` divides out factors common to the numerator and denominator,
term by term.

```lemma
Cancel[(x^2 - 1)/(x - 1)]
Cancel[(x^2 - y^2)/(x - y) + 1/x]
```

### Apart
`Apart[expr]` writes a rational function as a sum of partial fractions, the
form that integrates term by term. `Apart[expr, x]` treats x as the variable.

```lemma
Apart[1/(x^2 - 1)]
Apart[(x^3 + 1)/(x^2 - 4)]
```

### Numerators and denominators
See [Numerator, Denominator](01-numbers.html#ref-Numerator).

## Polynomial structure

### Coefficient, CoefficientList
`Coefficient[poly, x, n]` is the coefficient of x^n (n is 1 if left out).
`CoefficientList[poly, x]` lists all the coefficients, constant term first.

```lemma
Coefficient[(x + 2)^3, x, 2]
Coefficient[a x + b y + c x y, x]
CoefficientList[1 + 3 x + 5 x^3, x]
```

### Exponent
`Exponent[poly, x]` is the highest power of x.

```lemma
Exponent[x^5 + x, x]
Exponent[(x^2 + 1)^3 y, x]
```

### Variables
`Variables[expr]` lists the variables of a polynomial, counting
non-polynomial pieces like `Sin[z]` as variables.

```lemma
Variables[x^2 + y Sin[z]]
```

### PolynomialQ
`PolynomialQ[expr, x]` is `True` if expr is a polynomial in x (with any
coefficients not involving x).

```lemma
PolynomialQ[x^2 + a x + 1, x]
PolynomialQ[1/x, x]
PolynomialQ[Sin[y] x^3, x]
```

### PolynomialGCD, PolynomialLCM
The greatest common divisor and least common multiple of polynomials.

```lemma
PolynomialGCD[x^2 - 1, x^2 + 2 x + 1]
PolynomialLCM[x^2 - 1, x + 1]
```

### PolynomialQuotient, PolynomialRemainder
Polynomial long division in a given variable: `p == q d + r`, with r of lower
degree than d.

```lemma
PolynomialQuotient[x^3 + 1, x - 1, x]
PolynomialRemainder[x^3 + 1, x - 1, x]
```

## Simplifying

### Simplify
`Simplify[expr]` tries several forms (combined over a common denominator,
factored, expanded, and a few trigonometric, exponential and logarithmic
identities) and keeps the simplest, measured by the number of pieces in the
expression (`LeafCount`).

```lemma
Simplify[Sin[x]^2 + Cos[x]^2]
Simplify[(x^2 - 1)/(x + 1)]
Simplify[Exp[2 Log[x]]]
Simplify[1/(x - 1) - 1/(x + 1)]
```

Lemma has no assumptions mechanism, so `Simplify[Sqrt[x^2], x > 0]` is not
supported; this is one of the larger differences from Mathematica.

### TrigReduce
`TrigReduce[expr]` rewrites products and powers of sines and cosines as sums
of sines and cosines of multiple angles.

```lemma
TrigReduce[Sin[x]^2]
TrigReduce[Sin[x] Cos[x]]
TrigReduce[Cos[x]^3]
```

## Equations

### Solve
`Solve[eqn, x]` solves an equation for x; `Solve[{eqn1, eqn2, ...}, {x, y,
...}]` solves a system. The result is a list of rule lists, one for each
solution, ready to use with `/.`.

Polynomial and rational equations are solved completely: factors of degree
one and two by formula, and pure powers by n-th roots. Factors of higher
degree come back as `Root` objects, which `N` evaluates. Systems are solved by
elimination. Solutions that would make a denominator zero are dropped.

```lemma
Solve[x^2 - 5 x + 6 == 0, x]
Solve[a x^2 + b x + c == 0, x]
Solve[{x + y == 3, x y == 2}, {x, y}]
Solve[x^2 == -1, x]
x^2 - 5 x /. Solve[x^2 - 5 x + 6 == 0, x]
```

Equations with `Log`, `Exp`, powers or trigonometric functions are solved by
inverting them, which gives one solution of each (the principal one), with a
warning that others may exist:

```{.lemma .messages}
Solve[Exp[x] == 5, x]
Solve[Sin[x] == 1/2, x]
```

`Solve` does not solve inequalities (`Reduce` is not implemented).

### Root
`Root[f, k]` is the k-th root of the polynomial equation `f[x] == 0`, where
f is a pure function. Real roots come first, in increasing order, then
complex ones. `Solve` returns them for factors it cannot solve by radicals,
and `N` gives their values.

```lemma
Solve[x^5 - x + 1 == 0, x][[1]]
N[Root[#^5 - # + 1 &, 1]]
```

### NSolve
`NSolve[eqn, x]` gives every root of a polynomial equation numerically,
complex roots included.

```lemma
NSolve[x^5 - x + 1 == 0, x]
NSolve[x^3 == 2, x]
```

### FindRoot
`FindRoot[eqn, {x, x0}]` searches for a root starting from x0, by Newton's
method; it works for any equation it can evaluate numerically, not just
polynomials. `FindRoot[{eqns}, {{x, x0}, {y, y0}}]` solves a system. An
expression `f` is taken as `f == 0`.

```lemma
FindRoot[Cos[x] == x, {x, 1}]
FindRoot[Exp[x] - 3 x, {x, 2}]
FindRoot[{x^2 + y^2 == 4, y == Exp[x]}, {{x, 1}, {y, 1}}]
```
