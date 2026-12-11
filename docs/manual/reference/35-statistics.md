# Descriptive statistics and charts

These functions take a list of numbers. Exact data give exact answers
(`Mean[{1, 2}]` is `3/2`); use machine numbers, or `N`, for decimals. A matrix
is treated as a list of rows, so the statistics are computed column by
column, as in Mathematica. Data with `Missing[]` values should go through
`DeleteMissing` first.

## Averages and spread

### Mean, Median
The arithmetic mean and the median (the mean of the two middle values when
there is an even number).

```lemma
x = {2, 4, 4, 4, 5, 5, 7, 9};
Mean[x]
Median[x]
Mean[{{1, 2}, {3, 4}}]
```

### Variance, StandardDeviation
The sample variance (dividing by n - 1) and its square root.

```lemma
x = {2, 4, 4, 4, 5, 5, 7, 9};
Variance[x]
StandardDeviation[x]
StandardDeviation[N[x]]
```

### Quantile, Quartiles, InterquartileRange
`Quantile[data, q]` is the q-th quantile, by default the inverse of the
empirical distribution function (the smallest value with at least a fraction
q of the data at or below it). `Quantile[data, q, {{a, b}, {c, d}}]` uses
Mathematica's parameters for other definitions: `{{0, 0}, {1, 0}}` is the
default, `{{1, -1}, {0, 1}}` the linear interpolation that NumPy and Excel's
`PERCENTILE` use, and `{{1/2, 0}, {0, 1}}` the "midpoint" rule. `Quartiles` gives the three quartiles (by the
`{{1/2, 0}, {0, 1}}` rule, as in Mathematica), and `InterquartileRange` the
distance from the first to the third.

```lemma
x = {2, 4, 4, 4, 5, 5, 7, 9};
Quantile[x, {0.25, 0.5, 0.75}]
Quantile[x, 0.9, {{1, -1}, {0, 1}}]
Quartiles[x]
InterquartileRange[x]
```

### MinMax
`{Min[data], Max[data]}`.

```lemma
MinMax[{3, 9, 2, 7}]
```

### MeanDeviation, MedianDeviation
The mean absolute deviation from the mean, and the median absolute deviation
from the median.

```lemma
x = {2, 4, 4, 4, 5, 5, 7, 9};
{MeanDeviation[x], MedianDeviation[x]}
```

### Skewness, Kurtosis, CentralMoment
`CentralMoment[data, r]` is the mean of (x - mean)^r. `Skewness` is the third
central moment over the standard deviation cubed (from the moments, not the
sample variance) and measures lopsidedness; `Kurtosis` is the fourth over
the square of the second, which is 3 for a normal distribution.

```lemma
x = {2, 4, 4, 4, 5, 5, 7, 9};
{CentralMoment[x, 2], Skewness[x], Kurtosis[x]}
```

### GeometricMean, HarmonicMean, RootMeanSquare
The n-th root of the product; n over the sum of reciprocals; the square root
of the mean square.

```lemma
GeometricMean[{1, 2, 4}]
HarmonicMean[{1, 2, 4}]
RootMeanSquare[{3, 4}]
```

### Commonest
The most frequent value or values.

```lemma
Commonest[{a, b, b, c, c}]
```

### Standardize
Shifts and scales data to mean 0 and standard deviation 1 (z-scores).

```lemma
Standardize[{1, 2, 3}]
Standardize[{10., 20., 60.}]
```

## Relationships

### Covariance, Correlation
`Covariance[x, y]` is the sample covariance and `Correlation[x, y]` Pearson's
correlation coefficient. Given one matrix, they give the matrix for every
pair of columns.

```lemma
Covariance[{1, 2, 3}, {2, 4, 7}]
Correlation[{1., 2, 3}, {2, 4, 7}]
Correlation[N[{{1, 2, 5}, {2, 4, 3}, {3, 7, 1}}]]
```

## Counting into bins

### BinCounts
`BinCounts[data, {min, max, width}]` counts the values in each bin from min
to max; a bin includes its left edge.

```lemma
BinCounts[{2, 4, 4, 4, 5, 5, 7, 9}, {0, 10, 2}]
```

### HistogramList
`{bin edges, counts}`, the numbers behind a histogram, with bins chosen as
`Histogram` would or as given.

```lemma
HistogramList[{2, 4, 4, 4, 5, 5, 7, 9}, {0, 10, 2}]
```

## Charts

### Histogram
`Histogram[data]` draws a histogram with automatically chosen bins;
`Histogram[data, {width}]` or `{min, max, width}` sets them.
`Histogram[data, bins, "Probability"]` shows fractions instead of counts, and
`"PDF"` a density. A list of data sets is drawn overlaid.

```lemma
SeedRandom[3]; data = RandomVariate[NormalDistribution[50, 10], 500];
Histogram[data]
Histogram[{data, data + 15}, {0, 100, 5}, "Probability", ChartLegends -> {"before", "after"}]
```

### BarChart
`BarChart[{y1, y2, ...}]`; a list of lists gives groups of bars, and an
association uses its keys as labels.

```lemma
BarChart[{3, 5, 2}, ChartLabels -> {"a", "b", "c"}]
BarChart[{{3, 4}, {5, 2}}, ChartLegends -> {"2023", "2024"}, ChartLabels -> {"North", "South"}]
```

### BoxWhiskerChart
Box-and-whisker plots: the box runs from the first to the third quartile,
with a line at the median, and the whiskers reach the extremes.
`BoxWhiskerChart[data, "Outliers"]` draws points beyond 1.5 interquartile
ranges separately.

```lemma
SeedRandom[4];
BoxWhiskerChart[{RandomVariate[NormalDistribution[0, 1], 100], RandomVariate[NormalDistribution[1, 2], 100]}, "Outliers", ChartLabels -> {"A", "B"}]
```

### ChartLabels, ChartLegends
Options of the charts: labels under the bars (or boxes), and a legend for the
colors of grouped bars or overlaid histograms.

### Ticks
`Ticks -> {xticks, yticks}` sets the tick marks of any plot or chart: each
`Automatic`, `None`, a list of positions, or a list of `{position, label}`.

```lemma
Plot[Sin[x], {x, 0, 2 Pi}, Ticks -> {{{Pi/2, "π/2"}, {Pi, "π"}, {3 Pi/2, "3π/2"}}, {-1, 0, 1}}]
```
