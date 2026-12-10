# Data: files, dates and databases

## Files

### Import
`Import["file"]` reads a file, choosing the format from its extension:

| Extension | What comes back |
|---|---|
| `.csv`, `.tsv` | a list of rows; numbers as numbers, ISO dates (`2024-03-05`) as dates, quoted fields handled, empty cells as `Missing[]` |
| `.xlsx`, `.xls`, `.xlsb`, `.ods` | every sheet's rows, as a list of sheets |
| `.txt` and others | the text, as one string |

`Import[file, "Dataset"]` uses the first row as column names and gives a
`Dataset`. For spreadsheets, `Import[file, "Sheets"]` lists the sheet names,
`Import[file, {"Data", sheet}]` reads one sheet (by name or number), and
`Import[file, {"Dataset", sheet}]` one sheet as a `Dataset`. Relative file
names are read from the current directory (the notebook's folder; see
`Directory`).

```{.lemma .noweb}
Import["data/co2.csv"][[1 ;; 3]]
co2 = Import["data/co2.csv", "Dataset"];
Length[co2]
co2[1]
```

In the web version the example data is built in, and File > Upload Data File
adds your own files.

### Export
`Export["file", expr]` writes expr in the format the extension names, and
gives the file name: graphics as `.svg`; lists of rows and datasets as
`.csv`, `.tsv` or `.xlsx`; anything else as text. An Excel file from a
`Dataset` has a bold, frozen header row, and `Export["file.xlsx", {"Sheet1"
-> data1, "Sheet2" -> data2}]` writes several sheets. Dates go out as Excel
dates.

```{.lemma .noeval}
Export["wave.svg", Plot[Sin[x], {x, 0, 10}]]
Export["summary.csv", {{"region", "units"}, {"West", 17}, {"East", 7}}]
Export["report.xlsx", {"Summary" -> summaryTable, "Raw" -> ds}]
```

## Dates

A date is a `DateObject`. Dates print as `Thu 29 Feb 2024`, compare with `<`
and `==`, sort, and work with `Max`, `Min`, `GroupBy` and `DateListPlot`.
They run from 100 million years before 1900 to 100 million after.

### DateObject
`DateObject[{y, m, d}]`, or with hours, minutes and seconds `{y, m, d, h,
min, s}`; `DateObject["text"]` reads a date written as `"2024-03-05"`,
`"3/5/2024"` (month first) or `"March 5, 2024"`.

```lemma
DateObject[{2024, 2, 29}]
DateObject["March 5, 2024"]
DateObject[{2024, 1, 31, 14, 30, 0}]
```

### DateObjectQ
`True` for a date.

```lemma
DateObjectQ[DateObject[{2024, 1, 1}]]
```

### Now, Today
The current date and time, and today's date (at midnight), in the computer's
time zone.

```{.lemma .nocheck}
Now
Today
```

### DatePlus
`DatePlus[date, n]` adds n days; `DatePlus[date, {n, "unit"}]` adds n years,
months, weeks, days, hours, minutes or seconds. Adding a month to 31 January
gives the last day of February.

```lemma
DatePlus[DateObject[{2024, 1, 31}], {1, "Month"}]
DatePlus[DateObject[{2024, 2, 29}], 10]
DatePlus[DateObject[{2024, 2, 29}], {-1, "Year"}]
```

### DateDifference
`DateDifference[d1, d2]` is the number of days from d1 to d2;
`DateDifference[d1, d2, "unit"]` in another unit (a fraction if need be), and
`DateDifference[d1, d2, {"Year", "Month", "Day"}]` in whole units, largest
first.

```lemma
DateDifference[DateObject[{2024, 1, 1}], DateObject[{2024, 3, 1}]]
DateDifference[DateObject[{2000, 5, 1}], DateObject[{2024, 3, 1}], "Year"]
DateDifference[DateObject[{2000, 5, 1}], DateObject[{2024, 3, 1}], {"Year", "Month", "Day"}]
```

### DateRange
`DateRange[d1, d2]` lists the days from d1 to d2; `DateRange[d1, d2, {n,
"unit"}]` in steps.

```lemma
DateRange[DateObject[{2024, 1, 1}], DateObject[{2024, 1, 22}], {1, "Week"}]
DateRange[DateObject[{2024, 1, 31}], DateObject[{2024, 5, 31}], {1, "Month"}]
```

### DateValue, DateList
`DateValue[date, "part"]` gives one part of a date: `"Year"`, `"Month"`,
`"Day"`, `"Hour"`, `"Minute"`, `"Second"`, `"DayName"`, `"MonthName"`,
`"Quarter"`, `"Week"` or `"DayOfYear"`; a list of parts gives a list.
`DateList[date]` is `{y, m, d, h, min, s}`.

```lemma
d = DateObject[{2024, 2, 29}];
DateValue[d, "Month"]
DateValue[d, {"Year", "Quarter", "DayOfYear"}]
DateList[d]
```

### DayName, Monday, Tuesday, Wednesday, Thursday, Friday, Saturday, Sunday
`DayName[date]` is the day of the week, one of the seven symbols.

```lemma
DayName[DateObject[{2024, 2, 29}]]
DayName[DateObject[{1969, 7, 20}]] === Sunday
```

### DateString
`DateString[date]` writes a date as text; `DateString[date, "ISODate"]` as
`2024-02-29`, `"ISODateTime"` with the time, and `DateString[date, {"elem",
...}]` builds the text from parts such as `"Year"`, `"Month"`, `"Day"`,
`"MonthName"`, `"DayName"` and literal strings.

```lemma
d = DateObject[{2024, 2, 29}];
DateString[d]
DateString[d, "ISODate"]
DateString[d, {"MonthName", " ", "Day", ", ", "Year"}]
```

### LeapYearQ
`True` for a leap year, given as a year or a date.

```lemma
LeapYearQ /@ {1900, 2000, 2024}
```

### AbsoluteTime, FromAbsoluteTime, UnixTime, FromUnixTime
`AbsoluteTime[date]` is the number of seconds since the start of 1900, as in
Mathematica; `UnixTime[date]` since the start of 1970. `FromAbsoluteTime` and
`FromUnixTime` go back to dates.

```lemma
AbsoluteTime[DateObject[{2024, 2, 29}]]
UnixTime[DateObject[{2024, 2, 29}]]
FromUnixTime[0]
FromAbsoluteTime[3.9*^9]
```

### DateListPlot
`DateListPlot[{{date, value}, ...}]` plots values against dates, with as many
date labels on the axis as fit. Several series can be given in a list, and
`Missing[]` values leave gaps.

```lemma
DateListPlot[Table[{DatePlus[DateObject[{2024, 1, 1}], {i, "Month"}], Sin[i/2.] + i/10}, {i, 0, 23}]]
```

## Smoothing series

### MovingAverage
`MovingAverage[list, n]` averages each run of n consecutive values; the
result is n - 1 values shorter.

```lemma
MovingAverage[{1, 2, 3, 4, 5}, 2]
MovingAverage[{1., 5., 3., 8., 6., 9.}, 3]
```

### MovingMedian
The same with medians, which ignore single outliers.

```lemma
MovingMedian[{1, 9, 2, 8, 3}, 3]
```

### ExponentialMovingAverage
`ExponentialMovingAverage[list, a]` starts at the first value and moves a of
the way toward each new one: y[i] = y[i-1] + a (x[i] - y[i-1]).

```lemma
ExponentialMovingAverage[{1, 2, 3, 4}, 0.5]
```

## SQL databases

Lemma reads and writes SQLite databases with Mathematica's DatabaseLink
functions (in the desktop version; the web version has no database).

### OpenSQLConnection, JDBC, SQLConnection
`OpenSQLConnection[JDBC["SQLite", "file.db"]]` opens a database file (and
creates it if it does not exist); `JDBC["SQLite(Memory)"]` makes a database
in memory. The result is an `SQLConnection`, used by the other functions.

### SQLExecute
`SQLExecute[conn, "sql"]` runs a statement and gives the rows a query
returns, or the number of rows a change affected. `` `1` ``, `` `2` ``, … in
the SQL are filled from a list of values given next, which are passed to
SQLite separately from the query, so a value can never change what the query
does. `"ShowColumnHeadings" -> True` adds the column names as a first row,
and `"Dataset"` as the last argument gives a `Dataset`. `NULL` comes back as
`Null` (`Missing[]` in a `Dataset`), and ISO date text as dates.

### SQLInsert
`SQLInsert[conn, "table", {"col1", ...}, {{v1, ...}, ...}]` inserts rows;
`SQLInsert[conn, "table", ds]` inserts a whole `Dataset`.

### SQLTableNames, SQLColumnNames
The tables in the database, and the `{table, column}` pairs of a table.

### CloseSQLConnection, SQLConnections
Close a connection; list the open ones.

```{.lemma .noweb}
conn = OpenSQLConnection[JDBC["SQLite(Memory)"]];
SQLExecute[conn, "CREATE TABLE sales (region TEXT, units INTEGER)"]
SQLInsert[conn, "sales", {"region", "units"}, {{"West", 12}, {"East", 7}, {"West", 5}}]
SQLExecute[conn, "SELECT region, SUM(units) FROM sales GROUP BY region"]
SQLExecute[conn, "SELECT * FROM sales WHERE units > `1`", {6}]
SQLExecute[conn, "SELECT * FROM sales", "Dataset"]
SQLTableNames[conn]
SQLColumnNames[conn, "sales"]
CloseSQLConnection[conn]
```
