"""Robustness fuzzer: feed Lemma malformed and extreme input, report crashes and hangs.

Each case runs in its own lemma-console process with a time limit, so one
crash or hang can't hide another. Inputs come from three sources:
  * hand-picked edge cases (huge numbers, deep nesting, empty and broken input),
  * every example notebook, run whole,
  * random mutations: a notebook replayed up to one line, with that line
    garbled (characters deleted, swapped, or replaced by stray brackets,
    operators and special values), so the garbage meets real data.

A wrong answer is not this script's business (the check_*.py scripts cover
correctness); a panic, a crash or a hang is.

  python validation/fuzz.py [--cases N] [--seed S] [--timeout SEC] [--strict]
"""
import argparse, glob, json, os, random, subprocess, sys, tempfile

try:
    import resource

    def _limit():  # 4 GB of memory per case, so a runaway allocation fails instead of swapping
        resource.setrlimit(resource.RLIMIT_AS, (4 << 30, 4 << 30))
except ImportError:  # Windows
    _limit = None

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CONSOLE = os.environ.get("LEMMA_CONSOLE") or os.path.join(ROOT, "target", "debug", "lemma-console")
DATA = os.path.join(ROOT, "examples", "data", "").replace("\\", "/")
# cases run in a scratch folder, so whatever they Export lands there, not in the repo
WORK = tempfile.mkdtemp(prefix="lemma-fuzz-")

EDGE = [
    "", " ", ";", ";;", "[", "]", "{", "}", "(", ")", "<|", "|>", "\"", "\"abc", "(*", "*)", "(* (* *)",
    "f[", "f[[1]]", "{1,2,3}[[0]]", "{1,2,3}[[5]]", "{1,2,3}[[-4]]", "{}[[1]]", "Part[{1}, 1, 1]",
    "1/0", "0/0", "0^0", "0^-1", "Infinity - Infinity", "Infinity/Infinity", "0 Infinity",
    "Log[0]", "Log[0.]", "Sqrt[-1.]", "ArcSin[2.]", "Gamma[0]", "Gamma[-1]", "Factorial[-1]",
    "10^10^5", "2^100000 // Length", "IntegerDigits[3^20000] // Length", "N[Pi, 0]", "N[Pi, -5]",
    "Mod[5, 0]", "Quotient[5, 0]", "GCD[]", "LCM[0, 0]", "PowerMod[2, -1, 4]", "Binomial[-3, 2]",
    "Prime[0]", "Prime[-1]", "PrimeQ[-7]", "FactorInteger[0]", "FactorInteger[1]", "FactorInteger[-12]",
    "Range[0]", "Range[-3]", "Range[1, 10, 0]", "Range[1, 10, -1]", "Table[i, {i, 0}]", "Table[i, {i, 1, 5, 0}]",
    "Nest[f, x, -1]", "NestList[f, x, -1]", "Take[{1,2,3}, 5]", "Drop[{1,2,3}, 5]", "Partition[{1,2,3}, 0]",
    "First[{}]", "Last[{}]", "Rest[{}]", "Max[{}]", "Min[{}]", "Mean[{}]", "Median[{}]", "Variance[{1}]",
    "StandardDeviation[{}]", "Quantile[{}, 0.5]", "Quantile[{1,2,3}, 2]", "Correlation[{1,1,1}, {1,2,3}]",
    "Total[{}]", "Accumulate[{}]", "Sort[{x, 1, \"a\", {}}]", "Union[{}]", "Tally[{}]", "Counts[{}]",
    "Histogram[{}]", "BarChart[{}]", "BoxWhiskerChart[{}]", "ListPlot[{}]", "Plot[x, {x, 1, 1}]",
    "Plot[1/x, {x, -1, 1}]", "Plot[x, {x, 1, 0}]", "Plot3D[x y, {x, 0, 0}, {y, 0, 1}]", "Plot[Indeterminate, {x, 0, 1}]",
    "Inverse[{{1,2},{2,4}}]", "Inverse[{}]", "Det[{}]", "Det[{{1,2}}]", "Eigenvalues[{}]", "Eigenvalues[{{1,2}}]",
    "Dot[{1,2},{1,2,3}]", "{{1,2},{3}} . {1,2}", "LinearSolve[{{0,0},{0,0}}, {1,1}]", "MatrixPower[{{1,1},{0,1}}, -1]",
    "Solve[]", "Solve[x]", "Solve[1 == 1, x]", "Solve[1 == 0, x]", "Solve[x^2 == -1, y]", "Solve[{x + y == 1, x + y == 2}, {x, y}]",
    "D[x, {x, -1}]", "D[x^2, {x, 100}]", "Integrate[]", "Integrate[1/x, {x, -1, 1}]", "Integrate[x, {x, 0, Infinity}]",
    "Limit[Sin[1/x], x -> 0]", "Series[1/x, {x, 0, -1}]", "Series[Exp[x], {x, 0, 200}]", "Sum[1/k, {k, 1, Infinity}]",
    "DSolve[y'[x] == y[x]^2 + x, y[x], x]", "DSolve[y''[x] == 0, y[x]]", "NDSolve[{y'[x] == y[x]^2, y[0] == 1}, y, {x, 0, 2}]",
    "NDSolve[{y'[x] == 1/(x - 1), y[0] == 0}, y, {x, 0, 2}]", "NIntegrate[1/x, {x, 0, 1}]", "FindRoot[x^2 + 1, {x, 1}]",
    "Fit[{}, {1, x}, x]", "Fit[{{1, 2}}, {1, x}, x]", "LinearModelFit[{{1, 1}, {1, 1}, {1, 1}}, x, x]",
    "LinearModelFit[{{1, 2}}, x, x][\"RSquared\"]", "TTest[{1}]", "TTest[{}]", "TTest[{1, 1, 1}]", "TTest[{{1,2},{3}}]",
    "ANOVA[{}]", "ANOVA[{{1, 2}}]", "IndependenceTest[{1}, {2}]", "CorrelationTest[{1, 2}, {1, 2}]",
    "PDF[NormalDistribution[0, 0], 1]", "PDF[NormalDistribution[0, -1], 1]", "CDF[BinomialDistribution[-1, 2], 1]",
    "InverseCDF[NormalDistribution[], 2]", "InverseCDF[NormalDistribution[], 0]", "InverseCDF[StudentTDistribution[0], 0.5]",
    "RandomVariate[NormalDistribution[], -1]", "RandomVariate[PoissonDistribution[-1]]", "RandomVariate[NormalDistribution[], 0]",
    "Import[\"no-such-file.csv\"]", "Import[\"\"]", "Import[\".\", \"Dataset\"]", "Export[\"\", {1}]", "Import[123]",
    "Association[1]", "<|a -> 1|>[[\"b\"]]", "<|a -> 1|>[b]", "Lookup[<||>, x]", "Dataset[{}]", "Dataset[{}][Mean]",
    "Dataset[{<|a -> 1|>}][All, \"b\"]", "Dataset[{<|a -> 1|>}][GroupBy[\"b\"]]", "Keys[1]", "Values[x]",
    "f[x_] := f[x]; f[1]", "g[x_] := g[x + 1]; g[1]", "h = h + 1; h", "x = x; x", "Clear[x]; x = {x}; x",
    "Nest[{#} &, 1, 100000] // Depth", "Fold[Plus, 0, Range[100000]]", "StringJoin[Table[\"a\", {100000}]] // StringLength",
    "ToExpression[\"1 +\"]", "ToExpression[\"\"]", "ToExpression[123]", "Symbol[\"\"]", "Symbol[\"1a\"]",
    "StringSplit[\"\", \"\"]", "StringReplace[\"abc\", \"\" -> \"x\"]", "StringTake[\"abc\", 10]", "Characters[\"\"]",
    "#", "#1", "##", "&", "#&", "#&[]", "Function[x][1, 2]", "(#1 + #2 &)[1]", "Apply[f, 1]", "Map[f, 1]",
    "a /. a -> a + 1", "a //. a -> a + 1", "x //. x -> {x}", "ReplaceRepeated[f[x], f[y_] -> f[f[y]]]",
    "If[]", "If[True]", "Which[]", "Switch[]", "Do[]", "While[True, Break[]]", "For[i = 0, i < 3, i++]", "Return[]",
    "Throw[1]", "Catch[]", "Module[{}, ]", "Module[x, x]", "Block[{x = 1}, x]", "With[{x = 1}, x = 2]",
    "Quiet[1/0]", "SetAttributes[f, Junk]", "Attributes[1]", "Hold[1 + 1] // ReleaseHold", "Evaluate[]",
    "N[Integrate[Exp[-x^2], {x, 0, 1}]]", "Expand[(x + y)^60] // Length", "Factor[x^60 - 1] // Length",
    "Simplify[]", "Together[1/x + 1/(x - x)]", "Apart[1/(x^2 - 1), y]", "Cancel[0/0]", "PolynomialGCD[0, 0]",
    "Det[Table[1/(i + j - 1), {i, 12}, {j, 12}]]", "Inverse[N[Table[1/(i + j - 1), {i, 14}, {j, 14}]]] // Length",
    "TrigReduce[Sin[x]^50] // Length", "TrigExpand[Sin[50 x]] // Length", "Round[1.5, 0]", "Round[x, 0.5]",
    "Floor[Infinity]", "Ceiling[ComplexInfinity]", "IntegerPart[1/0]", "Re[x]", "Arg[0]", "Abs[ComplexInfinity]",
    "ContinuedFraction[Pi, 0]", "Rationalize[0.1, 0]", "Chop[]", "Precision[1]", "Accuracy[0]",
    "TableForm[{}]", "MatrixForm[{}]", "Grid[{}]", "Graphics[{Point[{}]}]", "Graphics[Line[{{0}}]]", "Show[]",
    "Graphics3D[Polygon[{}]]", "GraphicsRow[{}]", "Legended[]", "Style[1, Red, Junk]", "Text[]",
    "Trace[Do[i, {i, 5000}]] // Length", "Trace[Trace[1 + 1]]", "Reap[Sow[1, {a, a}]]", "Reap[]", "Sow[]",
    "Reap[Sow[1], _, f, g]", "OptionValue[x]", "OptionValue[f, {1}, x]", "Options[1]", "SetOptions[f, 1]",
    "Manipulate[x, {x, 1, 0}]", "Manipulate[x]", "Manipulate[x, {x, {}}]", "Manipulate[x, {x, 0, Infinity}]",
    "Manipulate[x, {{x}, 0, 1}]", "Message[f::x]", "Message[1]", "x::y = 3", "?Sin", "?x", "BeginPackage[]",
    "End[]", "EndPackage[]", "Needs[\"Nope`\"]", "Needs[1]", "Get[]", "Get[\".\"]", "<< nope",
    "MatchQ[{}, {Repeated[_, {-1, 2}]}]", "MatchQ[{1}, Repeated[x, {5, 2}]]", "f[OptionsPattern[]] := 1; f[1]",
    "Pick[{1, 2}, {True}]", "Pick[1, 2]", "Exit[\"x\"]", "Quit[]", "Information[1]", "Context[1]",
    # round eleven: dates, time series, Excel, SQL, joins
    "DateObject[]", "DateObject[{}]", "DateObject[{2024, 13, 45}]", "DateObject[{10^20, 1, 1}]", "DateObject[\"\"]",
    "DateObject[\"not a date\"]", "DateObject[{2024, 2, 30, 25, 61, 61}]", "DatePlus[DateObject[{2024, 1, 31}], {10^18, \"Month\"}]",
    "DatePlus[Today, Infinity]", "DatePlus[Today, {1, \"Fortnight\"}]", "DateDifference[Today, Today, \"Month\"]",
    "DateRange[DateObject[{2024, 1, 1}], DateObject[{1990, 1, 1}]]", "DateRange[Today, DatePlus[Today, 10], 0]",
    "DateRange[DateObject[{1, 1, 1}], DateObject[{9999, 1, 1}], {-1, \"Day\"}]", "DateString[Today, {}]",
    "DateValue[Today, \"\"]", "DayName[1]", "LeapYearQ[x]", "FromAbsoluteTime[1.*^308]", "FromUnixTime[-10^30]",
    "AbsoluteTime[DateObject[{-10^9, 1, 1}]]", "MovingAverage[{}, 3]", "MovingAverage[{1, 2}, 5]", "MovingAverage[{1, 2}, 0]",
    "MovingAverage[{1, 2}, -1]", "MovingMedian[{1}, 10^10]", "ExponentialMovingAverage[{}, 1/2]", "Ratios[{0, 0}]",
    "DateListPlot[{}]", "DateListPlot[{{Today, 1}}]", "DateListPlot[{{Today, x}, {Tomorrow, Missing[]}}]",
    "Mod[1, 0, 1]", "Mod[x, 2, y]", "Import[\"nope.xlsx\"]", "Import[\"nope.xlsx\", {\"Data\", 0}]",
    "Export[\"e.xlsx\", {}]", "Export[\"e.xlsx\", {{}}]", "Export[\"e.xlsx\", {\"\" -> {{1}}}]", "Export[\"e.xlsx\", 1]",
    "Export[\"e.xlsx\", {\"a\" -> {{1}}, \"a\" -> {{2}}}]", "Export[\"e.xlsx\", {{1.*^308, -Infinity, Indeterminate}}]",
    "Export[\"e.xlsx\", {{1}}]; Import[\"e.xlsx\", {\"Data\", 5}]", "Export[\"e.xlsx\", {{1}}]; Import[\"e.xlsx\", {\"Dataset\", \"zz\"}]",
    "OpenSQLConnection[]", "OpenSQLConnection[JDBC[]]", "OpenSQLConnection[JDBC[\"SQLite\", \"/\"]]",
    "SQLExecute[1, 2]", "SQLExecute[SQLConnection[99], \"SELECT 1\"]", "SQLExecute[SQLConnection[-1], \"\"]",
    "c = OpenSQLConnection[JDBC[\"SQLite(Memory)\"]]; SQLExecute[c, \"\"]",
    "c = OpenSQLConnection[JDBC[\"SQLite(Memory)\"]]; SQLExecute[c, \"SELECT `1`, `2`\", {1}]",
    "c = OpenSQLConnection[JDBC[\"SQLite(Memory)\"]]; SQLExecute[c, \"SELECT 1; SELECT 2\"]",
    "c = OpenSQLConnection[JDBC[\"SQLite(Memory)\"]]; SQLExecute[c, \"SELECT zeroblob(10)\"]",
    "c = OpenSQLConnection[JDBC[\"SQLite(Memory)\"]]; SQLExecute[c, \"SELECT 9223372036854775807 + 1\"]",
    "c = OpenSQLConnection[JDBC[\"SQLite(Memory)\"]]; SQLInsert[c, \"t\", {\"a\"}, {{1, 2}}]",
    "c = OpenSQLConnection[JDBC[\"SQLite(Memory)\"]]; SQLExecute[c, \"CREATE TABLE t(a)\"]; SQLInsert[c, \"t\", {\"a\"}, {{10^100}, {x + y}, {{1, 2}}}]; SQLExecute[c, \"SELECT * FROM t\"]",
    "c = OpenSQLConnection[JDBC[\"SQLite(Memory)\"]]; SQLInsert[c, \"t\", Dataset[{}]]", "SQLColumnNames[SQLConnection[1], \"x\\\"y\"]",
    "CloseSQLConnection[SQLConnection[0]]", "JoinAcross[{}, {}, \"k\"]", "JoinAcross[{<||>}, {<||>}, \"k\", \"Outer\"]",
    "JoinAcross[{<|\"k\" -> 1|>}, {<|\"k\" -> 1|>}, {}]", "JoinAcross[{<|\"k\" -> 1|>}, {<|\"j\" -> 1|>}, \"k\" -> {\"j\", \"m\"}]",
    "JoinAcross[{<|\"k\" -> 1|>}, {<|\"k\" -> 1|>}, \"k\", \"Sideways\"]", "JoinAcross[1, 2, 3]",
    "<|\"a\" -> 1|>[[0]]", "<|\"a\" -> 1|>[[2 ;; 1]]", "<||>[[All]]", "{<|\"a\" -> 1|>, 5}[[All, \"a\"]]",
    # round twelve: ranking, string patterns, threading, MatrixPlot
    "TakeLargest[{}, 1]", "TakeLargest[{1}, -1]", "TakeLargest[{1}, 10^20]", "TakeLargest[<||>, 0]", "TakeLargestBy[{1}, f, 1]",
    "TakeLargestBy[{x, y}, # &, 1]", "MaximalBy[{}, f]", "MinimalBy[{Missing[], 1}, Identity]", "CountDistinct[{}]",
    "CountDistinct[1]", "Ordering[{}]", "Ordering[{1}, 0]", "Ordering[{1, 2}, -5]", "Ordering[{1}, x]", "Rescale[{}]",
    "Rescale[{1, 1}]", "Rescale[x]", "Rescale[1, {2, 2}]", "Rescale[{1, 2}, {0, 1}, {x, y}]", "AssociationMap[f, {}]",
    "AssociationMap[f, {1, 1}]", "Merge[{}, Total]", "Merge[{<||>}, f]", "Merge[{1}, f]", "Lookup[<||>, Key[{}]]",
    "StringMatchQ[\"\", \"\"]", "StringMatchQ[\"a\", \"*\"]", "StringMatchQ[\"a\", RegularExpression[\"(\"]]",
    "StringMatchQ[\"a\", RegularExpression[\"a{99999999}\"]]", "StringMatchQ[\"aa\", x_ ~~ x_]", "StringMatchQ[\"a\", _?LetterQ]",
    "StringCases[\"\", ___]", "StringCases[\"abc\", \"\"]", "StringCases[\"aaa\", x__ :> x, -1]", "StringCount[\"\", \"\"]",
    "StringReplace[\"abc\", {}]", "StringReplace[\"abc\", \"\" -> \"x\"]", "StringReplace[\"abc\", ___ -> \"x\"]",
    "StringReplace[\"abc\", x_ :> f[x]]", "StringSplit[\"\", \",\"]", "StringSplit[\"abc\", \"\"]", "StringSplit[\",,,\", \",\"]",
    "StringTrim[\"\"]", "StringTrim[\"aaa\", \"a\"..]", "StringPadLeft[\"a\", -1]", "StringPadLeft[\"a\", 10^9, \"\"]",
    "StringPadRight[{}, 3]", "StringRiffle[{}]", "StringRiffle[{1}, {\"a\"}]", "IntegerString[-5, 1]", "IntegerString[5, 10, -2]",
    "IntegerString[10^100, 36, 3]", "DigitQ[\"\"]", "DigitQ[5]", "\"a\" ~~ 1 ~~ x", "StringExpression[]",
    "StringCases[\"a1\", Repeated[DigitCharacter, {5, 2}]]", "StringCases[\"ab\", CharacterRange[\"z\", \"a\"]]",
    "MapThread[f, {}]", "MapThread[f, {{}}]", "MapThread[f, {1, 2}]", "Inner[f, {1}, {1, 2}, g]", "Split[{}]",
    "SplitBy[{1}, 1]", "Split[{1, 2}, Throw]", "Tuples[{{}, {1}}]", "Tuples[Table[{1, 2}, {30}]]",
    "MatrixPlot[{{}}]", "MatrixPlot[{{x}}]", "MatrixPlot[{1, 2}]", "MatrixPlot[{{1}}, PlotRange -> {1, 1}]",
    "MatrixPlot[{{1, 2}}, FrameTicks -> {{{{1, \"a\"}}, None}, {{{9, \"z\"}}, None}}]", "MatrixPlot[ConstantArray[1., {300, 300}]]",
    "MatrixPlot[{{1}}, ColorFunction -> (Hue[#] &)]", "MatrixPlot[{{Infinity, -Infinity, Indeterminate}}]",
    # round thirteen: modeling
    "LogitModelFit[{}, x, x]", "LogitModelFit[{{1, 0}}, x, x]", "LogitModelFit[{{1, 0}, {2, 1}}, x, x]",
    "LogitModelFit[{{1, 2}, {2, 3}}, x, x]", "LogitModelFit[{{1, 0}, {1, 1}, {1, 0}}, {x, x^2}, x]",
    "LogitModelFit[{{1, 0}, {2, 1}, {3, 0}}, x, x][\"Nope\"]", "LogitModelFit[{{1., 0}, {Infinity, 1}}, x, x]",
    "Classify[{}]", "Classify[{1 -> a}]", "Classify[{1 -> a, 1 -> b}]", "Classify[{1 -> a, 2 -> a}][3]",
    "Classify[{x -> a, y -> b}]", "Classify[{{1, 2} -> a, {1} -> b}]", "Classify[{1 -> a, 2 -> b}][{}]",
    "Classify[{1 -> a, 2 -> b}][\"Nope\"]", "Classify[{1 -> a, 2 -> b}, Method -> {\"LogisticRegression\", \"L2Regularization\" -> -1}]",
    "Classify[{1 -> a, 2 -> b, 3 -> c}][2, \"Probability\" -> z]", "Classify[{\"u\" -> a, \"v\" -> b}][\"w\"]",
    "Classify[{<|\"x\" -> 1|> -> a, <|\"x\" -> Missing[]|> -> b}][<||>]", "Classify[<|a -> {1, 2}, b -> {}|>]",
    "ClassifierMeasurements[Classify[{1 -> a, 2 -> b}], {}]", "ClassifierMeasurements[Classify[{1 -> a, 2 -> b}], {1 -> z}]",
    "ClassifierMeasurements[Classify[{1 -> a, 2 -> b}], {1 -> a}][\"AreaUnderROCCurve\"]",
    "ClassifierMeasurements[Classify[{1 -> a, 2 -> b}], {1 -> a, 1 -> a}][{\"ROCCurve\", \"ConfusionMatrixPlot\", \"F1Score\"}]",
    "ClassifierMeasurements[f, {1 -> a}]", "FindClusters[{}, 2]", "FindClusters[{1}, 2]", "FindClusters[{1, 1, 1, 1}, 3]",
    "FindClusters[{1, x}, 1]", "FindClusters[{{1}, {1, 2}}, 1]", "FindClusters[{1, 2} -> {a}, 1]", "FindClusters[{1, 2}, 0]",
    "ClusteringComponents[Range[2000], 50]", "PrincipalComponents[{}]", "PrincipalComponents[{{1}}]",
    "PrincipalComponents[{{1, 2}, {1, 2}}]", "PrincipalComponents[{{1, x}, {2, 3}}]", "PrincipalComponents[{{1, 2}, {3, 4}}, Method -> \"Correlation\"]",
    "RandomSample[{}]", "RandomSample[{1, 2}, 5]", "RandomSample[{1, 2}, -1]", "RandomSample[x]", "RandomChoice[{}]",
    "RandomChoice[{1}, 0]", "RandomChoice[{1}, 10^12]", "TakeDrop[{}, 1]", "TakeDrop[{1}, -5]", "TakeDrop[x, 1]",
    "Log10[0]", "Log2[-8]", "Log10[x]", "Boole[x]", "Boole[{}]",
    # huge sizes: every list builder must refuse past 50 million elements, not run out of memory
    "Table[1, {10^12}]", "Table[i, {i, 10^12}]", "Table[i, {i, 1, 10^12, 1}]", "Table[1, {10^6}, {10^6}]",
    "Table[x, {i, {1, 2}}, {j, 10^12}]", "Table[i, {i, 10^30}]", "Array[f, 10^12]", "Array[f, {10^6, 10^6}]",
    "RandomReal[1, 10^12]", "RandomInteger[1, 10^12]", "RandomVariate[NormalDistribution[], 10^12]",
    "RandomVariate[NormalDistribution[], {10^6, 10^6}]", "DiagonalMatrix[Range[10^6]]", "DiagonalMatrix[{1}, 10^12]",
    "UnitVector[10^12, 1]", "BinCounts[{1}, {0, 10^12, 1}]", "BinCounts[{1, 2}, 10^-12]", "StringJoin[Table[\"a\", {10^12}]]",
    "Sum[i, {i, 10^30}]", "Sum[i, {i, 1., 10^30}]", "Sum[1/i^2, {i, 10^20}] // N", "HarmonicNumber[10.^20, 2]",
    "HarmonicNumber[5, 1/2]", "HarmonicNumber[x, 2.5]", "Product[i, {i, 10^30}]",
    "Range[5][[1 ;; {}]]", "Range[5][[{} ;; 2]]", "Range[5][[1 ;; 5 ;; {}]]", "Range[5][[1 ;; 5 ;; 0]]",
    "Range[5][[;; ;; -1]]", "Range[5][[0 ;; 2]]", "Range[5][[-10 ;; 2 ;; 1]]", "Range[5][[1 ;; 5 ;; 10^20]]",
    "{}[[;; ;; 2]]", "x = {1, 2}; x[[;; ;; 2]] = {}; x", "Orthogonalize[{{1, 1, 0}, {1, , 1}, {0, 1, 1}}]",
    "Orthogonalize[{{a, b, c}, {d, e, f}, {g, h, i}}]", "Orthogonalize[{{0, 0}, {0, 0}}]",
    "BarChart[<||>]", "BoxWhiskerChart[<||>]", "Histogram[<||>]", "PieChart[<||>]", "BarChart[<|a -> {}|>]",
    # round fourteen: time series
    "TimeSeriesModelFit[{}]", "TimeSeriesModelFit[{1, 1, 1, 1, 1, 1, 1, 1}]", "TimeSeriesModelFit[ConstantArray[0, 50], {\"ARIMA\", {2, 0, 2}}]",
    "TimeSeriesModelFit[Range[60], {\"SARIMA\", {{1, 1, 1}, {1, 1, 1}, 12}}]", "TimeSeriesModelFit[Range[20], {\"SARIMA\", 400}]",
    "TimeSeriesModelFit[Range[30], {\"ARIMA\", {31, 0, 0}}]", "TimeSeriesModelFit[Range[30], {\"ARIMA\", {0, 9, 0}}]", "TimeSeriesModelFit[Range[30] + 0., {\"AR\", {-1}}]",
    "TimeSeriesModelFit[{1., 10.^300, -10.^300, 1., 2., 3., 1., 2.}]", "TimeSeriesModelFit[Range[50], {\"ARMA\", {1 ;; 0, 1}}]",
    "TimeSeriesModelFit[Range[40] + 0., Method -> {\"SelectionCriterion\" -> \"XYZ\"}]", "TimeSeriesModelFit[Range[40] + 0., ConfidenceLevel -> 2]",
    "TimeSeriesModelFit[{{DateObject[{2020, 1, 31}], 1}, {DateObject[{2020, 2, 29}], 2}, {DateObject[{2020, 3, 31}], 3}, {DateObject[{2020, 4, 30}], 1}, {DateObject[{2020, 5, 31}], 2}}]",
    "m = TimeSeriesModelFit[Sin[Range[60.]]]; {m[0], m[-5], m[10^9], m[\"Nope\"], m[{1, 2}], m[\"PredictionLimits\"][x], m[\"PredictionLimits\"][{61, 62}]}",
    "TimeSeriesForecast[ARProcess[{2}, 1], {1, 2, 3}, {5}]", "TimeSeriesForecast[MAProcess[{5}, 1], {1, 2, 3}, {5}]", "TimeSeriesForecast[ARProcess[{0.5}, 1], {}, {3}]",
    "TimeSeriesForecast[ARProcess[{0.5}, 1], {1, 2}, {10^9}]", "TimeSeriesForecast[ARProcess[{0.5}, 1], {1, 2}, {3, 1}]", "TimeSeriesForecast[x, {1}, {1}]",
    "RandomFunction[ARProcess[{1.5}, 1], {1000}]", "RandomFunction[ARProcess[{0.5}, 1], {10^12}]", "RandomFunction[ARProcess[{0.5}, -1], {5}]", "RandomFunction[ARProcess[{a}, 1], {5}]",
    "RandomFunction[SARIMAProcess[{}, 0, {}, {10^6, {0.5}, 0, {}}, 1], {5}]", "RandomFunction[ARIMAProcess[{}, 20, {}, 1], {5}]",
    "CorrelationFunction[{1}, {3}]", "CorrelationFunction[{1, 1, 1}, {1}]", "CorrelationFunction[ARProcess[{1}, 1], {3}]", "CorrelationFunction[ARProcess[{0.5}, 1], {10^9}]",
    "PartialCorrelationFunction[{1, 2, 3}, {0}]", "PartialCorrelationFunction[MAProcess[{1}, 1], {5}]", "AutocorrelationTest[{1, 1, 1, 1}]", "AutocorrelationTest[{}]",
    "AutocorrelationTest[{1, 2, 3, 4, 5}, 2, \"Nope\"]", "AutocorrelationTest[Range[10], Automatic, All]",
]

TOKENS = list("[]{}(),;#&@'\"_.+-*/^=<>|!?~:") + [
    "->", ":>", "/.", "//.", "/@", "@@", "//", "&&", "||", "==", "===", ":=", "<|", "|>", "[[", "]]",
    "__", "___", "x_", "#1", "##", "0", "-1", "1/0", "10^100", "1.", "1.*^308", "I", "x", "{}", "\"\"",
    "Infinity", "ComplexInfinity", "Indeterminate", "Null", "All", "None", "True", "Missing[]",
]


# The retail notebook reads a million-row workbook; replayed thousands of
# times that would take days, so it is fuzzed on the first rows of each sheet.
BIG = "online_retail_II.xlsx"


def retail_sample(rows=1000):
    import openpyxl
    path = os.path.join(WORK, "retail-sample.xlsx")
    if not os.path.exists(path):
        src = openpyxl.load_workbook(DATA + BIG, read_only=True)
        out = openpyxl.Workbook()
        out.remove(out.active)
        for ws in src.worksheets:
            dst = out.create_sheet(ws.title)
            for i, r in enumerate(ws.iter_rows(values_only=True)):
                if i > rows:
                    break
                dst.append(r)
        out.save(path)
    return path.replace("\\", "/")


def notebooks():
    """Every example notebook as (name, list of input lines)."""
    out = []
    for f in sorted(glob.glob(os.path.join(ROOT, "examples", "*.lnb"))):
        lines = []
        for c in json.load(open(f, encoding="utf-8"))["cells"]:
            for line in c["input"].splitlines():
                if "data/" + BIG in line:
                    line = line.replace("data/" + BIG, retail_sample())
                lines.append(line.replace("\"data/", "\"" + DATA))
        out.append((os.path.basename(f), lines))
    return out


def mutate(rng, s):
    s = list(s)
    for _ in range(rng.randint(1, 3)):
        op = rng.random()
        i = rng.randrange(len(s) + 1)
        if op < 0.35 and s:
            del s[min(i, len(s) - 1)]
        elif op < 0.75:
            s[i:i] = list(rng.choice(TOKENS))
        elif op < 0.9 and len(s) > 1:
            j = rng.randrange(len(s))
            i = min(i, len(s) - 1)
            s[i], s[j] = s[j], s[i]
        else:
            s = s[:i]
    return "".join(s)


def run(src, timeout):
    """Return None if fine, else a short description of the failure."""
    try:
        r = subprocess.run([CONSOLE], input=src + "\n", capture_output=True, text=True,
                           timeout=timeout, cwd=WORK, encoding="utf-8", errors="replace",
                           preexec_fn=_limit)
    except subprocess.TimeoutExpired:
        return f"hang (> {timeout:g}s)"
    err = r.stderr.strip()
    if "panicked" in err or "Kernel::panic" in r.stdout:
        line = next((l for l in err.splitlines() if "panicked" in l), err[:200])
        return "panic: " + line.strip()
    if r.returncode != 0:
        return f"exit code {r.returncode}: {err[-200:]}"
    return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cases", type=int, default=1500, help="random mutations to try")
    ap.add_argument("--seed", type=int, default=2026)
    ap.add_argument("--timeout", type=float, default=20.0)
    ap.add_argument("--strict", action="store_true", help="fail on slow cases too, not just crashes")
    a = ap.parse_args()
    rng = random.Random(a.seed)
    nbs = notebooks()
    # each notebook runs whole first; then each mutation replays a notebook up to
    # one line and garbles that line, so the mutant meets real variables and data
    cases = [("edge", s, s) for s in EDGE]
    cases += [("notebook", name, "\n".join(lines)) for name, lines in nbs]
    for _ in range(a.cases):
        name, lines = rng.choice(nbs)
        i = rng.randrange(len(lines))
        while not lines[i].strip() and i:
            i -= 1
        bad = mutate(rng, lines[i])
        cases.append(("mutation", f"{name} line {i + 1}: {bad}", "\n".join(lines[:i] + [bad])))
    failures, hangs = [], []
    gha = os.environ.get("GITHUB_ACTIONS") == "true"
    for n, (kind, label, src) in enumerate(cases, 1):
        bad = run(src, a.timeout)
        if bad:
            (hangs if bad.startswith("hang") else failures).append((kind, label, bad))
            print(f"[{kind}] {label!r}\n    -> {bad}", flush=True)
            if gha:
                level = "warning" if bad.startswith("hang") else "error"
                print(f"::{level} title=fuzz {bad.split(':')[0]}::{label[:300]}", flush=True)
        if n % 250 == 0:
            print(f"... {n}/{len(cases)} cases, {len(failures)} crashes, {len(hangs)} slow", flush=True)
    print(f"\n{len(cases)} cases ({len(EDGE)} edge cases, {len(nbs)} notebooks, {a.cases} mutations): "
          f"{len(failures)} crashes, {len(hangs)} slower than {a.timeout:g}s")
    # a crash is always a bug; a slow case may just be a big symbolic computation
    # (the notebook can abort it), so it is reported but fails only with --strict
    sys.exit(1 if failures or (a.strict and hangs) else 0)


if __name__ == "__main__":
    main()
