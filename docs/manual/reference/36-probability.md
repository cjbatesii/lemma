# Probability and statistical inference

## Distributions

A distribution is an expression such as `NormalDistribution[5, 2]`. `PDF`,
`CDF` and `InverseCDF` give its density, cumulative probability and
quantiles; `Mean`, `Variance`, `StandardDeviation`, `Median` and `Quantile`
its properties; and `RandomVariate` samples from it. With symbols the answers
are formulas, as in Mathematica; with numbers they evaluate.

| Distribution | Parameters | Values |
|---|---|---|
| `NormalDistribution[m, s]` | mean m, standard deviation s (0 and 1 if left out) | all reals |
| `StudentTDistribution[n]` | n degrees of freedom | all reals |
| `ChiSquareDistribution[n]` | n degrees of freedom | x ≥ 0 |
| `FRatioDistribution[n, m]` | numerator and denominator degrees of freedom | x ≥ 0 |
| `ExponentialDistribution[l]` | rate l (mean 1/l) | x ≥ 0 |
| `UniformDistribution[{a, b}]` | the interval | a ≤ x ≤ b |
| `BinomialDistribution[n, p]` | n trials, success probability p | 0, 1, …, n |
| `PoissonDistribution[m]` | mean m | 0, 1, 2, … |

```lemma
Mean[ExponentialDistribution[2]]
Variance[BinomialDistribution[10, p]]
Median[ExponentialDistribution[2]]
Mean[StudentTDistribution[1]]
```

Moments that do not exist come out `Indeterminate` (the t distribution with
one degree of freedom has no mean) or `Infinity`.

### PDF
`PDF[dist, x]` is the probability density at x, or for a discrete
distribution the probability of exactly x.

```lemma
PDF[NormalDistribution[5, 2], x]
PDF[NormalDistribution[5, 2], 5.]
PDF[BinomialDistribution[10, 0.3], 3]
Plot[PDF[StudentTDistribution[3], x], {x, -4, 4}]
```

### CDF
`CDF[dist, x]` is the probability of a value at or below x.

```lemma
CDF[NormalDistribution[5, 2], 7.]
CDF[PoissonDistribution[2], 3]
N[%]
```

### InverseCDF
`InverseCDF[dist, q]` is the value with probability q at or below it: the
critical values of tests and intervals.

```lemma
InverseCDF[NormalDistribution[0, 1], 0.975]
InverseCDF[StudentTDistribution[10], 0.975]
InverseCDF[ChiSquareDistribution[3], 0.95]
```

### RandomVariate
`RandomVariate[dist]` is one random value; `RandomVariate[dist, n]` a list of
n, and `RandomVariate[dist, {m, n}]` an array. `SeedRandom` makes the values
repeatable.

```lemma
SeedRandom[1];
RandomVariate[NormalDistribution[], 3]
RandomVariate[PoissonDistribution[3], {2, 4}]
Mean[RandomVariate[ExponentialDistribution[2], 10^5]]
```

## Hypothesis tests

A test gives its p-value. A last argument asks for something else:
`"TestStatistic"`, `"PValue"`, `"DegreesOfFreedom"`, `"TestData"` (statistic
and p-value), `"TestDataTable"`, `"TestConclusion"`, or `All` for an
association of them.

### TTest
`TTest[data, m]` tests whether a sample's mean is m (0 if left out);
`TTest[{data1, data2}]` whether two samples have the same mean, by Welch's
test (which does not assume equal variances) unless
`VerifyTestAssumptions -> {"EqualVariance" -> True}`.

```lemma
a = {5.1, 4.9, 5.6, 5.8, 6.0, 5.5}; b = {6.2, 6.4, 5.9, 6.8, 6.6, 6.1};
TTest[a, 5]
TTest[{a, b}, 0, "TestDataTable"]
TTest[{a, b}, 0, "TestConclusion"]
TTest[{a, b}, 0, "DegreesOfFreedom", VerifyTestAssumptions -> {"EqualVariance" -> True}]
```

### PairedTTest
Tests whether the mean difference between paired measurements (before and
after, on the same subjects) is zero.

```lemma
before = {72, 80, 65, 90, 77}; after = {70, 76, 66, 85, 72};
PairedTTest[{before, after}]
PairedTTest[{before, after}, 0, "TestData"]
```

### ANOVA
One-way analysis of variance: whether several groups have the same mean.
The data are `{group, value}` pairs or a list of samples. The result is an
association with the ANOVA table, the F ratio, the p-value and the group
means.

```lemma
ANOVA[{{"x", 1.}, {"x", 2.}, {"x", 1.5}, {"y", 4.}, {"y", 5.}, {"z", 2.}, {"z", 3.}}]
ANOVA[{{5.1, 4.9, 5.6}, {6.2, 6.4, 5.9}}]["PValue"]
```

### CorrelationTest
`CorrelationTest[{x, y}]` tests whether Pearson's correlation between x and y
is zero (the data can also be `{x, y}` pairs).

```lemma
x = {1.2, 2.3, 2.9, 4.1, 5.2, 5.8}; y = {2.0, 2.9, 3.1, 4.8, 5.1, 6.3};
CorrelationTest[{x, y}]
```

### IndependenceTest
`IndependenceTest[v1, v2]` tests whether two variables are independent: by
Pearson's correlation for numbers, and by Pearson's chi-square test on the
contingency table for categories. `"ContingencyTable"` shows the table.

```lemma
sex = {"m", "m", "f", "f", "m", "f", "m", "f"}; smoker = {"y", "y", "n", "n", "y", "y", "n", "n"};
IndependenceTest[sex, smoker]
IndependenceTest[sex, smoker, "ContingencyTable"]
```

### AlternativeHypothesis, SignificanceLevel, VerifyTestAssumptions
Options of the tests. `AlternativeHypothesis -> "Less"` or `"Greater"` makes
a one-sided test (the default is `"Unequal"`); `SignificanceLevel` (0.05)
sets the level the conclusion uses; `VerifyTestAssumptions -> {"EqualVariance"
-> True}` uses the pooled two-sample t test.

```lemma
a = {5.1, 4.9, 5.6, 5.8, 6.0, 5.5};
TTest[a, 5, AlternativeHypothesis -> "Greater"]
TTest[a, 5, "TestConclusion", SignificanceLevel -> 0.01]
```

## Confidence intervals

### MeanCI
`MeanCI[data]` is a 95% confidence interval for the mean, from the t
distribution.

```lemma
a = {5.1, 4.9, 5.6, 5.8, 6.0, 5.5};
MeanCI[a]
MeanCI[a, ConfidenceLevel -> 0.99]
```

### MeanDifferenceCI
`MeanDifferenceCI[data1, data2]` is a confidence interval for the difference
of the means (Welch's, unless `EqualVariances -> True`).

```lemma
a = {5.1, 4.9, 5.6, 5.8, 6.0, 5.5}; b = {6.2, 6.4, 5.9, 6.8, 6.6, 6.1};
MeanDifferenceCI[a, b]
MeanDifferenceCI[a, b, EqualVariances -> True]
```

### ConfidenceLevel, EqualVariances
Options: the confidence level of an interval (0.95 by default) or of a
model's prediction limits, and whether two samples are assumed to have equal
variances.
