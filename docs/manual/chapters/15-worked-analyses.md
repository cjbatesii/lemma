# Worked analyses

The examples folder holds five notebooks that each work through a real data
set from question to answer. This chapter retells three of them in brief,
with their key steps, and summarizes the other two. Open the notebooks
(File > Open Example in the notebook) to see every step.

| Notebook | Data | Questions |
|---|---|---|
| `data-analysis.lnb` | 442 diabetes patients | What predicts how far the disease progresses? Are the differences real? |
| `co2-analysis.lnb` | weekly CO2 at Mauna Loa, 1958–2001 | How fast is CO2 rising, and how large is the seasonal cycle? |
| `retail-analysis.lnb` | 1,067,371 sales of an online gift shop | How is the business doing, and who are its customers? |
| `churn-model.lnb` | the same shop | Which customers will order again next quarter? |
| `forecast.lnb` | the same shop | How much will it sell each week through the Christmas season? |

## What predicts diabetes progression?

The study measured ten things about each patient at the start, and the
progression of the disease a year later. Which measurements matter?

```lemma
ds = Import["data/diabetes.csv", "Dataset"];
prog = N[Normal[ds[All, "progression"]]];
predictors = {"age", "sex", "bmi", "bp", "tc", "ldl", "hdl", "tch", "ltg", "glu"};
corr = ReverseSort[AssociationThread[predictors, Table[Round[Correlation[N[Normal[ds[All, p]]], prog], 0.01], {p, predictors}]]]
BarChart[corr, PlotLabel -> "Correlation with progression"]
```

BMI and `ltg` are the strongest single predictors; `hdl` ("good"
cholesterol) is the only one with a clear negative correlation. BMI alone
explains a third of the variation; all ten together explain half:

```lemma
rows = N[Values[Normal[ds[All, Append[predictors, "progression"]]]]];
vars = Symbol /@ predictors;
m1 = LinearModelFit[rows[[All, {3, 11}]], bmi, bmi];
m2 = LinearModelFit[rows, vars, vars];
{m1["AdjustedRSquared"], m2["AdjustedRSquared"]}
m2["ParameterTable"]
```

Now a surprise. On their own, the two sexes progress about equally:

```lemma
bySex = ds[GroupBy["sex"], All, "progression"];
TTest[N[Values[bySex]], 0, "TestDataTable"]
```

But in the full model, holding the other measurements fixed, sex matters
(t = −3.9, p < 0.001). The resolution is confounding: group 2 has higher BMI,
blood pressure and `ltg`, which predict more progression, and that hid its
lower progression for a given BMI in the raw comparison:

```lemma
ds[GroupBy["sex"], Mean, {"bmi", "bp", "ltg"}] // N
```

The lesson carries well beyond medicine: a difference (or its absence)
between two groups can reverse once you compare like with like.

## The carbon dioxide record

The chapters on [data](10-data.html) and [modeling](13-modeling.html) use
this record. In summary: from 1958 to 2001 carbon dioxide rose by 18%, from
315 to 371 parts per million, faster in later decades; on top of the rise is a
yearly cycle of about 6 ppm from May's peak to the autumn low, the northern
hemisphere's plants breathing in and out; and a seasonal ARIMA model fitted
to the years to 1998 forecasts the next three years to within about 1 ppm.

```lemma
co2 = Import["data/co2.csv", "Dataset"][Select[!MissingQ[#co2] && 1960 <= DateValue[#date, "Year"] <= 1999 &]];
decades = co2[GroupBy[10 Floor[DateValue[#date, "Year"]/10] &], Mean, "co2"]
Differences[Values[decades]]
```

The average rose by 10.6 ppm from the 1960s to the 1970s, then by 14.4 and
15.1 ppm: the rise was accelerating.

## A retail business, at scale

Every sale of a UK online gift shop over two years, from the UCI Machine
Learning Repository (Online Retail II, D. Chen, CC BY 4.0): a 43 MB Excel
workbook with one sheet per year. Loading both sheets takes about ten seconds.

```{.lemma .noweb}
file = "data/online_retail_II.xlsx";
Import[file, "Sheets"]
raw = Dataset[Join @@ Table[Normal[Import[file, {"Dataset", s}]], {s, 2}]];
Length[raw]
raw[1 ;; 3]
```

Real data needs cleaning before anything is counted: lines without a
customer, exact duplicates, cancellations (invoices starting with C), and
stock codes that are postage or fees rather than products.

```{.lemma .noweb}
cancelled = raw[Select[StringQ[#Invoice] && StringStartsQ[#Invoice, "C"] &]];
unique = DeleteDuplicates[Normal[raw]];
<|"lines" -> Length[raw], "no customer ID" -> raw[Count[_Missing], "Customer ID"],
  "exact duplicates" -> Length[raw] - Length[unique], "cancellation lines" -> Length[cancelled]|>
isProduct[code_] := IntegerQ[code] || StringMatchQ[code, DigitCharacter.. ~~ ___]
sales = Dataset[unique][Select[
    !MissingQ[#["Customer ID"]] && IntegerQ[#Invoice] && #Quantity > 0 && #Price > 0 && isProduct[#StockCode] &]];
sales = sales[All, Join[#, <|"Revenue" -> #Quantity #Price,
    "Month" -> DateObject[DateValue[#InvoiceDate, {"Year", "Month"}], "Month"]|>] &];
Length[sales]
Total[sales[All, "Revenue"]]
```

After cleaning, 776,577 lines remain, and the shop took £17.1 million.
Revenue by month shows the business's rhythm: each autumn sales roughly
double as customers stock up for Christmas.

```{.lemma .noweb}
monthly = KeyDrop[KeySort[sales[GroupBy["Month"], Total, "Revenue"]], DateObject[{2011, 12}, "Month"]];
DateListPlot[Normal[monthly] /. Rule -> List, PlotLabel -> "Revenue by month (£)"]
```

How concentrated are sales? Rank customers by what they spent:

```{.lemma .noweb}
spend = ReverseSort[Values[sales[GroupBy["Customer ID"], Total, "Revenue"]]];
share = Accumulate[spend]/Total[spend];
n = Length[spend];
{n, share[[Ceiling[0.2 n]]], share[[Ceiling[0.01 n]]]}
```

The top fifth of the 5,852 customers bring 77% of the revenue, and the top
1% bring 32%. The notebook goes on to cohort retention, RFM segments (1,517
"Champions" bring 70% of revenue; 713 "At risk" customers are the win-back
list) and returns (cancellations undo 4.2% of sales), and writes the results
to an Excel workbook. Its 6,548 numbers are checked against the same analysis
in pandas.

## Which customers will come back?

`churn-model.lnb` stands on 1 September 2011 and, from each customer's
history before that day, predicts whether they will order in the next three
months. It builds features (recency, tenure, orders, spend, products,
country), holds back 30% of customers, fits a logistic regression to see what
matters, and tests a classifier on the held-back customers:

```{.lemma .noeval}
lm = LogitModelFit[rows /@ train, {r, t, o, s, p, uk}, {r, t, o, s, p, uk}];
clf = Classify[Dataset[train][All, KeyDrop["Customer ID"]] -> "Buys", Method -> "LogisticRegression"];
cm = ClassifierMeasurements[clf, Dataset[test][All, KeyDrop["Customer ID"]] -> "Buys"];
{cm["Accuracy"], cm["AreaUnderROCCurve"]}
```

Recency matters most (each 30 days since the last order cuts the odds of
ordering again by 10%), then the number of past orders. The model is right
71% of the time on unseen customers (AUC 0.78), against 69% for the simple
rule "ordered in the last 90 days": most of what can be predicted is in
recency and frequency. Its real value is the ranking: of the fifth of
customers it rates least likely to return, 86% did not, against 57% overall,
which is the list to send a win-back offer to first. k-means then finds four
groups, from frequent recent buyers (83% ordered again) to one-time buyers
gone quiet (19%).

## Forecasting the Christmas season

`forecast.lnb` asks, on 1 September 2011, how much the shop will sell each
week through the autumn. It compares a seasonal ARIMA with a 52-week season
against models without a season and against "the same week last year":

```{.lemma .noeval}
seasonal = TimeSeriesModelFit[train, {"SARIMA", {{Automatic, 0, Automatic}, {0, 1, 0}, 52}}];
forecast = TimeSeriesForecast[seasonal, {13}];
limits = seasonal["PredictionLimits"][Range[93, 105]];
```

Models without a season miss the autumn surge and put the quarter about 40%
too low. The seasonal model came within 2.6% of the quarter's total (3.02
million forecast, 3.10 million actual), though single weeks were off by 18%
on average, and its 95% limits held the actual figure in only 10 of 13 weeks:
with one earlier season to learn from, a model cannot know how much one
autumn differs from the next. The practical advice: plan on the quarter's
forecast, and treat any single week's as rough.
