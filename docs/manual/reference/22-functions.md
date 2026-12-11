# Elementary and special functions

All of these are `Listable` (they apply to each element of a list) and
numeric: exact arguments give exact values where there is one, and stay
symbolic otherwise; machine numbers give machine numbers, complex arguments
included.

## Exponentials and logarithms

### Exp
`Exp[x]` is `E^x`. It is written `E^x` in output.

```lemma
Exp[2.]
Exp[I Pi/2]
Exp[Log[x]]
```

### Log
`Log[x]` is the natural logarithm; `Log[b, x]` is the logarithm to base b.
The logarithm of a negative number is complex, and `Log[0]` is `-Infinity`.

```lemma
Log[E^3]
Log[2, 8]
Log[-1]
Log[10.]
```

### Log10, Log2
Logarithms to base 10 and 2.

```lemma
Log10[1000]
Log2[1024]
Log10[2.]
```

## Trigonometric functions

### Sin, Cos, Tan, Cot, Sec, Csc
The trigonometric functions, of an angle in radians. Multiples of π/12
(15 degrees) give exact values, `Degree` angles included; odd functions take
the minus sign out.

```lemma
{Sin[Pi/6], Cos[Pi/4], Tan[Pi/3]}
{Cot[Pi/4], Sec[Pi/3], Csc[Pi/6]}
Sin[30 Degree]
Sin[-x]
Cos[1.2]
```

### ArcSin, ArcCos, ArcTan
The inverse functions, giving principal values. `ArcTan[x, y]` is the angle
of the point (x, y), taking the quadrant into account.

```lemma
ArcSin[1/2]
ArcCos[0.5]
ArcTan[1]
ArcTan[-1, -1]
```

### Sinh, Cosh, Tanh, Coth, Sech, Csch
The hyperbolic functions.

```lemma
{Sinh[0], Cosh[0], Sech[0]}
Tanh[1.]
{Coth[1.], Csch[1.]}
```

### ArcSinh, ArcCosh, ArcTanh
The inverse hyperbolic functions.

```lemma
ArcSinh[1.]
ArcCosh[2.]
ArcTanh[0.5]
```

## Factorials and the gamma function

### Factorial
`n!` or `Factorial[n]` is 1·2·…·n, exactly. For half-integers and machine
numbers it is `Gamma[n + 1]`.

```lemma
20!
(1/2)!
2.5!
```

### Binomial
`Binomial[n, k]` is the number of ways to choose k things from n.

```lemma
Binomial[10, 3]
Table[Binomial[5, k], {k, 0, 5}]
```

### Gamma, LogGamma
`Gamma[x]` is Euler's gamma function, with `Gamma[n] == (n - 1)!`; it is exact
at integers and half-integers. `LogGamma[x]` is its logarithm, which stays
accurate when `Gamma` itself would overflow.

```lemma
Gamma[5]
Gamma[1/2]
Gamma[-1/2]
LogGamma[100.]
```

### Beta
`Beta[a, b]` is the beta function, `Gamma[a] Gamma[b]/Gamma[a + b]`.

```lemma
Beta[2, 3]
Beta[0.5, 0.5]
```

### GammaRegularized, BetaRegularized
`GammaRegularized[a, x]` is the regularized upper incomplete gamma function
Γ(a, x)/Γ(a); `BetaRegularized[x, a, b]` is the regularized incomplete beta
function. They are the cumulative distribution functions behind the
chi-square, t and F distributions.

```lemma
GammaRegularized[2, 1.]
BetaRegularized[0.5, 2, 3]
```

## The error function

### Erf, Erfc
`Erf[x]` is the error function, 2/√π times the integral of e^(−t²) from 0 to x, and `Erfc[x]` is
`1 - Erf[x]`, computed directly so that it stays accurate for large x.

```lemma
Erf[1.]
Erfc[0]
Erfc[5.]
```

### InverseErf, InverseErfc
The inverses: `Erf[InverseErf[y]] == y`.

```lemma
InverseErf[0.5]
InverseErfc[1.]
Sqrt[2] InverseErf[0.95] // N
```

The last line is the familiar 1.96 of a 95% normal interval.

## Zeta function, Bernoulli and harmonic numbers

### Zeta
`Zeta[s]` is the Riemann zeta function, the sum of 1/k^s over the positive integers k. It is exact at even
positive integers and at zero and the negative integers.

```lemma
Zeta[2]
Zeta[4]
Zeta[-1]
Zeta[3.]
```

### BernoulliB
`BernoulliB[n]` is the n-th Bernoulli number.

```lemma
BernoulliB[10]
Table[BernoulliB[n], {n, 0, 8}]
```

### HarmonicNumber
`HarmonicNumber[n]` is 1 + 1/2 + … + 1/n; `HarmonicNumber[n, r]` is the sum
of 1/k^r.

```lemma
HarmonicNumber[10]
HarmonicNumber[10, 2]
HarmonicNumber[1000.]
```

### Fibonacci
`Fibonacci[n]` is the n-th Fibonacci number, with `Fibonacci[1] ==
Fibonacci[2] == 1`.

```lemma
Fibonacci[50]
Fibonacci /@ Range[10]
```
