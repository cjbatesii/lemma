# Programming

## Conditionals

### If
`If[test, then, else]` evaluates `then` if the test is `True` and `else` if
it is `False`; `If[test, then, else, other]` evaluates `other` if the test is
neither. With only `then`, a false test gives `Null`.

```{.lemma .unevaluated}
If[1 < 2, "yes", "no"]
If[x > 0, 1, -1]
If[x > 0, 1, -1, 0]
```

### Which
`Which[test1, value1, test2, value2, ...]` gives the value for the first test
that is `True`.

```lemma
sign[x_] := Which[x < 0, -1, x == 0, 0, True, 1]
sign /@ {-5, 0, 2}
```

### Switch
`Switch[expr, form1, value1, form2, value2, ...]` gives the value for the
first pattern that expr matches.

```lemma
kind[x_] := Switch[x, _Integer, "integer", _String, "text", _, "other"]
kind /@ {3, "a", 2.5}
```

## Loops

### Do
`Do[body, {i, ...}]` evaluates the body for each value of the iterator (the
same iterators as `Table`), and gives `Null`.

```lemma
Do[Print[i^2], {i, 3}]
```

### While
`While[test, body]` evaluates the body as long as the test is `True`.

```lemma
n = 1; While[n < 100, n = 2 n]; n
```

### For
`For[start, test, incr, body]`, as in C.

```lemma
For[i = 0, i < 3, i++, Print[i]]
```

### Break, Continue
`Break[]` leaves the innermost loop; `Continue[]` goes on to its next step.

```lemma
Do[If[i == 3, Break[]]; Print[i], {i, 5}]
Do[If[OddQ[i], Continue[]]; Print[i], {i, 4}]
```

### Return
`Return[x]` leaves the function being evaluated, with value x.

```lemma
firstNeg[l_] := (Do[If[x < 0, Return[x]], {x, l}]; None)
{firstNeg[{3, -2, -5}], firstNeg[{1, 2}]}
```

### Catch, Throw
`Throw[x]` jumps out to the nearest enclosing `Catch`, which gives x.

```lemma
Catch[Do[If[i^2 > 50, Throw[i]], {i, 100}]]
```

## Variables

### Module
`Module[{x, y = 1, ...}, body]` gives the body its own local variables, which
nothing outside can see or change.

```lemma
x = "global";
Module[{x = 2}, x^2]
x
```

### Block
`Block[{x = value}, body]` gives a global variable a temporary value while
the body runs; functions called from the body see it.

```lemma
area := r^2 Pi
Block[{r = 2}, area]
area
```

### With
`With[{c = value}, body]` puts the value into the body in place of c before
it is evaluated; c is a constant, not a variable.

```lemma
With[{c = 5}, Hold[c + 1]]
```

### Increment, Decrement, PreIncrement, PreDecrement
`n++` adds 1 to n and gives the old value; `++n` adds 1 and gives the new
value. `n--` and `--n` subtract.

```lemma
n = 5;
{n++, n, ++n, n--, --n}
```

### AddTo, SubtractFrom, TimesBy, DivideBy
`n += d`, `n -= d`, `n *= d` and `n /= d` change n and give its new value.

```lemma
n = 10;
{n += 5, n -= 3, n *= 2, n /= 8}
```

## Collecting results

### Reap, Sow
`Sow[x]` sends x to the nearest enclosing `Reap`, which gives the body's value
and a list of what was sown. `Sow[x, tag]` files it under a tag, and
`Reap[body, patt, f]` applies f to each tag and its values.

```lemma
Reap[Do[If[PrimeQ[i], Sow[i]], {i, 20}]]
Reap[Do[Sow[n, If[PrimeQ[n], "prime", "other"]], {n, 10}], _, Rule][[2]]
```

## Output and messages

### Print
Prints its arguments, joined, as a line of output. In the notebook it appears
at once, even while a long loop is still running.

```lemma
Print["x = ", 3, ", y = ", 1/2]
```

### Echo
`Echo[x]` prints x (with `>>` in front) and gives x, so it can be put inside
an expression to see an intermediate value.

```lemma
1 + Echo[2 + 3]
```

### Message, MessageName
`f::tag = "text"` defines a message, and `Message[f::tag, x, ...]` shows it,
with `` `1` `` in the text replaced by the first argument, `` `2` `` by the
second, and so on. `f::usage` is the message
shown by `?f`. `f::tag` is `MessageName[f, "tag"]`.

```{.lemma .messages}
check::neg = "The value `1` is negative.";
safeSqrt[x_] := If[x < 0, Message[check::neg, x]; Null, Sqrt[x]]
safeSqrt[-4]
check::neg
```

### Quiet
`Quiet[expr]` evaluates expr without showing its messages.

```lemma
Quiet[1/0]
```

## Options for your own functions

### Options, OptionsPattern, OptionValue
`Options[f] = {name -> default, ...}` gives f options. A definition with
`OptionsPattern[]` among its arguments accepts them, and `OptionValue[name]`
in its body is the value given in the call, or the default.

```lemma
Options[greet] = {Punctuation -> "!"};
greet[who_, OptionsPattern[]] := "Hello, " <> who <> OptionValue[Punctuation]
greet["Ann"]
greet["Bo", Punctuation -> "?"]
```

### SetOptions
Changes the defaults stored in `Options[f]`.

```lemma
Options[greet] = {Punctuation -> "!"};
SetOptions[greet, Punctuation -> "."];
Options[greet]
```

## Information about symbols

### Information, Definition
`?f` or `Information[f]` shows f's usage message, then its definitions,
options and attributes; `Definition[f]` shows the definitions.

```lemma
sq::usage = "sq[x] gives the square of x.";
sq[x_] := x^2
?sq
Definition[sq]
```

### Names
`Names[]` lists every built-in and defined symbol; `Names["patt"]` those
whose names match a string pattern, where `*` stands for any characters.

```lemma
Names["Plot*"]
Length[Names[]] > 600
```

## Debugging and timing

### Trace
`Trace[expr]` lists every step of an evaluation, with the steps of argument
evaluations nested inside; `Trace[expr, form]` keeps only the steps that match
form.

```lemma
Trace[1 + 2 x /. x -> 3]
fact[0] = 1; fact[n_] := n fact[n - 1];
Trace[fact[3], fact[_]]
```

### Timing, AbsoluteTiming
`Timing[expr]` gives `{seconds of CPU time, result}`; `AbsoluteTiming` the
time on the clock.

```{.lemma .nocheck}
Timing[Total[Range[10^6]]]
AbsoluteTiming[Length[Select[Range[10^5], PrimeQ]]]
```

## Files and packages

### Get
`Get["file.wl"]`, or `<< file.wl`, reads a file of Lemma code and evaluates
it, giving the last result. A relative name is looked for in the current
directory.

### Needs
`Needs["Pkg`Sub`"]` loads the package file `Pkg/Sub.wl` if it has not been
loaded already; `Needs["Pkg`Sub`", "path/to/file.wl"]` names the file.

```{.lemma .noweb}
SetDirectory["scripts"];
Needs["Stats`Tools`"]
summary[{2, 4, 4, 4, 5, 5, 7, 9}]
SetDirectory[".."];
```

### BeginPackage, Begin, End, EndPackage
A package file starts with `BeginPackage["Name`"]`, declares its public
functions (with usage messages), puts its private helpers between
`Begin["`Private`"]` and `End[]`, and finishes with `EndPackage[]`, as in
Mathematica. Lemma has one global context: the package is recorded in
`$Packages`, but private helpers are visible everywhere, so give them
distinct names.

```{.lemma .noeval}
BeginPackage["Stats`Tools`"]
zscores::usage = "zscores[list] standardizes a list."
Begin["`Private`"]
zscores[x_List] := (x - Mean[x])/StandardDeviation[x]
End[]
EndPackage[]
```

### Context, $Context, $Packages
`Context[]` and `$Context` give the current context (always ``Global` ``
outside a package); `$Packages` lists the packages loaded.

```lemma
$Context
$Packages
```

### Directory, SetDirectory, FileNames
`Directory[]` is the folder that relative file names are read from and
written to; `SetDirectory[dir]` changes it. `FileNames["*.csv"]` lists the
files there that match, and `FileNames["*.csv", "data"]` those in the folder
`data`.

```{.lemma .noweb}
FileNames["*.lnb"] // Length
FileNames["*.csv", "data"]
```

### $ScriptCommandLine, Exit, Quit
When a file is run as a script, `lemma-console script.wl a b`,
`$ScriptCommandLine` is `{"script.wl", "a", "b"}`. `Exit[n]` (or `Quit[n]`)
ends the program with exit code n.

```{.lemma .noeval}
If[Length[$ScriptCommandLine] < 2, Print["usage: analyze.wl file.csv"]; Exit[1]]
```

## Interactive results

### Manipulate
`Manipulate[expr, {u, min, max}]` shows expr with a slider for u; moving the
slider evaluates expr again with the new value. `{{u, init, "label"}, min,
max, step}` sets the starting value, a label and a step, and `{u, {a, b,
c}}` gives buttons for a choice of values. It works in the notebook (desktop
and web); the console shows the expression for the starting values.

```{.lemma .noeval}
Manipulate[Plot[Sin[a x + b], {x, 0, 6}], {a, 1, 4}, {{b, 0, "phase"}, 0, 2 Pi}]
Manipulate[Expand[(x + 1)^n], {n, {2, 3, 5}}]
```
