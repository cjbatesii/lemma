# Working with data

This chapter follows a dataset from file to answer: importing it, looking at
it, selecting and grouping, cleaning, working with dates, and writing results
out. It uses two data sets that come with Lemma (and are built into the web
version): `diabetes.csv`, baseline measurements of 442 diabetes patients and
how far their disease progressed a year later (from Efron and colleagues,
"Least Angle Regression", 2004), and `co2.csv`, weekly carbon dioxide
readings from Mauna Loa from 1958 to 2001.

## Importing

`Import` reads a CSV file as a list of rows; with `"Dataset"` it uses the
first row as column names and gives a `Dataset`, which shows as a table:

```lemma
ds = Import["data/diabetes.csv", "Dataset"];
Length[ds]
ds[1 ;; 5]
```

Numbers come in as numbers, dates written like `1958-03-29` as dates, and
empty cells as `Missing[]`. Excel workbooks are read the same way
(`Import["file.xlsx", "Dataset"]`), sheet by sheet.

## Asking questions of a dataset

A query is written `ds[rows, columns]`. `All` means every row; a column is
named by its header:

```lemma
ds[1 ;; 8, "bmi"]
ds[Mean, "bmi"] // N
ds[Max, "progression"]
ds[{1, 2, 3}, {"age", "bmi"}]
```

The first part of a query can be any function of the whole table, the later
parts functions of each row or column. Here are the oldest patients, the ones
with the most progression, and the rows that meet a condition:

```lemma
ds[TakeLargestBy[#age &, 3], {"age", "sex", "bmi"}]
ds[TakeLargestBy[#progression &, 3], {"age", "bmi", "progression"}]
ds[Select[#bmi > 40 &], {"age", "bmi", "progression"}]
```

In `#bmi > 40 &`, `#bmi` is the row's value in the column `bmi`.

## Grouping

`GroupBy` splits the rows by a column, or by any function of a row, and the
next part of the query summarizes each group:

```lemma
ds[GroupBy["sex"], Length]
ds[GroupBy["sex"], Mean, "progression"] // N
ds[GroupBy[#age >= 50 &], Mean, {"bmi", "progression"}] // N
```

Two `GroupBy`s make a cross-tabulation, a pivot table:

```lemma
ds[GroupBy[#bmi >= 30 &], GroupBy["sex"], Length]
```

`Counts` and `Tally` count values, and `BinCounts` counts within ranges:

```lemma
bmi = Normal[ds[All, "bmi"]];
BinCounts[bmi, {15, 45, 5}]
Histogram[bmi, {15, 45, 2.5}, AxesLabel -> {"BMI", "patients"}]
```

## Adding columns

A function that adds a key to each row adds a column. Here, a BMI band from
the usual cut-offs:

```lemma
band[b_] := Which[b < 18.5, "under", b < 25, "normal", b < 30, "over", True, "obese"]
ds2 = ds[All, Append[#, "band" -> band[#bmi]] &];
ds2[GroupBy["band"], Mean, "progression"] // N
```

## Cleaning

Real data has gaps. The CO2 record has weeks with no reading:

```lemma
co2 = Import["data/co2.csv", "Dataset"];
Length[co2]
Count[Normal[co2[All, "co2"]], _Missing]
```

Statistics of a column with `Missing[]` values in it are left as formulas,
so a gap is never silently ignored. Remove the gaps first:

```lemma
co2 = co2[Select[!MissingQ[#co2] &]];
Length[co2]
co2[Mean, "co2"]
```

Text is cleaned with the string functions and string patterns: trimming,
changing case, replacing and extracting:

```lemma
raw = {"  Alice Smith ", "BOB JONES", "carol  white"};
clean = StringReplace[ToLowerCase[StringTrim[raw]], WhitespaceCharacter .. -> " "]
StringCases["Order #1043 shipped 2024-03-05; order #1077 pending", "#" ~~ d : DigitCharacter .. :> ToExpression[d]]
```

## Dates

Dates sort, compare and group, and `DateValue` takes them apart. The CO2
readings by year:

```lemma
yearly = co2[GroupBy[DateValue[#date, "Year"] &], Mean, "co2"];
Take[yearly, 3]
Take[yearly, -3]
```

Over the record, carbon dioxide rose by about 18%:

```lemma
(Last[yearly] - First[yearly])/First[yearly]
```

`DateListPlot` plots values against dates. The seasonal cycle, from plants
growing and decaying in the northern summer and winter, rides on the
long-term rise:

```lemma
pairs = Values /@ Normal[co2];
DateListPlot[pairs, AxesLabel -> {None, "ppm"}]
```

Averaging by month of the year over the last ten years of the record shows
the cycle on its own: carbon dioxide peaks in May and is lowest in September
or October.

```lemma
recent = Select[pairs, DateValue[#[[1]], "Year"] >= 1992 &];
seasonal = GroupBy[recent, DateValue[#[[1]], "Month"] & -> Last, Mean];
KeySort[seasonal]
BarChart[Values[KeySort[seasonal]] - Mean[Values[seasonal]], ChartLabels -> Range[12]]
```

The bars include the trend within each year, so the later months sit a
little higher than the cycle alone would put them.

## Joining tables

`JoinAcross` combines two tables that share a key column, like a database
join:

```lemma
patients = {<|"id" -> 1, "name" -> "Ann"|>, <|"id" -> 2, "name" -> "Bo"|>, <|"id" -> 3, "name" -> "Cy"|>};
visits = {<|"id" -> 1, "date" -> DateObject[{2024, 3, 1}]|>, <|"id" -> 3, "date" -> DateObject[{2024, 3, 4}]|>, <|"id" -> 1, "date" -> DateObject[{2024, 4, 2}]|>};
Dataset[JoinAcross[visits, patients, "id"]]
Dataset[JoinAcross[patients, visits, "id", "Left"]]
```

## Writing results

`Export` writes a list of rows or a dataset as CSV or Excel. An Excel file
from a dataset gets a bold, frozen header row, and several sheets can be
written at once:

```{.lemma .noeval}
Export["yearly-co2.csv", KeyValueMap[{#1, #2} &, yearly]]
Export["diabetes-summary.xlsx", {"By sex" -> summary, "Data" -> ds}]
```

## Databases

Lemma reads and writes SQLite databases with the functions of Mathematica's
DatabaseLink, so a large table can live in a database file and be queried
with SQL. A table is written once from a dataset:

```{.lemma .noweb}
db = OpenSQLConnection[JDBC["SQLite(Memory)"]];
SQLExecute[db, "CREATE TABLE patients (age INTEGER, sex INTEGER, bmi REAL, progression INTEGER)"];
SQLInsert[db, "patients", ds[All, {"age", "sex", "bmi", "progression"}]]
SQLExecute[db, "SELECT sex, COUNT(*), AVG(progression) FROM patients GROUP BY sex"]
SQLExecute[db, "SELECT age, bmi FROM patients WHERE bmi > `1` ORDER BY bmi DESC", {40}]
CloseSQLConnection[db];
```

Values in the query are written `` `1` ``, `` `2` ``, … and given in a list.
They are passed to the database separately from the query text, so a value
can never change what the query does.
