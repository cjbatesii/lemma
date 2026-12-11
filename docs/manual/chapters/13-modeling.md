# Modeling and forecasting

A model summarizes how one quantity depends on others, well enough to
predict it. This chapter fits regression models to the diabetes data,
classifies patients, finds groups among them, and finally forecasts a time
series, the Mauna Loa carbon dioxide record.

```lemma
ds = Import["data/diabetes.csv", "Dataset"];
rows = Normal[ds[All, {"bmi", "bp", "ltg", "progression"}]] /. a_Association :> N[Values[a]];
rows[[1 ;; 3]]
```

Each row holds a patient's BMI, blood pressure (`bp`), a blood serum
measurement (`ltg`) and the progression of the disease a year later.

## Linear regression

`LinearModelFit` fits progression as a linear function of the other three
and reports how sure it is of each coefficient:

```lemma
lm = LinearModelFit[rows, {bmi, bp, ltg}, {bmi, bp, ltg}];
lm["ParameterTable"]
lm["RSquared"]
```

All three measurements matter (every p-value is tiny), and together they
explain 48% of the variation in progression (R² = 0.48). Each extra point of
BMI adds about 6.5 to the expected progression, holding the others fixed.
BMI alone explains 34%:

```lemma
LinearModelFit[rows[[All, {1, 4}]], bmi, bmi]["RSquared"]
```

The model is a function, so it predicts for a new patient, with a confidence
interval for each coefficient:

```lemma
lm[30, 95, 5.]
lm["ParameterConfidenceIntervals"]
```

Residuals show what the model misses. Plotted against the fitted values,
they should be a shapeless cloud:

```lemma
ListPlot[Transpose[{lm["PredictedResponse"], lm["FitResiduals"]}], AxesLabel -> {"fitted", "residual"}]
```

`Fit` gives just the least-squares formula, for any basis functions, such as
a quadratic:

```lemma
Fit[rows[[All, {1, 4}]], {1, bmi, bmi^2}, bmi]
```

## Logistic regression

To predict a yes-or-no outcome, such as progression above 200, logistic
regression models the probability. The last column becomes 1 or 0:

```lemma
high = Map[Append[Most[#], If[Last[#] > 200, 1, 0]] &, rows];
lg = LogitModelFit[high, {bmi, bp, ltg}, {bmi, bp, ltg}];
lg["ParameterTable"]
lg[30, 100, 5.]
```

A patient with BMI 30, blood pressure 100 and ltg 5 has a 53% chance of
progression above 200, by this model. `"Deviance"`, `"AIC"` and the
pseudo-R² measures summarize the fit:

```lemma
{lg["Deviance"], lg["NullDeviance"], lg["LikelihoodRatioIndex"]}
```

## Classifiers and testing them honestly

A model should be judged on data it has not seen. Hold back a quarter of the
patients, train a classifier on the rest, and measure it on the held-back
ones:

```lemma
SeedRandom[5];
{train, test} = TakeDrop[RandomSample[high], 330];
c = Classify[Map[Most[#] -> Last[#] &, train]]
cm = ClassifierMeasurements[c, Map[Most[#] -> Last[#] &, test]];
cm["Accuracy"]
cm["ConfusionMatrix"]
cm["AreaUnderROCCurve"]
```

82% of the test patients are classified correctly. That sounds good, but 73%
of them have low progression, so always guessing "low" would score 73%. The
area under the ROC curve, 0.87, is a fairer measure: it is the chance that
the classifier ranks a random high-progression patient above a random low
one.

```lemma
1 - Mean[test[[All, -1]]] // N
cm["ROCCurve"]
```

`Classify` uses logistic regression with a ridge penalty, which matches
scikit-learn's standard pipeline. It also takes data as a `Dataset` with a
column to predict: `Classify[dataset -> "column"]`.

## Finding groups

`FindClusters` and `ClusteringComponents` group patients by similarity,
here on eight standardized measurements, without being told the outcome:

```lemma
X = Standardize[N[Normal[ds[All, {"age", "bmi", "bp", "tc", "ldl", "hdl", "ltg", "glu"}]] /. a_Association :> Values[a]]];
SeedRandom[1];
groups = ClusteringComponents[X, 3];
Tally[groups]
GroupBy[Transpose[{groups, rows[[All, 4]]}], First -> Last, Mean]
```

The three groups, found from the baseline measurements alone, differ
strongly in how far the disease went on to progress.

`PrincipalComponents` rotates the data so that the first few coordinates
carry most of the variation, which makes the groups visible in two
dimensions:

```lemma
pc = PrincipalComponents[X];
Variance[pc][[1 ;; 3]]/Total[Variance[pc]]
ListPlot[Table[Pick[pc[[All, {1, 2}]], groups, k], {k, 3}], PlotLegends -> {"group 1", "group 2", "group 3"}]
```

## Forecasting

The carbon dioxide record rises steadily and swings with the seasons. A
seasonal ARIMA model captures both. Monthly averages from 1965 (before that
the record has gaps):

```lemma
co2 = Import["data/co2.csv", "Dataset"];
co2 = co2[Select[!MissingQ[#co2] && DateValue[#date, "Year"] >= 1965 &]];
monthly = KeySort[co2[GroupBy[{DateValue[#date, "Year"], DateValue[#date, "Month"]} &], Mean, "co2"]];
series = KeyValueMap[{DateObject[Append[#1, 1]], #2} &, monthly];
Length[series]
```

Keep the last three years back to test the forecast, and let
`TimeSeriesModelFit` choose a seasonal model with a 12-month season:

```lemma
train = Select[series, DateValue[#[[1]], "Year"] < 1999 &];
test = Select[series, DateValue[#[[1]], "Year"] >= 1999 &];
m = TimeSeriesModelFit[train, {"SARIMA", 12}]
m["Process"]
m["ParameterTable"]
```

The choice is the classic "airline model", SARIMA(0,1,1)(0,1,1)~12~: one
difference to remove the trend, one seasonal difference to remove the cycle,
and a moving-average term for each. The residuals should look like noise,
and the Ljung–Box test agrees that they do:

```lemma
AutocorrelationTest[m["FitResiduals"], 24]
```

Forecast the three held-back years, with 95% prediction limits, and compare:

```lemma
fc = TimeSeriesForecast[m, {36}];
fc[[1 ;; 3]]
Sqrt[Mean[(fc[[All, 2]] - test[[All, 2]])^2]]
m["PredictionLimits"][test[[-1, 1]]]
test[[-1]]
```

Three years ahead, the forecasts are off by about 1.1 ppm on average, and
the last month's actual value lies within its prediction interval.

```lemma
lims = Table[{d, m["PredictionLimits"][d]}, {d, fc[[All, 1]]}];
DateListPlot[{Take[train, -60], test, fc, Map[{#[[1]], #[[2, 1]]} &, lims], Map[{#[[1]], #[[2, 2]]} &, lims]},
  PlotLegends -> {"history", "actual", "forecast", "lower 95%", "upper 95%"}]
```
