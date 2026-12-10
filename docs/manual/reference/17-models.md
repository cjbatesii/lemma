# Models, classifiers and clusters

## Least squares

### Fit
`Fit[data, funs, x]` is the least-squares combination of the functions funs
of x. The data are `{x, y}` pairs (or rows `{x1, x2, ..., y}` with a list of
variables), or plain y values at x = 1, 2, ….

```lemma
data = {{1, 2.1}, {2, 3.9}, {3, 6.2}, {4, 7.8}, {5, 10.1}};
Fit[data, {1, x}, x]
Fit[data, {1, x, x^2}, x]
```

### LinearModelFit, FittedModel
`LinearModelFit[data, funs, vars]` fits a linear model and gives a
`FittedModel`, which evaluates like a function, `model[x]`, and answers
questions about the fit, `model["property"]`. A constant term is included
unless `IncludeConstantBasis -> False`.

```lemma
data = {{1, 2.1}, {2, 3.9}, {3, 6.2}, {4, 7.8}, {5, 10.1}};
m = LinearModelFit[data, x, x]
m["ParameterTable"]
m[6]
m["RSquared"]
m["ParameterConfidenceIntervals"]
Normal[m]
```

| Property | |
|---|---|
| `"BestFit"` | the fitted expression (also `Normal[model]`) |
| `"BestFitParameters"` | the coefficients |
| `"ParameterTable"` | estimates, standard errors, t-statistics and p-values |
| `"ParameterErrors"`, `"ParameterTStatistics"`, `"ParameterPValues"` | the columns of that table |
| `"ParameterConfidenceIntervals"`, `"ParameterConfidenceIntervalTable"` | 95% intervals for the coefficients |
| `"RSquared"`, `"AdjustedRSquared"` | the coefficient of determination, plain and adjusted |
| `"EstimatedVariance"` | the variance of the errors |
| `"FitResiduals"`, `"PredictedResponse"`, `"Response"` | residuals, fitted values, the data's y values |
| `"DegreesOfFreedom"` | n minus the number of parameters |
| `"BasisFunctions"`, `"Variables"`, `"Properties"` | what the model was built from, and this list |

Several variables:

```lemma
rows = {{1, 2, 5.1}, {2, 1, 5.9}, {3, 4, 10.2}, {4, 3, 10.8}, {5, 6, 15.1}, {6, 4, 15.2}};
LinearModelFit[rows, {u, v}, {u, v}]["ParameterTable"]
```

### IncludeConstantBasis
`IncludeConstantBasis -> False` fits a model without a constant term
(through the origin); R² is then measured from zero, as in Mathematica. It is
also an option of `TimeSeriesModelFit`.

```lemma
LinearModelFit[{{1, 2.1}, {2, 3.9}, {3, 6.2}}, x, x, IncludeConstantBasis -> False]["BestFitParameters"]
```

## Logistic regression

### LogitModelFit
`LogitModelFit[data, funs, vars]` fits a logistic regression: the
probability that a 0/1 response is 1, as `1/(1 + E^-(a + b x + ...))`. The
data rows end in the response. It has the properties of `LinearModelFit`
(with z-statistics), and `"Deviance"`, `"NullDeviance"`, `"AIC"`, `"BIC"`,
`"LogLikelihood"`, `"LikelihoodRatioStatistic"`, `"LikelihoodRatioIndex"`
(McFadden's pseudo-R²), `"CoxSnellPseudoRSquared"`,
`"NagelkerkePseudoRSquared"`, `"CovarianceMatrix"`, `"DevianceResiduals"`
and `"LinearPredictor"`. Data that are perfectly separated, where the
estimates would run off to infinity, give a message instead of an answer.

```lemma
data = {{0.5, 0}, {1.0, 0}, {1.5, 1}, {2.0, 0}, {2.5, 1}, {3.0, 1}, {3.5, 1}, {1.2, 1}, {2.8, 0}};
lm = LogitModelFit[data, x, x]
lm["ParameterTable"]
lm[2.]
{lm["Deviance"], lm["AIC"], lm["LikelihoodRatioIndex"]}
```

## Classifiers

### Classify, ClassifierFunction
`Classify[training]` learns to predict a class from examples and gives a
`ClassifierFunction`. Training data can be `{x1 -> class1, ...}`, `{xs} ->
{classes}`, `<|class -> {xs}, ...|>`, or a dataset (or list of associations)
`-> "column"` to predict one column from the others. An example can be a
number, a list, or an association of numbers and text; numbers are
standardized, text is one-hot encoded, and a missing value counts as the
column's mean.

`c[x]` gives the most likely class, `c[x, "Probabilities"]` every class's
probability, and `c[x, "Probability" -> class]` one of them.

```lemma
c = Classify[{1.0 -> "no", 1.5 -> "no", 2.0 -> "no", 2.6 -> "no", 2.4 -> "yes", 3.0 -> "yes", 3.5 -> "yes", 4.0 -> "yes"}]
c[3.2]
c[{1., 4.}]
c[2.8, "Probabilities"]
```

### LogisticRegression, L2Regularization
Lemma's `Classify` has one method: logistic regression (multinomial for more
than two classes) with a ridge penalty, `Method -> {"LogisticRegression",
"L2Regularization" -> 1}` by default. It does not search among methods, so
its answers are reproducible and explainable; they match scikit-learn's
`StandardScaler` followed by `LogisticRegression(C = 1/λ)`.

```lemma
c2 = Classify[{{1, "a"} -> 0, {2, "b"} -> 1, {3, "a"} -> 1, {0, "b"} -> 0}, Method -> {"LogisticRegression", "L2Regularization" -> 0.1}]
c2[{2.5, "a"}]
```

### ClassifierMeasurements, ClassifierMeasurementsObject
`ClassifierMeasurements[c, test]` measures a classifier on test data and
gives an object that answers `cm["property"]`: `"Accuracy"`,
`"ConfusionMatrix"`, `"ConfusionMatrixPlot"`, `"Precision"`, `"Recall"`,
`"F1Score"`, `"Specificity"` (per class), `"AreaUnderROCCurve"`,
`"ROCCurve"` and `"MeanCrossEntropy"`.

```lemma
c = Classify[{1.0 -> "no", 1.5 -> "no", 2.0 -> "no", 2.6 -> "no", 2.4 -> "yes", 3.0 -> "yes", 3.5 -> "yes", 4.0 -> "yes"}];
cm = ClassifierMeasurements[c, {1.2 -> "no", 3.8 -> "yes", 2.2 -> "no", 2.9 -> "yes", 3.1 -> "no"}]
cm["Accuracy"]
cm["ConfusionMatrix"]
cm["Recall"]
```

## Clusters and components

### FindClusters, ClusteringComponents, KMeans
`FindClusters[data, k]` divides the data into k clusters by k-means
(k-means++ seeding, ten starts, the best kept), and
`ClusteringComponents[data, k]` gives each point's cluster number.
`FindClusters[data -> labels, k]` returns the labels grouped. Unlike
Mathematica, Lemma needs the number of clusters: it is a choice the analyst
should make and defend. `Method -> "KMeans"` names the method explicitly.

```lemma
SeedRandom[1];
pts = Join[RandomVariate[NormalDistribution[0, 1], {20, 2}], RandomVariate[NormalDistribution[5, 1], {20, 2}]];
Length /@ FindClusters[pts, 2]
Tally[ClusteringComponents[pts, 2]]
```

### PrincipalComponents
`PrincipalComponents[m]` rotates the data (the rows of m, centered) onto its
principal components, in order of decreasing variance;
`Method -> "Correlation"` standardizes the columns first.

```lemma
PrincipalComponents[{{1, 2}, {2, 4.1}, {3, 5.9}, {4, 8.2}}]
```
