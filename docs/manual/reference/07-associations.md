# Associations and datasets

An association, `<|key1 -> value1, key2 -> value2, ...|>`, is a table that
looks values up by key. Keys keep the order they were given in. A list of
associations with the same keys is a table of records, and `Dataset` shows
and queries one as a table.

## Associations

### Association
`<|k1 -> v1, ...|>` or `Association[{k1 -> v1, ...}]`. A later rule for the
same key replaces an earlier one.

```lemma
a = <|"x" -> 1, "y" -> 2, "z" -> 3|>
Association[{"p" -> 1, "q" -> 2, "p" -> 5}]
```

Looking up: `a[key]` gives the value, or `Missing["KeyAbsent", key]`;
`a[[key]]` does the same, and `a[[n]]` is the n-th value. A variable's
association can be changed with `a[key] = value`.

```lemma
a = <|"x" -> 1, "y" -> 2, "z" -> 3|>;
a["y"]
a["w"]
a[[3]]
a["w"] = 4; a
```

Functions of values work on associations and keep the keys: `Map`,
`Select`, arithmetic, and `Total`, `Mean`, `Max` and `Min` (of the values).

```lemma
a = <|"x" -> 1, "y" -> 2, "z" -> 3|>;
Map[#^2 &, a]
Select[a, # > 2 &]
a + a
Total[a]
```

### Keys, Values
The keys and the values, as lists.

```lemma
Keys[<|"x" -> 1, "y" -> 2|>]
Values[<|"x" -> 1, "y" -> 2|>]
```

### Lookup
`Lookup[a, key]` is `a[key]`; `Lookup[a, key, default]` gives default when
the key is absent, and `Lookup[a, {k1, k2}]` looks up several.

```lemma
a = <|"x" -> 1, "y" -> 2|>;
Lookup[a, "w", 0]
Lookup[a, {"x", "y"}]
```

### Key
`Key[k]` marks k as a key, which matters when the key is itself a list (a
plain list in `Lookup` would mean several keys).

```lemma
Lookup[<|{1, 2} -> "pair"|>, Key[{1, 2}]]
```

### KeyTake, KeyDrop
Keep only the given keys, or remove them.

```lemma
a = <|"x" -> 1, "y" -> 2, "z" -> 3|>;
KeyTake[a, {"x", "z"}]
KeyDrop[a, "x"]
```

### KeySort
Sorts an association by its keys.

```lemma
KeySort[<|"b" -> 1, "a" -> 2|>]
```

### KeyExistsQ
`True` if the key is present.

```lemma
KeyExistsQ[<|"x" -> 1|>, "x"]
```

### KeyValueMap
`KeyValueMap[f, a]` is `{f[k1, v1], f[k2, v2], ...}`.

```lemma
KeyValueMap[f, <|"x" -> 1, "y" -> 2|>]
KeyValueMap[#1 <> "=" <> ToString[#2] &, <|"x" -> 1, "y" -> 2|>]
```

### AssociationThread
Makes an association from a list of keys and a list of values.

```lemma
AssociationThread[{"a", "b"}, {1, 2}]
AssociationThread[{"a", "b"} -> {1, 2}]
```

### AssociationMap
`AssociationMap[f, keys]` is `<|k1 -> f[k1], ...|>`.

```lemma
AssociationMap[StringLength, {"ab", "c"}]
```

### AssociationQ
`True` for an association.

```lemma
AssociationQ[<|"x" -> 1|>]
AssociationQ[{"x" -> 1}]
```

### Merge
`Merge[{a1, a2, ...}, f]` combines associations, applying f to the list of
values each key has.

```lemma
Merge[{<|"a" -> 1|>, <|"a" -> 2, "b" -> 3|>}, Total]
```

## Counting and grouping

### Counts, CountsBy
`Counts[list]` is an association from each distinct element to the number of
times it occurs; `CountsBy[list, f]` counts the values of f.

```lemma
Counts[{"b", "a", "b", "c", "b"}]
CountsBy[Range[10], EvenQ]
```

### GroupBy
`GroupBy[list, f]` groups the elements by the value of f, as an association
of lists. `GroupBy[list, f -> g]` applies g to each element as it is grouped,
and `GroupBy[list, f, r]` (or `f -> g, r`) reduces each group with r.
`GroupBy[f]` is an operator form, used in `Dataset` queries.

```lemma
GroupBy[Range[10], EvenQ]
GroupBy[{{"a", 1}, {"b", 2}, {"a", 3}}, First -> Last, Total]
```

## Missing data

### Missing
`Missing[]` stands for a value that is not there: an empty cell in an
imported file, an absent key. `Missing["reason"]` records why. Statistics
functions skip `Missing` values only after `DeleteMissing`, so missing data
is never ignored silently.

```{.lemma .unevaluated}
Missing[]
<|"x" -> 1|>["y"]
```

### MissingQ
`True` for a `Missing` value.

```lemma
MissingQ[Missing["NotAvailable"]]
Select[{1, Missing[], 3}, MissingQ]
```

### DeleteMissing
Removes `Missing` values from a list (or an association).

```lemma
DeleteMissing[{1, Missing[], 3}]
Mean[DeleteMissing[{1, Missing[], 3}]]
```

## Datasets

### Dataset
`Dataset[rows]` wraps a list of associations (or a list of lists) and shows it
as a table. `Import[file, "Dataset"]` makes one from a CSV or Excel file.
Queries are written as in Mathematica: `ds[rows, columns]`, or `ds[op1, op2,
...]` where each operation applies to the result of the one before, first on
the whole table and then down into rows and columns.

```lemma
rows = {<|"name" -> "Ann", "dept" -> "Sales", "pay" -> 52|>,
        <|"name" -> "Bo", "dept" -> "IT", "pay" -> 61|>,
        <|"name" -> "Cy", "dept" -> "Sales", "pay" -> 48|>};
ds = Dataset[rows]
ds[All, "pay"]
ds[Mean, "pay"]
ds[Select[#pay > 50 &], {"name", "pay"}]
ds[GroupBy["dept"], Total, "pay"]
ds[2]
Length[ds]
```

A query whose result is not a table (a column, or one value per group)
gives a plain list or association, where Mathematica keeps a `Dataset`.
`Normal[ds]` gives the rows as a list of associations.

```lemma
rows = {<|"name" -> "Ann", "pay" -> 52|>, <|"name" -> "Bo", "pay" -> 61|>};
Normal[Dataset[rows]][[1]]
```

A list of associations can also be used directly: `rows[[All, "pay"]]` is a
column, as in Mathematica.

```lemma
rows = {<|"name" -> "Ann", "pay" -> 52|>, <|"name" -> "Bo", "pay" -> 61|>};
rows[[All, "pay"]]
```

### JoinAcross
`JoinAcross[a, b, key]` joins two tables (lists of associations or datasets)
on the rows whose key columns agree. The key can be `{"k1", "k2"}`, or
`"ka" -> "kb"` when the columns have different names. A fourth argument,
`"Left"`, `"Right"` or `"Outer"`, keeps unmatched rows, filling the other
table's columns with `Missing[]`.

```lemma
people = {<|"id" -> 1, "name" -> "Ann"|>, <|"id" -> 2, "name" -> "Bo"|>};
orders = {<|"id" -> 1, "total" -> 30|>, <|"id" -> 1, "total" -> 12|>};
JoinAcross[people, orders, "id"]
JoinAcross[people, orders, "id", "Left"]
```
