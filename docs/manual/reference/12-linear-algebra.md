# Linear algebra

A vector is a list and a matrix is a list of rows. Matrices of integers and
fractions are computed exactly, as are matrices with symbols or radicals,
whose entries are kept as simplified rational expressions. Matrices of
machine numbers (`1.5`, or `N[m]`) use numerical methods.

## Building vectors and matrices

### IdentityMatrix, DiagonalMatrix
`IdentityMatrix[n]` is the n × n identity; `DiagonalMatrix[{d1, d2, ...}]`
has the given diagonal and zeros elsewhere.

```lemma
IdentityMatrix[3]
DiagonalMatrix[{1, 2}]
```

### Diagonal
The diagonal of a matrix.

```lemma
Diagonal[{{1, 2}, {3, 4}}]
```

### HilbertMatrix
`HilbertMatrix[n]` has entries 1/(i + j - 1), a famously ill-conditioned
matrix useful for testing.

```lemma
HilbertMatrix[3]
```

### UnitVector
`UnitVector[n, k]` is the vector of length n with 1 in place k.

```lemma
UnitVector[3, 2]
```

### UpperTriangularize, LowerTriangularize
Set the entries below (or above) the diagonal to zero.

```lemma
UpperTriangularize[{{1, 2, 3}, {4, 5, 6}, {7, 8, 9}}]
LowerTriangularize[{{1, 2, 3}, {4, 5, 6}, {7, 8, 9}}]
```

## Structure

### Dimensions, ArrayDepth
`Dimensions[m]` is `{rows, columns}` (and more for deeper arrays);
`ArrayDepth` is the number of dimensions.

```lemma
Dimensions[{{1, 2, 3}, {4, 5, 6}}]
ArrayDepth[{{1, 2}, {3, 4}}]
```

### VectorQ, MatrixQ, SquareMatrixQ
Tests for a list of non-lists, a rectangular list of lists, and a square one.

```lemma
{VectorQ[{1, 2}], MatrixQ[{{1}, {2}}], SquareMatrixQ[{{1, 2}}]}
```

### SymmetricMatrixQ, HermitianMatrixQ, PositiveDefiniteMatrixQ
Whether a matrix equals its transpose, equals its conjugate transpose, or is
symmetric with all eigenvalues positive.

```lemma
SymmetricMatrixQ[{{1, 2}, {2, 1}}]
HermitianMatrixQ[{{1, I}, {-I, 1}}]
PositiveDefiniteMatrixQ[{{2, 1}, {1, 2}}]
```

## Products

### Dot
`a . b` multiplies vectors (the dot product), matrices, or a matrix and a
vector; `a . b . c` multiplies in a chain.

```lemma
{1, 2} . {3, 4}
{{1, 2}, {3, 4}} . {{1, 2}, {3, 4}}
{{1, 2}, {3, 4}} . {1, 1}
```

### Transpose, ConjugateTranspose
Rows become columns; `ConjugateTranspose` also conjugates the entries.

```lemma
Transpose[{{1, 2, 3}, {4, 5, 6}}]
ConjugateTranspose[{{1, I}, {0, 2}}]
```

### Cross
The cross product of two vectors in three dimensions.

```lemma
Cross[{1, 0, 0}, {0, 1, 0}]
```

### KroneckerProduct
The Kronecker (tensor) product of matrices.

```lemma
KroneckerProduct[{{1, 2}, {3, 4}}, {{0, 1}, {1, 0}}]
```

### Tr
The trace: the sum of the diagonal.

```lemma
Tr[{{1, 2}, {3, 4}}]
```

## Solving systems

### Det
The determinant.

```lemma
Det[{{1, 2}, {3, 4}}]
Det[{{a, b}, {c, d}}]
```

### Inverse
The inverse of a square matrix (with a message if it is singular).

```lemma
Inverse[{{1, 2}, {3, 4}}]
Inverse[{{a, b}, {c, d}}]
```

### LinearSolve
`LinearSolve[m, b]` solves `m . x == b`. It works for singular and
rectangular systems when they have a solution, giving one of them.

```lemma
LinearSolve[{{1, 2}, {3, 4}}, {5, 6}]
LinearSolve[{{1, 2, 3}, {4, 5, 6}}, {6, 15}]
```

### RowReduce
The reduced row echelon form.

```lemma
RowReduce[{{1, 2, 3}, {4, 5, 6}}]
```

### MatrixRank
The number of linearly independent rows.

```lemma
MatrixRank[{{1, 2}, {2, 4}}]
```

### NullSpace
A basis for the vectors x with `m . x == 0`.

```lemma
NullSpace[{{1, 2, 3}, {4, 5, 6}, {7, 8, 9}}]
```

### PseudoInverse
The Moore–Penrose pseudoinverse, which exists for any matrix.

```lemma
PseudoInverse[{{1, 2}, {2, 4}}]
```

### LeastSquares
`LeastSquares[m, b]` is the x that makes `Norm[m . x - b]` smallest: the
least-squares fit of an overdetermined system.

```lemma
LeastSquares[{{1, 1}, {1, 2}, {1, 3}}, {1, 2, 2}]
```

### MatrixPower, MatrixExp
`MatrixPower[m, n]` is m multiplied by itself n times (n may be negative);
`MatrixExp[m]` is the matrix exponential, exactly where possible.

```lemma
MatrixPower[{{1, 1}, {1, 0}}, 10]
MatrixExp[{{0, t}, {-t, 0}}]
```

## Eigenvalues

### Eigenvalues, Eigenvectors, Eigensystem
The eigenvalues, the eigenvectors, and `{values, vectors}`, sorted by
decreasing absolute value. For exact matrices the characteristic polynomial
is factored, eigenvalues come out as radicals or `Root` objects, and
eigenvectors are computed exactly; a repeated eigenvalue with too few
eigenvectors gets zero vectors. For machine-number matrices the methods are
Jacobi rotations (symmetric matrices) or Hessenberg reduction and the
shifted QR algorithm.

```lemma
Eigenvalues[{{1, 2}, {3, 4}}]
Eigenvectors[{{2, 1}, {1, 2}}]
Eigensystem[{{2, 0}, {0, 3}}]
Eigenvalues[N[HilbertMatrix[4]]]
```

### CharacteristicPolynomial
`CharacteristicPolynomial[m, x]` is `Det[m - x IdentityMatrix[n]]`.

```lemma
CharacteristicPolynomial[{{1, 2}, {3, 4}}, x]
```

## Norms and orthogonality

### Norm
The length of a vector (`Norm[v, p]` for the p-norm, including `Infinity`),
or the 2-norm of a matrix (`1`, `Infinity` and `"Frobenius"` also work).

```lemma
Norm[{3, 4}]
Norm[{1, 2, 3}, 1]
Norm[{{1, 2}, {3, 4}}, "Frobenius"]
```

### Normalize
The vector divided by its length.

```lemma
Normalize[{3, 4}]
```

### Projection
`Projection[u, v]` is the projection of u onto v.

```lemma
Projection[{1, 2}, {1, 1}]
```

### Orthogonalize
An orthonormal basis made from the vectors by the Gram–Schmidt process.

```lemma
Orthogonalize[{{1, 1}, {1, 0}}]
```

## Decompositions

### SingularValueList, SingularValueDecomposition
The singular values, largest first; and `{u, w, v}` with `m == u . w .
ConjugateTranspose[v]`. These are numerical.

```lemma
m = N[{{1, 2}, {3, 4}}];
SingularValueList[m]
{u, w, v} = SingularValueDecomposition[m];
Chop[u . w . Transpose[v] - m]
```

### QRDecomposition
`{q, r}` with `m == ConjugateTranspose[q] . r`, q's rows orthonormal and r
upper triangular.

```lemma
{q, r} = QRDecomposition[N[{{1, 2}, {3, 4}}]]
```

### CholeskyDecomposition
The upper triangular u with `ConjugateTranspose[u] . u == m`, for a
positive definite m.

```lemma
CholeskyDecomposition[{{4, 2}, {2, 3}}]
```

## Showing matrices

### Matrices on screen
`MatrixForm` shows a matrix in rows and columns between brackets; see
[MatrixForm](13-output.html#ref-MatrixForm).
