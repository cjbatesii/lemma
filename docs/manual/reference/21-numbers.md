# Numbers and arithmetic

Lemma computes exactly whenever its inputs are exact: integers of any size,
fractions, radicals and symbolic constants stay as they are. A number with a
decimal point is a machine real (about 16 significant digits), and anything
combined with one becomes a machine real too. `N` turns an exact result into
a decimal.

## Arithmetic

### Plus
`a + b + ...` or `Plus[a, b, ...]` adds. Exact numbers give exact sums, and
like terms are collected.

```lemma
1/2 + 1/3
2 x + 3 x + y
{1, 2, 3} + 10
```

### Subtract
`a - b` is `Plus[a, Times[-1, b]]`; `Subtract[a, b]` is the same.

```lemma
Subtract[10, 4]
x - x
```

### Minus
`-a` is `Times[-1, a]`. `Minus[a]` gives the same.

```lemma
Minus[5]
-(x - y)
```

### Times
`a b` (a space), `a*b` or `Times[a, b, ...]` multiplies. Powers of the same
base combine.

```lemma
3 x x^2
2/3 * 9/4
{1, 2, 3} {4, 5, 6}
```

### Divide
`a/b` is `Times[a, Power[b, -1]]`. Dividing integers gives an exact fraction
in lowest terms.

```lemma
Divide[12, 18]
x^5/x^2
```

### Power
`a^b` or `Power[a, b]`. Integer powers of exact numbers are exact; roots of
integers are simplified as far as they go (`(-8)^(1/3)` stays as it is, where
Mathematica writes `2 (-1)^(1/3)`); `0^-1` is `ComplexInfinity`, with a
message.

```lemma
2^100
8^(1/3)
4^(-1/2)
```

### Sqrt
`Sqrt[x]` is `x^(1/2)`. Square factors come out of integers, and the square
root of a negative number is imaginary.

```{.lemma .unevaluated}
Sqrt[72]
Sqrt[-4]
Sqrt[2.0]
Sqrt[x^2]
```

`Sqrt[x^2]` stays as it is, since it is `-x` when `x` is negative.

### Abs, Sign
`Abs[x]` is the absolute value (the modulus, for complex numbers). `Sign[x]`
is -1, 0 or 1 for real numbers and `x/Abs[x]` for complex ones.

```lemma
Abs[-7/2]
Abs[3 + 4 I]
Sign[{-2.5, 0, 3}]
```

## Number types

### Integer, Rational, Real, Complex
The heads of the four kinds of number. They are used in patterns, such as
`x_Integer`, and returned by `Head`.

```lemma
Head /@ {3, 3/4, 0.75, 1 + 2 I}
f[n_Integer] := "an integer"; f[x_Real] := "a real"
{f[2], f[2.0], f[x]}
```

### Numerator, Denominator
The top and bottom of a fraction, including a fraction of expressions.

```lemma
Numerator[6/8]
Denominator[(x + 1)/(x - 1)^2]
```

### N
`N[expr]` gives a machine-precision decimal approximation. The console and
the notebook show six significant digits; `InputForm` shows them all.

```lemma
N[Pi]
N[Sqrt[2] + 1/3]
N[{1/7, E, Zeta[3]}]
InputForm[N[1/7]]
```

Lemma does not do arbitrary-precision arithmetic: `N[expr, n]` with more
than machine precision gives the machine result with an `N::prec` message.

### Chop
`Chop[expr]` replaces machine numbers closer to zero than 10^-10 with exact
0; `Chop[expr, tol]` uses another tolerance. Useful for tidying the small
rounding errors of numerical results.

```lemma
Chop[{1.0, 2.0*^-15, 3.5}]
Chop[Exp[I Pi + 0.0]]
```

## Constants

| Name | Value | |
|---|---|---|
| `Pi` | π = 3.14159… | ratio of a circle's circumference to its diameter |
| `E` | e = 2.71828… | base of natural logarithms |
| `I` | i | the imaginary unit, `I^2 == -1` |
| `Degree` | π/180 | one degree in radians, so `30 Degree` is π/6 |
| `GoldenRatio` | (1 + √5)/2 = 1.61803… | |
| `EulerGamma` | γ = 0.577216… | Euler's constant |
| `Catalan` | 0.915966… | Catalan's constant |
| `Infinity` | ∞ | positive infinity; `-Infinity` is negative |
| `ComplexInfinity` | | an infinite quantity of unknown direction, such as `1/0` |
| `Indeterminate` | | a result that has no value, such as `0/0` |

The constants are exact: they stay as symbols until `N` gives them a value.

```lemma
Sin[30 Degree]
N[{Pi, E, GoldenRatio, EulerGamma, Catalan}]
I^2
Infinity - 5
```

```{.lemma .messages}
1/0
0/0
```

## Rounding and remainders

### Round, Floor, Ceiling
`Round[x]` is the nearest integer (halves go to the even neighbour, as in
Mathematica). `Floor[x]` rounds down and `Ceiling[x]` rounds up. With a
second argument they round to a multiple of it.

```lemma
Round[{2.5, 3.5, -2.5, 2.6}]
Floor[-7/2]
Ceiling[7/2]
Round[123.456, 0.1]
Floor[17, 5]
```

### IntegerPart, FractionalPart
The integer part keeps the sign and drops the fraction (rounds toward zero);
the fractional part is what is left.

```lemma
IntegerPart[{-7/2, 2.75}]
FractionalPart[{-7/2, 2.75}]
```

### Mod, Quotient
`Mod[m, n]` is the remainder on dividing m by n, with the sign of n.
`Quotient[m, n]` is the integer part of m/n, rounded down, so
`m == n Quotient[m, n] + Mod[m, n]`. `Mod[m, n, d]` gives a result between d
and d + n - 1.

```lemma
Mod[17, 5]
Mod[-17, 5]
Quotient[-17, 5]
Mod[10, 3, 1]
Mod[7.5, 2]
```

### Max, Min
The largest and smallest of their arguments, which may be lists, at any
depth. `Max[]` is `-Infinity`.

```lemma
Max[3, 7, 2]
Min[{4, 1}, {9, 0.5}]
Max[x, 3, 5]
```

## Complex numbers

### Re, Im, Arg, Conjugate
The real part, imaginary part, argument (angle, between -π and π) and complex
conjugate. They evaluate for real symbolic constants too.

```lemma
z = 3 + 4 I;
{Re[z], Im[z], Abs[z], Arg[z], Conjugate[z]}
Arg[-1]
(1 + I)^8
Sqrt[-2.0]
```

## Tests on numbers

### IntegerQ, EvenQ, OddQ
`True` if the argument is an integer, an even integer or an odd integer.
They test what the expression is now, not what it might become, so
`IntegerQ[n]` is `False` for a symbol `n`.

```lemma
IntegerQ /@ {4, 4.0, 4/2, n}
Select[Range[10], EvenQ]
OddQ[7]
```

### NumberQ, NumericQ
`NumberQ[x]` is `True` for an explicit number. `NumericQ[x]` is also `True`
for anything that `N` would turn into a number, such as `Pi` or `Sqrt[2]`.

```lemma
{NumberQ[Pi], NumericQ[Pi], NumericQ[Sin[1] + E], NumericQ[x + 1]}
```

### Positive, Negative, NonNegative, NonPositive
Signs of numbers and numeric expressions; they stay unevaluated for symbols.

```lemma
{Positive[Pi - 3], Negative[-1/2], NonNegative[0], NonPositive[2]}
```

### Boole
`Boole[True]` is 1 and `Boole[False]` is 0, which turns conditions into
counts.

```lemma
Boole[{True, False, True}]
Total[Boole[PrimeQ[Range[100]]]]
```

## Random numbers

### RandomInteger, RandomReal
`RandomInteger[n]` is an integer from 0 to n, `RandomInteger[{a, b}]` one
from a to b; `RandomReal[]` is a real between 0 and 1, `RandomReal[{a, b}]`
one between a and b. A second argument asks for n of them, or an array of
the given dimensions.

```{.lemma .nocheck}
RandomInteger[{1, 6}, 10]
RandomReal[{0, 1}, {2, 3}]
```

### SeedRandom
`SeedRandom[n]` starts the random number generator from a fixed seed, so the
numbers that follow are the same every time. (They are not the numbers
Mathematica would give for the same seed.)

```lemma
SeedRandom[42]; a = RandomInteger[100, 5];
SeedRandom[42]; b = RandomInteger[100, 5];
a == b
```

### RandomChoice, RandomSample
`RandomChoice[list, n]` picks n elements with replacement (the same one can
come up again); `RandomSample[list, n]` picks n different elements, and
`RandomSample[list]` shuffles the whole list. `RandomChoice[weights -> list,
n]` picks in proportion to the weights.

```{.lemma .nocheck}
RandomChoice[{"heads", "tails"}, 8]
RandomSample[Range[10]]
RandomChoice[{0.9, 0.1} -> {"ok", "defect"}, 10]
```
