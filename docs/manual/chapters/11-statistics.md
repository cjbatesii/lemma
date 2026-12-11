# Statistics and inference

This chapter describes a sample, then asks whether what it shows is real or
could be chance. It uses the diabetes data from the chapter on data: for 442
patients, measurements taken at the start of a study, and `progression`, a
measure of how far the disease advanced over the following year.

```lemma
ds = Import["data/diabetes.csv", "Dataset"];
prog = N[Normal[ds[All, "progression"]]];
bmi = N[Normal[ds[All, "bmi"]]];
```

## Describing a sample

The center and spread:

```lemma
{Mean[prog], Median[prog], StandardDeviation[prog]}
Quartiles[prog]
MinMax[prog]
```

The mean is above the median, and the skewness is positive: the distribution
has a longer tail on the high side. A histogram and a box plot show it:

```lemma
Skewness[prog]
Histogram[prog, {0, 360, 20}, AxesLabel -> {"progression", "patients"}]
BoxWhiskerChart[prog, "Outliers"]
```

Relationships between variables: `Correlation` of two columns, or of a whole
matrix of them at once:

```lemma
Correlation[bmi, prog]
cols = {"age", "bmi", "bp", "ltg", "progression"};
m = N[Normal[ds[All, cols]] /. a_Association :> Values[a]];
Correlation[m] // MatrixForm
MatrixPlot[Correlation[m]]
```

BMI and `ltg` (a blood serum measurement) are the most strongly correlated
with progression.

## Probability distributions

Distributions are expressions with properties. The normal distribution with
the sample's mean and standard deviation:

```lemma
d = NormalDistribution[Mean[prog], StandardDeviation[prog]];
CDF[d, 100]
Count[prog, x_ /; x <= 100]/Length[prog] // N
```

The normal model puts 25% of patients at 100 or below, but 33% of them are:
the data are skewed, with more patients at the low end than a normal curve
allows. Overlaying the density on a density histogram shows where it fits and
where it does not:

```lemma
Show[Histogram[prog, {0, 360, 20}, "PDF"], Plot[PDF[d, x], {x, 0, 360}]]
```

`InverseCDF` gives critical values, the numbers behind tests and intervals:

```lemma
InverseCDF[NormalDistribution[0, 1], 0.975]
InverseCDF[StudentTDistribution[20], 0.975]
```

## Confidence intervals

A 95% confidence interval for the mean progression, from the t
distribution:

```lemma
MeanCI[prog]
MeanCI[prog, ConfidenceLevel -> 0.99]
```

## Comparing two groups

Men and women (coded 1 and 2 in `sex`) differ in mean progression by about
seven points. Is that more than chance would produce?

```lemma
men = N[Normal[ds[Select[#sex == 1 &], "progression"]]];
women = N[Normal[ds[Select[#sex == 2 &], "progression"]]];
{Mean[men], Mean[women]}
TTest[{men, women}, 0, "TestDataTable"]
TTest[{men, women}, 0, "TestConclusion"]
```

With p = 0.37, a difference this size would turn up by chance in more than a
third of samples: there is no evidence that the sexes differ. Welch's test,
used by default, does not assume the two groups have equal variances. The
confidence interval for the difference says the same, since it includes zero:

```lemma
MeanDifferenceCI[men, women]
```

## Comparing several groups

Patients grouped by BMI band differ much more. One-way analysis of variance
asks whether all the group means could be equal:

```lemma
band[b_] := Which[b < 25, "normal", b < 30, "overweight", True, "obese"];
groups = Normal[ds[All, {band[#bmi], N[#progression]} &]];
anova = ANOVA[groups];
anova["FRatio"]
anova["PValue"]
anova["CellMeans"]
```

The p-value is smaller than 10^−31: progression is very strongly related to
BMI band, rising from 109 in the normal band to 213 in the obese band.

## Testing independence

Is high progression (above the median) independent of BMI band? A
chi-square test on the contingency table answers:

```lemma
high = Map[If[# > Median[prog], "high", "low"] &, prog];
bands = band /@ bmi;
IndependenceTest[bands, high, "ContingencyTable"]
IndependenceTest[bands, high]
```

Again, overwhelmingly not independent.

## One-sided tests and other options

`AlternativeHypothesis` makes a test one-sided, and `SignificanceLevel`
changes the level used in the conclusion. Is mean progression above 140?

```lemma
TTest[prog, 140, AlternativeHypothesis -> "Greater"]
TTest[prog, 140, "TestConclusion", AlternativeHypothesis -> "Greater", SignificanceLevel -> 0.01]
```

## Simulation

Random sampling checks a method by trying it where the answer is known. If
there were no real difference, how often would a t-test on samples of these
sizes give p < 0.05? It should be about 5%:

```lemma
SeedRandom[11];
pvals = Table[TTest[{RandomVariate[d, 235], RandomVariate[d, 207]}], {500}];
Count[pvals, p_ /; p < 0.05]/500. 
```

6.4% of the 500 simulated studies came out "significant", close to the 5%
the test promises when there is no real difference; with more simulations the
fraction settles nearer 5%.
