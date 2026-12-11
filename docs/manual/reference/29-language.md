# The language

Everything in Lemma is an expression: a number, a string, a symbol, or a
head applied to arguments, `h[a1, a2, ...]`. `x + y` is `Plus[x, y]`, `{1, 2}`
is `List[1, 2]`, and `f[x_] := x^2` is `SetDelayed[f[x_], x^2]`. Evaluation
applies built-in rules and your own definitions until nothing changes.

## Expressions

### Head
The head of an expression: the function name for `f[x]`, and `Integer`,
`Real`, `String` or `Symbol` for atoms.

```lemma
Head[f[x]]
Head[{1}]
Head[a + b]
Head[x]
```

### FullForm
Shows the internal form of an expression, with every head written out.

```lemma
FullForm[a + b^2 - c/d]
FullForm[{x -> 1, f'[x]}]
```

### AtomQ
`True` for an expression with no parts: a number, string or symbol.

```lemma
{AtomQ[x], AtomQ[2/3], AtomQ[f[x]]}
```

### ListQ
`True` for a list.

```lemma
{ListQ[{1}], ListQ[f[1]]}
```

### Symbol
`Symbol["name"]` is the symbol with that name.

```lemma
Symbol["abc"]
Head[Symbol["abc"]]
```

### LeafCount
The number of atoms in an expression, heads included: a measure of its size,
used by `Simplify`.

```lemma
LeafCount[1 + a + b^2]
```

### Depth of an expression
See [Depth](26-lists.html#ref-Depth).

## Assignments

### Set
`x = value` evaluates the value now and stores it; `f[args] = value` stores a
value for those particular arguments. `{a, b} = {1, 2}` assigns both.

```lemma
x = 2 + 3
x^2
{a, b} = {1, 2}; a + b
```

### SetDelayed
`f[x_] := body` defines a function: the body is evaluated each time it is
used, with the pattern variables replaced by the arguments. More specific
definitions are tried before more general ones.

```lemma
f[x_] := x^2 + 1
f[3]
f[0] := "zero"
{f[0], f[2]}
fib[n_] := fib[n] = fib[n - 1] + fib[n - 2]; fib[0] = 0; fib[1] = 1;
fib[80]
```

The last definition remembers each value it computes (memoization), so
`fib[80]` takes 80 steps, not 10^16.

### Unset
`x =.` removes a value.

```lemma
y = 5; y =.; y
```

### Clear, ClearAll
`Clear[f, g, ...]` removes the values and definitions of symbols;
`ClearAll` also removes their attributes, options and messages.

```lemma
g[x_] := x^3; Clear[g]; g[2]
```

## Rules and replacement

### Rule, RuleDelayed
`lhs -> rhs` is a rule whose right side is evaluated when the rule is made;
`lhs :> rhs` is evaluated each time the rule is used. `Solve` returns rules,
options are rules, and associations are made of them.

```lemma
x -> 1 + 1
x :> 1 + 1
{x -> RandomReal[], x :> RandomReal[]} // Length
```

### ReplaceAll
`expr /. rules` applies rules to every part of expr, trying each part once
(the first rule that matches wins, and replaced parts are not searched
again). A list of rule lists gives a list of results.

```lemma
x^2 + 2 x /. x -> 3
{1, 2, 3} /. 2 -> b
f[a] + f[b] /. f[t_] :> t^2
x + y /. {{x -> 1, y -> 2}, {x -> 3, y -> 4}}
```

### ReplaceRepeated
`expr //. rules` applies the rules over and over until the result stops
changing.

```lemma
log[a b c] //. log[x_ y_] :> log[x] + log[y]
```

### Replace
`Replace[expr, rules]` applies the rules to the whole expression only;
`Replace[expr, rules, levelspec]` to the parts at the given levels (a number
n for levels 1 to n, `{n}` for level n alone, `All` for every level including
the whole expression), from the innermost out.

```lemma
Replace[x^2, x^2 -> y]
Replace[{x^2}, x^2 -> y]
Replace[{x^2}, x^2 -> y, {1}]
Replace[{1, {2, 3}}, n_Integer :> n + 10, {2}]
```

## Patterns

A pattern stands for a class of expressions. Patterns are used in
definitions, in rules, and in `Cases`, `Count`, `MatchQ` and the like.

### Blank, BlankSequence, BlankNullSequence
`_` matches any one expression, and `_h` any expression with head h. `__`
matches a sequence of one or more expressions, and `___` of zero or more.

```lemma
MatchQ[f[1, 2], f[__]]
MatchQ[f[], f[___]]
MatchQ[{1, 2.5}, {_Integer, _Real}]
Cases[{1, "a", 2.5, x}, _Real | _String]
```

### Pattern
`x_` names what `_` matched, so the right side can use it; `x : p` names a
more complicated pattern p. A name used twice must match the same thing both
times.

```lemma
Cases[{f[1, 1], f[1, 2], f[3, 3]}, f[x_, x_]]
Cases[{{1, 2}, 3, {4}}, l : {__} :> Length[l]]
```

### Condition
`p /; test` matches only if the test is `True`; in a definition the
condition can also go at the end, `f[x_] := body /; test`.

```lemma
Cases[{1, -2, 3, -4}, x_ /; x > 0]
abs2[x_] := x /; x >= 0; abs2[x_] := -x /; x < 0;
{abs2[3], abs2[-3]}
```

### PatternTest
`p ? test` matches if `test[expr]` is `True`.

```lemma
Cases[{1, a, 2, 2.5}, _?IntegerQ]
sq[n_?Positive] := Sqrt[n]; {sq[16], sq[-16]}
```

### Alternatives
`p1 | p2 | ...` matches any of the patterns.

```lemma
MatchQ[b, a | b]
Cases[{1, x, "s", 2.5}, _Integer | _String]
```

### Optional
`x_ : default` (or `Optional[x_, default]`) matches an argument that may be
left out, using the default when it is.

```lemma
inc[x_, by_ : 1] := x + by
{inc[5], inc[5, 10]}
```

### Repeated, RepeatedNull
`p..` matches one or more expressions each matching p, and `p...` zero or
more. `Repeated[p, n]` allows at most n, and `Repeated[p, {min, max}]`
between min and max.

```lemma
MatchQ[{1, 1, 1}, {1 ..}]
MatchQ[{}, {1 ...}]
MatchQ[{a, a, a}, {Repeated[a, {2, 3}]}]
```

### Verbatim
`Verbatim[p]` matches p itself, literally, rather than as a pattern.

```lemma
MatchQ[x_, Verbatim[x_]]
MatchQ[y, Verbatim[x_]]
```

### HoldPattern
`HoldPattern[p]` keeps p from being evaluated before it is used as a
pattern, so a pattern like `a + b` is not rearranged first.

```lemma
Cases[{Hold[1 + 1], Hold[2]}, Hold[HoldPattern[1 + 1]]]
```

### MatchQ
`MatchQ[expr, pattern]` is `True` if the expression matches. `MatchQ[p]` is
an operator form.

```lemma
MatchQ[{1, 2}, {_Integer, _}]
Select[{1, x, 2.0}, MatchQ[_Integer]]
```

## Functions

### Function
`Function[x, body]` is a function of x without a name; `Function[{x, y},
body]` of several. The short form is `body &`, with `#` (or `#1`) for the
first argument, `#2` the second, and so on.

```lemma
Function[x, x^2][3]
Function[{x, y}, x + y][1, 2]
(#^2 &)[4]
(#1 + #2 &)[1, 2]
```

### Slot, SlotSequence
`#n` is `Slot[n]`, the n-th argument of a pure function; `#name` is the
value of key "name" in an association argument. `##` is `SlotSequence[1]`,
all the arguments in sequence.

```lemma
#name <> "!" &[<|"name" -> "Ann"|>]
f[##] &[1, 2, 3]
```

### Identity
`Identity[x]` is x.

```lemma
Identity[x]
Select[{True, False, True}, Identity]
```

## Applying functions

### Map
`Map[f, list]` or `f /@ list` applies f to each element. `Map[f, expr,
{n}]` maps at level n. On an association it maps over the values.

```lemma
f /@ {a, b, c}
Map[#^2 &, {1, 2, 3}]
Map[f, {{a, b}, {c}}, {2}]
```

### Apply
`Apply[f, expr]` or `f @@ expr` replaces the head of expr with f, so
`f @@ {a, b}` is `f[a, b]`. `f @@@ list` applies f to each element of list.

```lemma
Apply[Plus, {1, 2, 3}]
f @@ {a, b}
f @@@ {{a, b}, {c, d}}
```

### MapIndexed
`MapIndexed[f, list]` applies f to each element and its position.

```lemma
MapIndexed[f, {a, b}]
MapIndexed[#1^First[#2] &, {x, y, z}]
```

### Fold, FoldList
`Fold[f, x, {a, b, c}]` is `f[f[f[x, a], b], c]`; `FoldList` gives every
step. Without x, the first element starts.

```lemma
Fold[f, x, {a, b}]
FoldList[Plus, 0, {1, 2, 3}]
Fold[10 #1 + #2 &, {1, 2, 3}]
```

### Nest, NestList
`Nest[f, x, n]` applies f to x n times; `NestList` gives every step.

```lemma
Nest[f, x, 3]
NestList[#^2 &, 2, 3]
```

### NestWhile, NestWhileList
`NestWhile[f, x, test]` applies f as long as test is `True` of the latest
value; `NestWhileList` gives every value along the way. A fourth argument
limits the number of steps.

```lemma
NestWhile[#/2 &, 96, EvenQ]
NestWhileList[#/2 &, 96, EvenQ]
```

### FixedPoint, FixedPointList
Apply f until the result stops changing.

```lemma
FixedPoint[Cos, 1.]
FixedPointList[Floor[#/2] &, 20]
```

## Holding evaluation

### Hold, HoldForm, HoldComplete
`Hold[expr]` keeps expr unevaluated; `HoldForm[expr]` does too but prints
without the wrapper. `HoldComplete` also stops `Evaluate` and the splicing of
`Sequence` inside it.

```{.lemma .unevaluated}
Hold[1 + 2]
HoldForm[1 + 2]
HoldComplete[Evaluate[1 + 2]]
```

### ReleaseHold
Removes `Hold`, `HoldForm` and `HoldComplete`, letting the expression
evaluate.

```lemma
ReleaseHold[Hold[1 + 2]]
```

### Evaluate
`Evaluate[expr]` evaluates an argument that would otherwise be held.

```lemma
Hold[Evaluate[1 + 2], 1 + 2]
```

### Unevaluated
`Unevaluated[expr]` passes expr to a function without evaluating it first.

```lemma
Length[Unevaluated[1 + 2]]
Length[1 + 2]
```

### Sequence
`Sequence[a, b]` splices its elements into whatever contains it.

```lemma
f[Sequence[a, b], c]
{1, Sequence[], 2}
```

## Attributes

### Attributes, SetAttributes, ClearAttributes
Attributes change how a function evaluates: `Listable` (threads over
lists), `Orderless` (arguments sorted), `Flat` (nested calls flattened),
`OneIdentity`, `HoldFirst`, `HoldRest`, `HoldAll`, `HoldAllComplete`,
`SequenceHold`, `NumericFunction` and `Protected`.

```lemma
Attributes[Plus]
SetAttributes[sq, Listable]; sq[x_] := x^2;
sq[{1, 2, 3}]
ClearAttributes[sq, Listable]; Attributes[sq]
```

### Protect, Unprotect
`Protect[s]` stops assignments to s; `Unprotect` allows them again.
Built-in functions are protected.

```{.lemma .messages}
Protect[k1]; k1 = 3
Unprotect[k1]; k1 = 3
```

## Comparison and logic

### Equal, Unequal
`a == b` is `True` if a and b are equal numbers or identical expressions,
`False` if they are clearly different numbers, and otherwise stays as an
equation (which is how `Solve` receives one). `a != b` is the opposite.
Exact and machine numbers compare by value.

```lemma
1 == 1.0
x == y
2 != 3
```

### Less, Greater, LessEqual, GreaterEqual
`<`, `>`, `<=` and `>=`, for real numbers and numeric expressions; they can
be chained, `1 < x < 3`.

```lemma
Pi > 3
1 < 2 <= 2
Sqrt[2] < 1.4
```

### SameQ, UnsameQ
`a === b` is `True` if a and b are identical expressions, and never stays
unevaluated; `=!=` is the opposite.

```lemma
1 === 1.0
x === x
x =!= y
```

### And, Or, Not, Xor
`&&`, `||` and `!` evaluate their arguments in order and stop as soon as the
result is known. `Xor` is `True` if an odd number of its arguments are.

```lemma
True && False
False || 1 < 2
!True
Xor[True, False]
And[x > 0, True]
```

### True, False, TrueQ
The two truth values. `TrueQ[x]` is `True` only if x is `True`, and `False`
for anything else, which is what a test that must give an answer needs.

```lemma
{TrueQ[x], TrueQ[1 < 2]}
```

## Other symbols

### Null
The value of nothing: a statement ending in `;`, or a function that returns no
result. It is not printed.

```lemma
Head[Print["printed"]]
```

### CompoundExpression
`a; b; c` evaluates in turn and gives the last; with a final `;` the result
is `Null` and not shown.

```lemma
CompoundExpression[x = 1, x + 1]
```

### Out
`%` is the last result, `%%` the one before, `%n` or `Out[n]` result n, and
`Out[-k]` the k-th from the end.

```lemma
2 + 2
% + 1
Out[-2]
```

### All, None, Automatic, Full
Symbols used as values of options and arguments: `All` (every part,
`PlotRange -> All`), `None`, `Automatic` (let Lemma choose) and `Full` (the
full range).

```lemma
{{1, 2}, {3, 4}}[[All, 1]]
Plot[Tan[x], {x, -3, 3}, PlotRange -> All] // Head
```
