# The language

Lemma's language is the Wolfram Language. It has very little syntax: almost
everything is a function applied to arguments in square brackets, and a few
operators (`+`, `^`, `->`, `/.`) are shorthand for functions too. Once the
idea of an *expression* and the way expressions are *evaluated* are clear,
the rest of the language follows.

## Everything is an expression

A number, a string and a symbol are *atoms*. Everything else has a *head*
and *arguments*, `head[arg1, arg2, ...]`, whatever it looks like when typed.
`FullForm` shows the structure:

```lemma
FullForm[x^2 + 3 x + 1]
FullForm[{1, 2, 3}]
FullForm[a -> b]
```

So a sum is `Plus[...]`, a list is `List[...]` and a rule is `Rule[...]`.
`Head` gives the head, and parts are numbered from 1, with part 0 the head:

```lemma
e = x^2 + 3 x + 1;
Head[e]
e[[2]]
Length[e]
```

Because a formula, a list and a program are all the same kind of thing, the
same tools work on all of them: you can map a function over the terms of a
sum, or replace parts of a program, exactly as you would with a list.

```lemma
Map[f, x^2 + 3 x + 1]
{1, 2, 3} /. List -> Plus
```

## Evaluation

When an expression is entered, Lemma evaluates it: first the head and the
arguments, then any rules that apply to the whole, and it repeats until
nothing changes. Built-in rules do arithmetic and put sums and products in a
standard order; your definitions add rules of their own.

```lemma
2 + 3 x + x + 1
Sin[Pi/6] + y
```

A symbol with no value stands for itself, which is what makes algebra
possible. Give it a value and it is replaced everywhere it is used:

```lemma
p = x^2 - 1;
p /. x -> 3
x = 3;
p
Clear[x];
p
```

The value of `p` was stored as `x^2 - 1`, and while `x` was 3 every use of `p`
saw 8.

### Two kinds of assignment

`=` evaluates its right side once, when the assignment is made. `:=` keeps
the right side unevaluated and evaluates it afresh at each use. The
difference shows with anything that changes:

```lemma
SeedRandom[1];
r1 = RandomInteger[100]; r2 := RandomInteger[100];
{r1, r1, r2, r2}
```

Functions are almost always defined with `:=`, because the body has to be
evaluated with each new argument.

## Functions and patterns

A definition is a *pattern* on the left and a body on the right. `x_` is a
pattern that matches anything and calls it `x`:

```lemma
square[x_] := x^2
square[7]
square[a + b]
```

Patterns can be restricted. `n_Integer` matches only integers, `x_?Positive`
only things that pass a test, and `/;` adds any condition. Lemma tries the
more specific definitions first, so special cases and general cases can sit
side by side:

```lemma
collatz[n_Integer?EvenQ] := n/2
collatz[n_Integer?OddQ] := 3 n + 1
c27 = NestWhileList[collatz, 27, # != 1 &];
Length[c27]
Max[c27]
```

`NestWhileList` applies `collatz` again and again while the test `# != 1 &`
holds, and keeps every step: the sequence from 27 takes 111 steps and climbs
as high as 9232 before falling to 1.

Definitions can also be made for particular values, and a function can
remember what it has computed by assigning to itself:

```lemma
fib[0] = 0; fib[1] = 1;
fib[n_] := fib[n] = fib[n - 1] + fib[n - 2]
fib[100]
```

### Pure functions

A function without a name is written with `#` for its argument and `&` at
the end. It is the usual way to give a small function to `Map`, `Select` or
`Sort`:

```lemma
Map[#^2 + 1 &, {1, 2, 3}]
Select[Range[30], PrimeQ[#] && Mod[#, 4] == 1 &]
SortBy[{"pear", "fig", "banana"}, StringLength]
```

`/@` is short for `Map` and `@@` for `Apply`; `f @ x` is `f[x]` and `x // f`
is `f[x]` too, which reads well at the end of a line:

```lemma
Sqrt /@ {4, 9, 16}
Plus @@ {1, 2, 3}
{3, 1, 2} // Sort
```

## Rules and replacement

A rule `lhs -> rhs` says "replace lhs with rhs". `/.` applies rules to an
expression:

```lemma
x^2 + y /. x -> 2
x^2 + y /. {x -> 2, y -> 10}
```

`Solve` gives its answers as rules, which is why they are used with `/.`:

```lemma
sols = Solve[x^2 - 3 x + 2 == 0, x]
x^3 /. sols
```

Rules can contain patterns, which makes them a small programming language of
their own. `:>` evaluates its right side after the match:

```lemma
{f[1], f[2], g[3]} /. f[n_] :> n^2
log[a b c] //. log[p_ q_] :> log[p] + log[q]
```

## Lists

Lists are written in braces and hold anything. They are the main data
structure: vectors, matrices, tables of data and sets are all lists.

```lemma
v = {5, 3, 8, 1};
v[[2]]
v[[-1]]
v[[2 ;; 3]]
Append[v, 10]
Sort[v]
```

Arithmetic and most mathematical functions apply to each element
(they are *listable*), so many loops are unnecessary:

```lemma
v + 1
v^2
{1, 2, 3} + {10, 20, 30}
Total[v]/Length[v]
```

`Table` builds lists from a formula, and `Range` makes sequences:

```lemma
Table[n^2, {n, 1, 6}]
Table[i j, {i, 3}, {j, 3}]
Range[0, 1, 0.25]
```

## Strings

Strings are written in double quotes and joined with `<>`:

```lemma
name = "Lemma";
"Hello, " <> name <> "!"
StringLength[name]
ToUpperCase[name]
StringSplit["a,b,c", ","]
```

## Comments, semicolons and earlier results

`(* ... *)` is a comment. A semicolon separates expressions on one line and
hides the output of the last. `%` is the last result:

```lemma
a = 5; b = 7; (* two assignments, no output *)
a b
% + 1
```

## Where to go next

The [function reference](21-numbers.html) describes every built-in
function. The next chapters work through the main areas: numbers, algebra,
calculus, graphics, linear algebra, differential equations, data, statistics,
programming and modeling.
