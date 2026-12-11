# Numbers

Lemma has two kinds of number. *Exact* numbers are integers of any size,
fractions, and expressions such as `Sqrt[2]` or `Pi` that are kept as
symbols. *Approximate* numbers are machine reals, written with a decimal
point, which carry about 16 significant digits. Knowing which kind you have
explains most of what Lemma does with numbers.

## Exact arithmetic

Integers never overflow, and fractions are kept in lowest terms:

```lemma
50!
2^200 - 1
1/3 + 1/4 - 1/12
(2/3)^10
```

Roots and constants stay exact and are simplified:

```lemma
Sqrt[12] + Sqrt[27]
Sqrt[2] Sqrt[6]
Sin[Pi/3]^2 + Cos[Pi/3]^2
E^(I Pi)
```

Exact answers are often the point. A calculation that would accumulate
rounding error in floating point stays perfect:

```lemma
Sum[1/(k (k + 1)), {k, 1, 100}]
```

## Approximate numbers

A number with a decimal point is a machine number, and an operation that
involves one gives a machine number:

```lemma
1/3 + 0.5
Sqrt[2.]
2^0.5
```

`N` turns an exact value into a machine number. The output shows six
significant digits; the full value is kept, and `InputForm` shows it:

```lemma
N[Sqrt[2]]
InputForm[N[Sqrt[2]]]
N[{Pi, E, GoldenRatio}]
```

Machine numbers follow the usual rules of floating point, so tiny rounding
errors can appear where exact arithmetic would give zero. `Chop` replaces
them with 0:

```lemma
0.1 + 0.2 - 0.3
Chop[0.1 + 0.2 - 0.3]
```

Lemma does not do arbitrary-precision arithmetic: `N[Pi, 50]` gives the
machine value with a message. Exact arithmetic covers most cases where more
digits would be wanted: an exact result can be computed first and turned into
a decimal at the end.

## Integer arithmetic

`Quotient` and `Mod` divide with a remainder, `GCD` and `LCM` find common
divisors and multiples, and `FactorInteger` factors:

```lemma
{Quotient[100, 7], Mod[100, 7]}
GCD[84, 120]
FactorInteger[360]
FactorInteger[2^67 - 1]
```

The last line is a famous factorization: in 1903 Frank Nelson Cole showed
that 2^67 − 1, which had been believed prime, is 193707721 ×
761838257287.

Primes:

```lemma
Prime[10^5]
PrimeQ[2^127 - 1]
Select[Range[100, 150], PrimeQ]
```

Digits and bases:

```lemma
IntegerDigits[2^100] // Total
IntegerString[2024, 2]
FromDigits["7e8", 16]
```

Modular arithmetic works on huge numbers without forming them. Here is a
small RSA encryption, with a message m, public exponent e and modulus n:

```lemma
p = 1000003; q = 1000033; n = p q; e = 65537;
d = PowerMod[e, -1, (p - 1) (q - 1)];
m = 424242;
c = PowerMod[m, e, n]
PowerMod[c, d, n]
```

## Rounding

`Round`, `Floor` and `Ceiling` give integers; with a second argument they
round to a multiple of it. `Round` sends halves to the even neighbour, as
Mathematica and IEEE arithmetic do, so it does not bias sums upward:

```lemma
Round[{0.5, 1.5, 2.5, 3.5}]
Round[3.14159, 0.01]
Floor[-2.5]
Ceiling[17, 5]
```

## Complex numbers

`I` is the imaginary unit. Complex numbers can be exact or approximate, and
the elementary functions accept them:

```lemma
z = (1 + 2 I)/(3 - I)
{Re[z], Im[z], Abs[z], Conjugate[z]}
Sqrt[-9]
Exp[I Pi/4] // N
Log[-1]
```

Polynomial equations have complex roots, and `Solve` and `NSolve` find them:

```lemma
Solve[x^2 + 2 x + 5 == 0, x]
```

## Infinity and undefined results

`Infinity` is a value in Lemma, used in limits, sums and integrals.
Results with no value are `Indeterminate`, and dividing by zero gives
`ComplexInfinity`, with a message:

```{.lemma .messages}
1/Infinity
Infinity - Infinity
1/0
```

## Random numbers

`RandomInteger`, `RandomReal` and `RandomChoice` draw random numbers;
`SeedRandom` makes them repeatable, which matters for any analysis that
someone else should be able to check:

```lemma
SeedRandom[2024];
RandomInteger[{1, 6}, 10]
RandomReal[{0, 1}, 3]
Mean[RandomReal[{0, 1}, 10^5]]
```
