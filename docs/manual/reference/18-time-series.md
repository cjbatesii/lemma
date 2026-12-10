# Time series and forecasting

## Processes

A process describes how a series is generated: each value from earlier
values (autoregressive terms, a) and earlier random shocks (moving-average
terms, b), with shocks of variance v. Processes are written in Mathematica's
form, with an optional constant c first.

### ARProcess
`ARProcess[{a1, ..., ap}, v]` is x[t] = a1 x[t-1] + … + ap x[t-p] + e[t];
`ARProcess[c, {a...}, v]` adds a constant c.

### MAProcess
`MAProcess[{b1, ..., bq}, v]` is x[t] = e[t] + b1 e[t-1] + … + bq e[t-q].

### ARMAProcess
`ARMAProcess[{a...}, {b...}, v]` has both kinds of term.

### ARIMAProcess
`ARIMAProcess[{a...}, d, {b...}, v]` is an ARMA process for the d-th
differences of the series, for series that wander rather than return to a
level.

### SARMAProcess, SARIMAProcess
Seasonal versions, with a season of s steps (12 for monthly data with a
yearly pattern, 52 for weekly):
`SARMAProcess[{a...}, {b...}, {s, {alpha...}, {beta...}}, v]` and
`SARIMAProcess[{a...}, d, {b...}, {s, {alpha...}, D, {beta...}}, v]`, where
alpha and beta are the seasonal AR and MA terms and D the number of seasonal
differences.

```{.lemma .unevaluated}
ARProcess[{0.6, -0.2}, 1]
ARMAProcess[1, {0.5}, {0.3}, 1]
SARIMAProcess[{0.3}, 1, {}, {12, {}, 1, {-0.5}}, 1]
```

### RandomFunction
`RandomFunction[process, {n}]` simulates a path of n values, as a list (in
Mathematica, a `TemporalData` object).

```lemma
SeedRandom[7];
x = RandomFunction[ARProcess[{0.6, -0.2}, 1], {200}];
ListLinePlot[x]
```

### CorrelationFunction, PartialCorrelationFunction
The autocorrelations (at lags 0 to h) and partial autocorrelations (lags 1 to
h) of a process, exactly, or of data, estimated. They are the usual guide to
the orders of a model: an AR(p) process has partial autocorrelations that cut
off after lag p.

```lemma
CorrelationFunction[ARProcess[{0.6, -0.2}, 1], {4}]
PartialCorrelationFunction[ARProcess[{0.6, -0.2}, 1], {3}]
SeedRandom[7]; x = RandomFunction[ARProcess[{0.6, -0.2}, 1], {200}];
CorrelationFunction[x, {4}]
```

## Fitting and forecasting

### TimeSeriesModelFit, TimeSeriesModel
`TimeSeriesModelFit[data]` fits an ARIMA model, choosing its orders, and
gives a `TimeSeriesModel`. `TimeSeriesModelFit[data, {"family", orders}]`
fixes the family (`"AR"`, `"MA"`, `"ARMA"`, `"ARIMA"`, `"SARMA"` or
`"SARIMA"`) and orders; each order can be a number, `Automatic`, or a list
or span to choose among. `{"SARIMA", 12}` chooses a seasonal model with a
12-step season.

The data are a list of numbers, or `{date, value}` pairs spaced evenly in
days or months, in which case forecasts carry dates.

Estimates maximize the exact Gaussian likelihood (a Kalman filter on the
state-space form), as statsmodels' `ARIMA` does; orders are chosen by AIC
(or BIC, with `Method -> {"SelectionCriterion" -> "BIC"}`) over a grid, with
the number of differences from the KPSS test and the seasonal differences
from the seasonal strength, as R's `auto.arima` does. Lemma may therefore
choose a different model than Mathematica's stepwise search would.

```lemma
SeedRandom[7]; x = RandomFunction[ARProcess[{0.6, -0.2}, 1], {200}];
m = TimeSeriesModelFit[x]
m["Process"]
m["ParameterTable"]
m["CandidateSelectionTable"]
TimeSeriesModelFit[x, {"ARIMA", {2, 0, 0}}]["Process"]
```

A model answers `m["property"]`: `"Process"`, `"ParameterTable"`,
`"ErrorVariance"`, `"AIC"`, `"BIC"`, `"AICc"`, `"CandidateSelectionTable"`,
`"FitResiduals"` and `"LjungBoxValues"`. `m[t]` is the data at step t, or the
forecast beyond the end (a date, for dated data), and
`m["PredictionLimits"][t]` its 95% prediction interval
(`ConfidenceLevel -> 0.9` for others).

```lemma
SeedRandom[7]; x = RandomFunction[ARProcess[{0.6, -0.2}, 1], {200}];
m = TimeSeriesModelFit[x, {"AR", 2}];
m[201]
m["PredictionLimits"][201]
```

### TimeSeriesForecast
`TimeSeriesForecast[m, {n}]` gives `{t, forecast}` for the next n steps;
`TimeSeriesForecast[process, data, {n}]` forecasts from a given process.

```lemma
SeedRandom[7]; x = RandomFunction[ARProcess[{0.6, -0.2}, 1], {200}];
TimeSeriesForecast[TimeSeriesModelFit[x, {"AR", 2}], {3}]
TimeSeriesForecast[ARProcess[{0.6, -0.2}, 1], x, {3}]
```

### AutocorrelationTest
`AutocorrelationTest[data, k]` tests whether data (often a model's residuals)
are uncorrelated up to lag k, by the Ljung–Box test (k is Log[n] rounded up
if left out); `"BoxPierce"` as a last argument uses the Box–Pierce test. A
small p-value means the model has left structure in the residuals.

```lemma
SeedRandom[7]; x = RandomFunction[ARProcess[{0.6, -0.2}, 1], {200}];
AutocorrelationTest[x]
AutocorrelationTest[TimeSeriesModelFit[x]["FitResiduals"], 10]
```
