# Linear algebra

Vectors are lists and matrices are lists of rows, so everything in the
chapter on lists applies to them too. Lemma computes exactly with integer,
fractional and symbolic matrices, and numerically with matrices of machine
numbers.

## Vectors and matrices

```lemma
m = {{2, 1, 0}, {1, 3, 1}, {0, 1, 4}};
MatrixForm[m]
Dimensions[m]
m[[2]]
m[[All, 2]]
```

Addition and multiplication by numbers work element by element; `.` is the
matrix product:

```lemma
v = {1, 2, 3};
2 v + 1
m . v
m . m // MatrixForm
v . v
Transpose[m] == m
```

`*` (or a space) multiplies element by element, which is not the matrix
product; this is a common slip:

```lemma
{{1, 2}, {3, 4}} {{1, 2}, {3, 4}}
{{1, 2}, {3, 4}} . {{1, 2}, {3, 4}}
```

## Solving linear systems

The system

  2x + y = 3, x + 3y + z = 5, y + 4z = 6

is `m . {x, y, z} == rhs`:

```lemma
rhs = {3, 5, 6};
LinearSolve[m, rhs]
m . % == rhs
```

`Inverse` and `Det` are there too, though solving directly is faster and more
accurate than multiplying by an inverse:

```lemma
Det[m]
Inverse[m] // MatrixForm
```

A singular system has either no solution or infinitely many. `RowReduce`
shows which, `MatrixRank` counts the independent equations, and `NullSpace`
gives the directions in which solutions can move:

```lemma
s = {{1, 2, 3}, {4, 5, 6}, {7, 8, 9}};
{Det[s], MatrixRank[s]}
RowReduce[s]
NullSpace[s]
LinearSolve[s, {6, 15, 24}]
```

The general solution of the last system is `{0, 3, 0}` plus any multiple of
`{1, -2, 1}`.

Symbolic matrices work the same way:

```lemma
Inverse[{{a, b}, {c, d}}]
Det[{{1, t}, {t, 1}}]
```

## Eigenvalues and eigenvectors

```lemma
Eigenvalues[m]
Eigenvalues[{{2, 1}, {1, 2}}]
Eigensystem[{{2, 1}, {1, 2}}]
```

Exact eigenvalues can be radicals; `N` gives numbers, and a matrix of
machine numbers is handled numerically from the start:

```lemma
Eigenvalues[m] // N
Eigenvalues[N[m]]
```

### Example: a Markov chain

A town's weather is sunny, cloudy or rainy, and tomorrow's depends only on
today's. Row i of p gives the chances of tomorrow's weather after weather i:

```lemma
p = {{0.7, 0.2, 0.1}, {0.3, 0.4, 0.3}, {0.2, 0.3, 0.5}};
Total /@ p
```

The weather a week after a sunny day:

```lemma
{1, 0, 0} . MatrixPower[p, 7]
```

In the long run the chances settle to the stationary distribution, the
eigenvector of the transpose for eigenvalue 1, scaled to add to 1:

```lemma
{vals, vecs} = Eigensystem[Transpose[p]];
vals
stationary = vecs[[1]]/Total[vecs[[1]]]
stationary . p - stationary // Chop
```

## Least squares

An overdetermined system has more equations than unknowns and usually no
exact solution. `LeastSquares` finds the x that comes closest. Fitting a
line a + b t through four points:

```lemma
t = {0, 1, 2, 3}; y = {1.1, 1.9, 3.2, 3.9};
design = Transpose[{ConstantArray[1, 4], t}]
LeastSquares[design, y]
```

The same line from `Fit`, which builds the design matrix itself:

```lemma
Fit[Transpose[{t, y}], {1, x}, x]
```

## Decompositions

The singular value decomposition, QR and Cholesky decompositions are
available for numerical work:

```lemma
a = N[{{3, 2, 2}, {2, 3, -2}}];
SingularValueList[a]
{u, w, v} = SingularValueDecomposition[a];
Chop[u . w . Transpose[v] - a]
CholeskyDecomposition[{{4, 2}, {2, 3}}]
```
