# Lists

A list is written `{a, b, c}`, which is `List[a, b, c]`. Lists hold anything,
nest to any depth (a matrix is a list of rows), and most functions of numbers
work on them element by element.

## Making lists

### List
`{a, b, ...}` or `List[a, b, ...]`.

```lemma
{1, x, "text", {2, 3}}
List[1, 2]
```

### Range
`Range[n]` is `{1, 2, ..., n}`; `Range[a, b]` runs from a to b, and
`Range[a, b, d]` in steps of d. Exact steps give exact values.

```lemma
Range[5]
Range[2, 10, 3]
Range[0, 1, 1/4]
```

### Table
`Table[expr, {i, imax}]` evaluates expr for i = 1, …, imax; `{i, imin,
imax}` and `{i, imin, imax, step}` set the start and step, and `{i, {v1, v2,
...}}` gives the values. Several iterators make a nested list (the first
outermost). `Table[expr, n]` repeats expr n times.

```lemma
Table[i^2, {i, 5}]
Table[i + j, {i, 2}, {j, 3}]
Table[x, {x, {a, b}}]
Table[RandomInteger[9], 3] // Length
```

### Array
`Array[f, n]` is `{f[1], ..., f[n]}`; `Array[f, {m, n}]` is an m × n array of
`f[i, j]`.

```lemma
Array[f, 3]
Array[#1 #2 &, {2, 3}]
```

### ConstantArray
`ConstantArray[c, n]` is a list of n copies of c; `ConstantArray[c, {m, n}]`
an m × n array.

```lemma
ConstantArray[0, {2, 3}]
```

## Taking lists apart

### Part
`list[[i]]` or `Part[list, i]` is the i-th element; negative i counts from
the end. `list[[{i, j}]]` takes several, `m[[i, j]]` goes into nested lists,
and `All` takes everything at a level. A part can be assigned to.

```lemma
v = {a, b, c, d, e};
v[[2]]
v[[-1]]
v[[{1, 3}]]
m = {{1, 2, 3}, {4, 5, 6}};
m[[2, 3]]
m[[All, 2]]
v[[2]] = x; v
```

### Span
`i ;; j` is a span: `list[[2 ;; 4]]` is elements 2 to 4, `;; j` starts at the
beginning, `i ;;` runs to the end, and `i ;; j ;; s` takes every s-th.

```lemma
v = {a, b, c, d, e};
v[[2 ;; 4]]
v[[;; ;; 2]]
v[[-2 ;;]]
v[[;; ;; -1]]
```

### First, Last, Most, Rest
The first and last elements, everything but the last, and everything but the
first.

```lemma
v = {a, b, c, d};
{First[v], Last[v]}
{Most[v], Rest[v]}
```

### Take, Drop, TakeDrop
`Take[list, n]` is the first n elements (the last n if n is negative), and
`Take[list, {m, n}]` elements m to n. `Drop` removes the same elements, and
`TakeDrop` gives both.

```lemma
v = {a, b, c, d, e};
Take[v, 2]
Take[v, -2]
Drop[v, {2, 4}]
TakeDrop[v, 2]
```

## Changing lists

### Append, Prepend, AppendTo, PrependTo
`Append[list, x]` and `Prepend[list, x]` give a new list with x added at the
end or the start. `AppendTo[v, x]` and `PrependTo[v, x]` change the list
stored in the variable v.

```lemma
Append[{a, b}, c]
Prepend[{a, b}, z]
w = {1}; AppendTo[w, 2]; PrependTo[w, 0]; w
```

### Join
`Join[list1, list2, ...]` puts lists end to end.

```lemma
Join[{1, 2}, {3}, {4, 5}]
```

### Flatten
`Flatten[list]` removes all inner braces; `Flatten[list, n]` only n levels.

```lemma
Flatten[{1, {2, {3, 4}}}]
Flatten[{1, {2, {3, 4}}}, 1]
```

### Partition
`Partition[list, n]` splits a list into pieces of length n (dropping any
leftover); `Partition[list, n, d]` starts a piece every d elements, so
pieces overlap when d < n.

```lemma
Partition[Range[7], 3]
Partition[Range[6], 3, 1]
```

### Reverse
The elements in the opposite order.

```lemma
Reverse[{1, 2, 3}]
```

### Riffle
`Riffle[list, x]` puts x between the elements; `Riffle[list, {x1, x2, ...}]`
interleaves two lists.

```lemma
Riffle[{a, b, c}, x]
Riffle[{a, b, c}, {1, 2}]
```

## Sorting and ordering

### Sort, ReverseSort
`Sort[list]` puts a list in Mathematica's canonical order: numbers by value,
then symbols and strings alphabetically, then expressions. `Sort[list, p]`
uses p to compare (`p[a, b]` is `True` when a comes first). `ReverseSort`
sorts in descending order.

```lemma
Sort[{3, 1, 2}]
Sort[{c, 2, "b", a, 1.5}]
Sort[{3, 1, 2}, Greater]
ReverseSort[{3, 1, 2}]
```

### SortBy
`SortBy[list, f]` sorts by the values of f; elements with equal values keep
their canonical order.

```lemma
SortBy[{"apple", "fig", "banana"}, StringLength]
SortBy[{{1, "b"}, {2, "a"}}, Last]
```

### Ordering
`Ordering[list]` gives the positions of the elements in sorted order, so
`list[[Ordering[list]]]` is sorted; `Ordering[list, n]` the first n of them
(the last n for negative n).

```lemma
Ordering[{30, 10, 20}]
Ordering[{30, 10, 20}, -1]
```

### OrderedQ
`True` if the list is already in canonical order.

```lemma
OrderedQ[{1, 2, 2, 5}]
OrderedQ[{b, a}]
```

### TakeLargest, TakeSmallest
`TakeLargest[list, n]` is the n largest elements, largest first;
`TakeSmallest` the n smallest. On an association they keep the keys.

```lemma
TakeLargest[{5, 1, 9, 3}, 2]
TakeSmallest[<|"a" -> 5, "b" -> 1, "c" -> 9|>, 2]
```

### TakeLargestBy, TakeSmallestBy, MaximalBy, MinimalBy
`TakeLargestBy[list, f, n]` is the n elements with the largest values of f.
`MaximalBy[list, f]` is every element at which f is largest, and `MinimalBy`
every one at which it is smallest.

```lemma
TakeLargestBy[{"a", "bbb", "cc"}, StringLength, 2]
TakeSmallestBy[{"a", "bbb", "cc"}, StringLength, 1]
MaximalBy[{"a", "bbb", "cc", "ddd"}, StringLength]
MinimalBy[{-3, 1, 3, -1}, Abs]
```

## Sets

### Union, Intersection, Complement
`Union` combines lists and removes duplicates, sorting the result;
`Intersection` keeps the elements common to all; `Complement[all, l1, ...]`
the elements of the first list in none of the others.

```lemma
Union[{3, 1, 2}, {2, 4}]
Intersection[{1, 2, 3}, {2, 3, 4}]
Complement[{1, 2, 3, 4}, {2, 4}]
```

### DeleteDuplicates
Removes repeated elements, keeping the first of each, in the original order.

```lemma
DeleteDuplicates[{1, 2, 1, 3, 2}]
```

### CountDistinct
The number of different elements.

```lemma
CountDistinct[{a, b, a, c}]
```

## Finding elements

### Select
`Select[list, crit]` keeps the elements for which `crit` gives `True`.
`Select[list, crit, n]` stops after n. `Select[crit]` is an operator form for
use in `Dataset` queries and `//`.

```lemma
Select[Range[10], EvenQ]
Select[Range[100], PrimeQ, 5]
Range[10] // Select[# > 7 &]
```

### Cases, DeleteCases
`Cases[list, pattern]` keeps the elements that match a pattern, and
`Cases[list, pattern :> rhs]` transforms them; `DeleteCases` removes them. A
third argument searches deeper levels (`Infinity` for all).

```lemma
Cases[{1, a, 2.5, "s", 3}, _Integer]
Cases[{f[1], g[2], f[3]}, f[x_] :> x^2]
DeleteCases[{1, a, 2, b}, _Symbol]
Cases[{1, {2, {3}}}, _Integer, Infinity]
```

### Pick
`Pick[list, sel]` keeps the elements whose partner in sel is `True`;
`Pick[list, sel, patt]` those whose partner matches patt.

```lemma
Pick[{a, b, c, d}, {True, False, True, False}]
Pick[{a, b, c}, {1, 0, 1}, 1]
```

### Position
The positions at which a pattern occurs, as lists of indices.

```lemma
Position[{a, b, a, c}, a]
Position[{{1, 2}, {3, 1}}, 1]
```

### Count
The number of elements matching a pattern (at level 1, or the levels given).

```lemma
Count[{a, b, a, c}, a]
Count[{1, x, 2.5, 3}, _Integer]
```

### MemberQ, FreeQ
`MemberQ[list, patt]` is `True` if some element matches; `FreeQ[expr, patt]`
is `True` if nothing anywhere in expr matches.

```lemma
MemberQ[{1, 2, 3}, 2]
FreeQ[x^2 + y, z]
```

## Measuring lists

### Length
The number of elements (of the arguments, for any expression).

```lemma
Length[{1, 2, 3}]
Length[f[a, b]]
```

### Depth
One more than the deepest level of nesting: a number has depth 1, a flat list
depth 2.

```lemma
Depth[{1, {2, {3}}}]
```

## Arithmetic on lists

### Total
`Total[list]` adds the elements, which for a matrix adds the rows (giving
column totals). `Total[list, 2]` adds down two levels, and
`Total[list, Infinity]` adds everything.

```lemma
Total[{1, 2, 3, 4}]
Total[{{1, 2}, {3, 4}}]
Total[{{1, 2}, {3, 4}}, 2]
```

### Accumulate
Running totals.

```lemma
Accumulate[{1, 2, 3, 4}]
```

### Differences, Ratios
`Differences[list]` is the successive differences, and `Differences[list, n]`
the n-th differences. `Ratios` is the successive ratios.

```lemma
Differences[{1, 4, 9, 16}]
Differences[{1, 4, 9, 16}, 2]
Ratios[{1, 2, 6, 24}]
```

### Rescale
`Rescale[list]` maps the values linearly onto 0 to 1; `Rescale[x, {min,
max}]` scales x as if the range were min to max.

```lemma
Rescale[{0, 5, 10}]
Rescale[5, {0, 20}]
```

## Combinations

### Tuples
`Tuples[list, n]` is every list of n elements drawn from list.

```lemma
Tuples[{0, 1}, 3]
```

### Subsets
`Subsets[list]` is every subset, smallest first; `Subsets[list, k]` those
with at most k elements, `Subsets[list, {k}]` those with exactly k, and
`Subsets[list, {kmin, kmax}]` those in between.

```lemma
Subsets[{a, b, c}]
Subsets[{a, b, c, d}, {2}]
```

### Permutations
Every ordering of the elements.

```lemma
Permutations[{1, 2, 3}]
```

## Grouping

### Split, SplitBy
`Split[list]` breaks a list into runs of equal elements; `SplitBy[list, f]`
into runs with equal values of f.

```lemma
Split[{1, 1, 2, 2, 2, 3, 1}]
SplitBy[Range[10], # < 4 &]
```

### Gather, GatherBy
`Gather[list]` collects equal elements into lists, in order of first
appearance; `GatherBy[list, f]` collects elements with equal values of f.
(`GroupBy` does the same into an association.)

```lemma
Gather[{1, 2, 1, 3, 2}]
GatherBy[Range[10], Mod[#, 3] &]
```

### Tally
`Tally[list]` gives each distinct element with the number of times it occurs,
in order of first appearance. (`Counts` gives an association.)

```lemma
Tally[{a, b, a, c, a}]
```

## Combining lists element by element

### Thread
`Thread[f[{a1, a2}, {b1, b2}]]` is `{f[a1, b1], f[a2, b2]}`; it is how a
list of rules is made from two lists.

```lemma
Thread[f[{a, b}, {x, y}]]
Thread[{a, b} -> {1, 2}]
```

### MapThread
`MapThread[f, {list1, list2, ...}]` applies f to corresponding elements.

```lemma
MapThread[f, {{a, b}, {x, y}}]
MapThread[#1^#2 &, {{2, 3}, {10, 2}}]
```

### Outer
`Outer[f, list1, list2]` applies f to every pair, giving a table.

```lemma
Outer[Times, {1, 2}, {a, b, c}]
```

### Inner
`Inner[f, list1, list2, g]` is `g[f[a1, b1], f[a2, b2], ...]`, a generalized
dot product.

```lemma
Inner[f, {a, b}, {x, y}, g]
Inner[Times, {1, 2, 3}, {4, 5, 6}, Plus]
```
