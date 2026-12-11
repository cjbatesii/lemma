# Programming

The mathematics in Lemma is a set of functions in one language, and your own
functions sit beside them on equal terms. This chapter covers writing
programs in that language: functions, control flow, local variables,
functional and rule-based styles, packages, scripts, and finding mistakes.

## Functions

A function is a definition with patterns on the left:

```lemma
hypot[a_, b_] := Sqrt[a^2 + b^2]
hypot[3, 4]
hypot[1, x]
```

Arguments can have defaults and types, and a function can have several
definitions for different cases. Lemma tries the more specific ones first:

```lemma
clamp[x_, lo_ : 0, hi_ : 1] := Min[Max[x, lo], hi]
{clamp[1.7], clamp[-3], clamp[5, 0, 10]}
describe[n_Integer] := "an integer"
describe[x_Real] := "a real number"
describe[s_String] := "text of length " <> ToString[StringLength[s]]
describe[_] := "something else"
describe /@ {3, 2.5, "hello", x + 1}
```

Conditions with `/;` restrict a definition further:

```lemma
grade[s_] := "A" /; s >= 90
grade[s_] := "B" /; 80 <= s < 90
grade[s_] := "C or below" /; s < 80
grade /@ {95, 85, 60}
```

## Control flow

`If`, `Which` and `Switch` choose; `Do`, `While` and `For` repeat; `Table`
repeats and collects:

```lemma
Do[If[Mod[n, 15] == 0, Print[n, " fizzbuzz"]], {n, 1, 50}]
k = 0; While[2^k < 10^6, k++]; k
Table[Which[Mod[n, 15] == 0, "FizzBuzz", Mod[n, 3] == 0, "Fizz", Mod[n, 5] == 0, "Buzz", True, n], {n, 1, 15}]
```

`Return` leaves a function early; `Break` and `Continue` control loops;
`Catch` and `Throw` jump out of any depth:

```lemma
firstSquare[l_] := Catch[Do[If[IntegerQ[Sqrt[x]], Throw[x]], {x, l}]; None]
firstSquare[{7, 12, 16, 20, 25}]
firstSquare[{2, 3}]
```

## Local variables

`Module` makes variables that belong to one evaluation, so a function's
working variables cannot collide with anything outside:

```lemma
mean[l_] := Module[{total = 0}, Do[total += x, {x, l}]; total/Length[l]]
total = "unchanged";
mean[{1, 2, 3, 4}]
total
```

`Block` instead gives an existing variable a temporary value, which functions
called inside see; `With` substitutes constants before evaluating.

## Functional style

Most programs are shorter without explicit loops. `Map`, `Select`, `Fold`,
`Nest` and their relatives apply functions to whole lists:

```lemma
words = StringSplit["the quick brown fox jumps over the lazy dog"];
Map[StringLength, words]
Select[words, StringLength[#] > 4 &]
SortBy[DeleteDuplicates[words], {-StringLength[#], #} &] // Take[#, 3] &
Fold[#1 <> "-" <> #2 &, words]
NestList[2 # &, 1, 10]
```

The two styles give the same result. A loop that sums the squares of the odd
numbers below 100:

```lemma
s = 0; Do[If[OddQ[n], s += n^2], {n, 1, 99}]; s
Total[Select[Range[99], OddQ]^2]
```

## Rules as programs

A set of rewriting rules applied until nothing changes is a program, and
often the clearest one for symbolic work. Differentiation of polynomials, in
three rules:

```lemma
deriv[c_?NumericQ, x_] := 0
deriv[x_^n_., x_] := n x^(n - 1)
deriv[a_ + b_, x_] := deriv[a, x] + deriv[b, x]
deriv[c_?NumericQ f_, x_] := c deriv[f, x]
deriv[3 x^4 + 2 x + 7, x]
```

## Collecting results

`Sow` and `Reap` collect values from deep inside a computation without
threading a list through it:

```lemma
Reap[Do[If[PrimeQ[2^n - 1], Sow[n]], {n, 1, 100}]][[2, 1]]
```

These are the exponents of the Mersenne primes below 2^100.

## Options for your own functions

Give a function options with `Options` and read them with `OptionValue`:

```lemma
Options[report] = {Digits -> 2, Label -> "value"};
report[x_, OptionsPattern[]] := OptionValue[Label] <> ": " <> ToString[Round[x, 10.^-OptionValue[Digits]]]
report[Pi]
report[Pi, Digits -> 4, Label -> "pi"]
```

## Messages and usage

Usage messages document a function, and your own messages report problems
the way built-in functions do:

```{.lemma .messages}
safeDivide::usage = "safeDivide[a, b] divides a by b, or gives Missing[] when b is 0.";
safeDivide::zero = "Division of `1` by zero; Missing[] returned.";
safeDivide[a_, 0] := (Message[safeDivide::zero, a]; Missing[])
safeDivide[a_, b_] := a/b
?safeDivide
safeDivide[3, 0]
```

## Packages

Code meant to be reused goes in a package file, `Name.wl`, written as in
Mathematica:

```{.lemma .noeval}
BeginPackage["Stats`Tools`"]

zscores::usage = "zscores[list] standardizes a list."
summary::usage = "summary[list] gives the count, mean, standard deviation, minimum and maximum."
Options[summary] = {Digits -> 2};

Begin["`Private`"]
zscores[x_List] := (x - Mean[x])/StandardDeviation[x]
summary[x_List, OptionsPattern[]] := Module[{r = 10.^-OptionValue[Digits]},
  <|"n" -> Length[x], "mean" -> Round[Mean[x], r], "sd" -> Round[StandardDeviation[x], r],
    "min" -> Min[x], "max" -> Max[x]|>]
End[]

EndPackage[]
```

`Needs["Stats`Tools`"]` loads `Stats/Tools.wl` from the current directory,
once; `Get["file.wl"]` (or `<< file.wl`) runs any file of code. The examples
folder has this package:

```{.lemma .noweb}
SetDirectory["scripts"];
Needs["Stats`Tools`"]
summary[{3.1, 4.7, 5.0, 2.2, 9.8}]
zscores[{1, 2, 3}]
SetDirectory[".."];
```

Lemma has a single global context. `BeginPackage`, `Begin` and the rest are
accepted and recorded, but a package's private helpers are visible
everywhere, so give them distinct names.

## Scripts

`lemma-console file.wl arguments...` runs a file as a script: there are no
`In`/`Out` lines, only what the script prints; messages go to standard error
with the file and line; `$ScriptCommandLine` holds the file name and
arguments; and `Exit[n]` ends the program with exit code n. A script can be
part of a scheduled job or a build. `examples/scripts/analyze.wl`
summarizes a column of a CSV file and writes out its outliers:

```{.lemma .noeval}
Needs["Stats`Tools`"]
{file, col} = Rest[$ScriptCommandLine];
ds = Import[file, "Dataset"];
If[!MemberQ[Keys[First[Normal[ds]]], col], Print["No column ", col, " in ", file]; Exit[2]]
x = N[Normal[ds[All, col]]];
Print[summary[x]]
Export["outliers.csv", Transpose[{Sort[outliers[x]]}]];
```

Run it with:

```
cd examples/scripts
lemma-console analyze.wl ../data/diabetes.csv bmi
```

`lemma-console -code "expr"` evaluates a single expression and prints the
result, for use in a shell pipeline.

## Finding mistakes

`Echo` shows a value as it passes through, without changing the result:

```lemma
Total[Echo[Select[Range[20], PrimeQ]]]
```

`Trace` lists the steps of an evaluation, and `Trace[expr, pattern]` only
those that match:

```lemma
fact[0] = 1; fact[n_] := n fact[n - 1];
Trace[fact[3], fact[_]]
```

`Timing` measures how long something takes:

```{.lemma .nocheck}
Timing[Length[Select[Range[10^5], PrimeQ]]]
```

Long or runaway computations stop at limits: `$RecursionLimit` (1024 nested
calls) and `$IterationLimit` (4096 rewrites of one expression), and functions
that build lists refuse more than 50 million elements:

```{.lemma .messages}
inf[n_] := inf[n + 1];
inf[0]
```
