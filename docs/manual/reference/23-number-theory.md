# Number theory

Integers in Lemma have no size limit, and these functions work on them
exactly.

### GCD, LCM
The greatest common divisor and least common multiple of any number of
integers. For fractions, `GCD` is the largest number that divides each of
them a whole number of times.

```lemma
GCD[12, 18, 30]
LCM[4, 6, 10]
GCD[1/2, 1/3]
```

### ExtendedGCD
`ExtendedGCD[a, b]` gives `{g, {s, t}}` with `g == GCD[a, b] == s a + t b`.

```lemma
ExtendedGCD[240, 46]
240 (-9) + 46 47
```

### FactorInteger
`FactorInteger[n]` gives the prime factors of n with their exponents, as
`{{p1, e1}, {p2, e2}, ...}`. It uses trial division and Pollard's rho method,
so numbers with two large prime factors (beyond about 30 digits each) take a
long time. A negative number gets the factor `{-1, 1}`, and a fraction
negative exponents for its denominator.

```lemma
FactorInteger[2^64 - 1]
FactorInteger[-60]
FactorInteger[10/9]
```

### PrimeQ
`PrimeQ[n]` is `True` if n is prime. It uses the Miller-Rabin test with fixed
bases, which is exact for every n below 3.3 × 10^24 and extremely reliable
above.

```lemma
PrimeQ[2^61 - 1]
Select[Range[30], PrimeQ]
```

### Prime, PrimePi, NextPrime
`Prime[n]` is the n-th prime, and `PrimePi[x]` the number of primes up to x.
`NextPrime[n]` is the first prime after n, and `NextPrime[n, k]` the k-th.

```lemma
Prime[1000]
PrimePi[1000]
NextPrime[100]
NextPrime[100, 3]
```

### Divisors, DivisorSigma
`Divisors[n]` lists the positive divisors of n. `DivisorSigma[k, n]` is the
sum of their k-th powers, so `DivisorSigma[0, n]` counts them and
`DivisorSigma[1, n]` adds them.

```lemma
Divisors[60]
DivisorSigma[1, 28]
Select[Range[2, 10000], DivisorSigma[1, #] == 2 # &]
```

The last line finds the perfect numbers below 10,000.

### EulerPhi, MoebiusMu
`EulerPhi[n]` counts the integers from 1 to n that have no factor in common
with n. `MoebiusMu[n]` is 0 if n has a square factor and otherwise ±1
according to whether it has an even or odd number of prime factors.

```lemma
EulerPhi[36]
MoebiusMu[{1, 2, 4, 6, 30}]
```

### JacobiSymbol
`JacobiSymbol[a, n]` is the Jacobi symbol (a/n) for odd n, which is the
Legendre symbol when n is prime: 1 if a is a nonzero square modulo n, -1 if it
is not, 0 if n divides a.

```lemma
JacobiSymbol[2, 7]
Table[JacobiSymbol[a, 11], {a, 1, 10}]
```

### PowerMod
`PowerMod[a, b, n]` is `Mod[a^b, n]`, computed without forming the huge power.
A negative b gives a modular inverse.

```lemma
PowerMod[3, 200, 7]
PowerMod[3, -1, 7]
PowerMod[2, 10^18, 10^9 + 7]
```

### ChineseRemainder
`ChineseRemainder[{r1, r2, ...}, {n1, n2, ...}]` is the smallest non-negative
x with `Mod[x, ni] == ri` for every i.

```lemma
ChineseRemainder[{2, 3}, {3, 5}]
Mod[8, {3, 5}]
```

### IntegerDigits, FromDigits
`IntegerDigits[n]` lists the decimal digits of n; `IntegerDigits[n, b]` the
digits in base b, and `IntegerDigits[n, b, len]` pads them with zeros on the
left to length len. `FromDigits` turns digits back into a number, and also
reads a string of digits.

```lemma
IntegerDigits[2024]
IntegerDigits[10, 2]
IntegerDigits[5, 2, 8]
FromDigits[{1, 0, 1}, 2]
FromDigits["ff", 16]
```

### IntegerString
`IntegerString[n, b, len]` writes n in base b as a string, padded with zeros
to length len; base and length are optional.

```lemma
IntegerString[255, 16]
IntegerString[5, 2, 8]
IntegerString[7, 10, 3]
```
