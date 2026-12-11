# Algebra

Symbols without values are the variables of algebra. Lemma keeps
expressions in a standard form as it goes (like terms collected, powers
combined), and the functions in this chapter rewrite them into the other
forms you need: expanded, factored, over a common denominator, solved.

## Expanding and factoring

`Expand` multiplies out; `Factor` does the reverse, over the integers, in any
number of variables:

```lemma
Expand[(x + 2 y)^4]
Factor[%]
Factor[x^5 - x]
Factor[x^4 - y^4]
Factor[2 x^3 + 6 x^2 y + 6 x y^2 + 2 y^3]
```

A polynomial that cannot be factored over the integers comes back as it is.
`x^2 - 2` has roots ±√2, which are not rational:

```lemma
Factor[x^2 - 2]
Factor[x^2 - 4]
```

`Collect` groups terms by powers of a variable, which is often the most
readable form for a polynomial with parameters:

```lemma
q = Expand[(a x + b)^2 + (x + c) x]
Collect[q, x]
Coefficient[q, x, 2]
CoefficientList[q, x]
```

## Rational expressions

`Together` combines fractions over a common denominator; `Apart` splits a
fraction into partial fractions; `Cancel` removes common factors:

```lemma
Together[1/x + 1/(x + 1)]
Apart[(3 x + 5)/(x^2 + 3 x + 2)]
Cancel[(x^3 - 1)/(x - 1)]
```

`Numerator` and `Denominator` take a fraction apart:

```lemma
r = (x^2 - 1)/(x^2 + x);
{Numerator[r], Denominator[r]}
Factor[r]
```

## Simplifying

`Simplify` tries the forms above and a few identities and keeps the
shortest. It is the general-purpose tool when you do not know which form you
want:

```lemma
Simplify[(x^2 - 1)/(x - 1)]
Simplify[Sin[x]^2 + Cos[x]^2 + Exp[Log[y]]]
Simplify[(a^2 - b^2)/(a + b) + b]
```

`TrigReduce` rewrites products and powers of sines and cosines as sums, the
form that integrates and averages easily:

```lemma
TrigReduce[Sin[x]^2 Cos[x]^2]
```

Lemma has no assumptions mechanism. Mathematica can be told that x is
positive, and then simplifies `Sqrt[x^2]` to `x`; Lemma leaves it, because
it is not true for every x.

## Substitution

`/.` replaces a variable with a value or another expression. It is the way to
evaluate a formula at a point, or to change variables:

```lemma
f = x^3 - 2 x + 1;
f /. x -> 2
f /. x -> y + 1 // Expand
f /. x -> {0, 1, 2, 3}
```

## Solving equations

An equation is written with `==`. `Solve` finds every solution of a
polynomial or rational equation, giving rules:

```lemma
Solve[x^2 - 5 x + 6 == 0, x]
Solve[x^3 == 8, x]
Solve[a x + b == c, x]
```

The quadratic formula falls out of a general quadratic:

```lemma
Solve[a x^2 + b x + c == 0, x]
```

Systems of equations go in a list, with a list of unknowns:

```lemma
Solve[{2 x + 3 y == 7, x - y == 1}, {x, y}]
Solve[{x^2 + y^2 == 25, x + y == 7}, {x, y}]
```

The solutions are rules, so they can be put back into the equations to check
them:

```lemma
sol = Solve[{x^2 + y^2 == 25, x + y == 7}, {x, y}];
{x^2 + y^2, x + y} /. sol
```

Polynomials of degree five and higher have no general formula. Lemma factors
them first and solves the factors it can; the rest come back as `Root`
objects, exact numbers that `N` evaluates:

```lemma
sols = Solve[(x - 2) (x^5 - 3 x + 1) == 0, x];
Length[sols]
Cases[sols, {x -> v_?NumberQ} :> v]
sols[[1]]
N[Root[#^5 - 3 # + 1 &, 1]]
```

`NSolve` gives every root of a polynomial numerically, and `FindRoot` finds
one root of any equation from a starting guess, which is the tool for
equations that are not polynomials:

```lemma
NSolve[x^5 - 3 x + 1 == 0, x]
FindRoot[x == Cos[x], {x, 1}]
FindRoot[Exp[-x] == x^2, {x, 1}]
```

`FindRoot` also solves systems, from a starting point for each unknown:

```lemma
FindRoot[{y == x^2, x^2 + y^2 == 1}, {{x, 1}, {y, 1}}]
```

## Polynomial division

`PolynomialQuotient` and `PolynomialRemainder` divide one polynomial by
another; `PolynomialGCD` finds their greatest common divisor:

```lemma
PolynomialQuotient[x^4 + 1, x^2 + 1, x]
PolynomialRemainder[x^4 + 1, x^2 + 1, x]
PolynomialGCD[x^4 - 1, x^6 - 1]
```
