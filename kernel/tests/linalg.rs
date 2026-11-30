//! Round five: linear algebra. Results were cross-checked against SymPy
//! (exact) and NumPy/SciPy (numeric) on random matrices.

use lemma_kernel::{Kernel, Output};
use std::cell::RefCell;
use std::rc::Rc;

struct Session {
    k: Kernel,
    log: Rc<RefCell<Vec<Output>>>,
}

impl Session {
    fn new() -> Session {
        let log = Rc::new(RefCell::new(Vec::new()));
        let l2 = log.clone();
        Session { k: Kernel::new(Box::new(move |o| l2.borrow_mut().push(o))), log }
    }
    fn run(&mut self, src: &str) -> (Vec<String>, Vec<String>) {
        self.log.borrow_mut().clear();
        self.k.run_cell(src);
        let mut res = Vec::new();
        let mut other = Vec::new();
        for o in self.log.borrow().iter() {
            match o {
                Output::Result { text, .. } => res.push(text.clone()),
                Output::Print(t) | Output::Message(t) => other.push(t.clone()),
            }
        }
        (res, other)
    }
    fn check(&mut self, cases: &[(&str, &str)]) {
        for (input, want) in cases {
            let (res, other) = self.run(input);
            assert_eq!(res.join("\n"), *want, "\n  input: {}\n  messages: {:?}", input, other);
        }
    }
}

#[test]
fn construction() {
    let mut s = Session::new();
    s.check(&[
        ("IdentityMatrix[3]", "{{1, 0, 0}, {0, 1, 0}, {0, 0, 1}}"),
        ("DiagonalMatrix[{a, b, c}]", "{{a, 0, 0}, {0, b, 0}, {0, 0, c}}"),
        ("DiagonalMatrix[{1, 2}, 1]", "{{0, 1, 0}, {0, 0, 2}, {0, 0, 0}}"),
        ("Diagonal[{{1, 2, 3}, {4, 5, 6}}]", "{1, 5}"),
        ("Tr[{{1, 2}, {3, 4}}]", "5"),
        ("Dimensions[{{{1, 2}, {3, 4}}, {{5, 6}, {7, 8}}}]", "{2, 2, 2}"),
        ("Dimensions[{{1, 2}, {3}}]", "{2}"),
        ("ArrayDepth[{{1, 2}, {3, 4}}]", "2"),
        ("UnitVector[3, 2]", "{0, 1, 0}"),
        ("HilbertMatrix[3]", "{{1, 1/2, 1/3}, {1/2, 1/3, 1/4}, {1/3, 1/4, 1/5}}"),
        ("UpperTriangularize[{{1, 2, 3}, {4, 5, 6}, {7, 8, 9}}]", "{{1, 2, 3}, {0, 5, 6}, {0, 0, 9}}"),
        ("ConjugateTranspose[{{1, I}, {2, 3 - I}}]", "{{1, 2}, {-I, 3 + I}}"),
        ("Cross[{a, b, c}, {x, y, z}]", "{-c y + b z, c x - a z, -b x + a y}"),
        ("Cross[{1, 2, 3}, {4, 5, 6}]", "{-3, 6, -3}"),
        ("KroneckerProduct[{{1, 2}, {3, 4}}, {{0, 1}, {1, 0}}]", "{{0, 1, 0, 2}, {1, 0, 2, 0}, {0, 3, 0, 4}, {3, 0, 4, 0}}"),
        ("{{1, 2}, {3, 4}} . {{0, 1}, {1, 0}} . {1, 1}", "{3, 7}"),
        ("SymmetricMatrixQ[{{1, a}, {a, 1}}]", "True"),
        ("HermitianMatrixQ[{{1, I}, {-I, 1}}]", "True"),
        ("PositiveDefiniteMatrixQ[{{2, -1}, {-1, 2}}]", "True"),
        ("PositiveDefiniteMatrixQ[{{1, 2}, {2, 1}}]", "False"),
    ]);
}

#[test]
fn elimination() {
    let mut s = Session::new();
    s.check(&[
        ("Det[{{1, 2}, {3, 4}}]", "-2"),
        ("Det[{{a, b}, {c, d}}]", "-b c + a d"),
        ("Det[HilbertMatrix[5]]", "1/266716800000"),
        ("Inverse[{{1, 2}, {3, 4}}]", "{{-2, 1}, {3/2, -1/2}}"),
        ("Inverse[{{a, b}, {c, d}}]", "{{d/(-b c + a d), -b/(-b c + a d)}, {-c/(-b c + a d), a/(-b c + a d)}}"),
        ("Inverse[HilbertMatrix[3]]", "{{9, -36, 30}, {-36, 192, -180}, {30, -180, 180}}"),
        ("Inverse[{{1, I}, {-I, 2}}]", "{{2, -I}, {I, 1}}"),
        ("Inverse[{{1, 2}, {2, 4}}]", "Inverse[{{1, 2}, {2, 4}}]"),
        ("LinearSolve[{{1, 2}, {3, 4}}, {5, 6}]", "{-4, 9/2}"),
        ("LinearSolve[{{1, 1, 1}, {1, 2, 3}}, {6, 14}]", "{-2, 8, 0}"),
        ("LinearSolve[{{2, 1}, {1, 3}}, {{1, 0}, {0, 1}}]", "{{3/5, -1/5}, {-1/5, 2/5}}"),
        ("LinearSolve[{{a, 1}, {1, a}}, {1, 2}]", "{(-2 + a)/(-1 + a^2), (-1 + 2 a)/(-1 + a^2)}"),
        ("LinearSolve[{{1, 2}, {2, 4}}, {1, 1}]", "LinearSolve[{{1, 2}, {2, 4}}, {1, 1}]"),
        ("RowReduce[{{1, 2, 3}, {4, 5, 6}, {7, 8, 9}}]", "{{1, 0, -1}, {0, 1, 2}, {0, 0, 0}}"),
        ("RowReduce[{{2, 4, 6, 8}, {1, 3, 5, 7}}]", "{{1, 0, -1, -2}, {0, 1, 2, 3}}"),
        ("MatrixRank[{{1, 2, 3}, {4, 5, 6}, {7, 8, 9}}]", "2"),
        ("NullSpace[{{1, 2, 3}, {4, 5, 6}, {7, 8, 9}}]", "{{1, -2, 1}}"),
        ("NullSpace[{{1, 1, 1}}]", "{{-1, 0, 1}, {-1, 1, 0}}"),
        ("NullSpace[{{1, a}, {a, a^2}}]", "{{-a, 1}}"),
        ("MatrixPower[{{1, 1}, {1, 0}}, 10]", "{{89, 55}, {55, 34}}"),
        ("MatrixPower[{{1, 2}, {3, 4}}, -2]", "{{11/2, -5/2}, {-15/4, 7/4}}"),
        ("MatrixPower[{{a, b}, {0, a}}, 3]", "{{a^3, 3 a^2 b}, {0, a^3}}"),
        ("PseudoInverse[{{1, 2}, {2, 4}, {3, 6}}]", "{{1/70, 1/35, 3/70}, {1/35, 2/35, 3/35}}"),
        ("LeastSquares[{{1, 1}, {1, 2}, {1, 3}}, {1, 2, 2}]", "{2/3, 1/2}"),
    ]);
}

#[test]
fn eigensystems() {
    let mut s = Session::new();
    s.check(&[
        ("CharacteristicPolynomial[{{1, 2}, {3, 4}}, x]", "-2 - 5 x + x^2"),
        ("Eigenvalues[{{1, 2}, {3, 4}}]", "{(5 + Sqrt[33])/2, -(-5 + Sqrt[33])/2}"),
        ("Eigenvectors[{{1, 2}, {3, 4}}]", "{{(-3 + Sqrt[33])/6, 1}, {-(3 + Sqrt[33])/6, 1}}"),
        ("Eigensystem[{{2, 1}, {1, 2}}]", "{{3, 1}, {{1, 1}, {-1, 1}}}"),
        ("Eigenvalues[{{0, 1}, {1, 0}}]", "{-1, 1}"),
        ("Eigenvalues[{{1, 1}, {-1, 1}}]", "{1 - I, 1 + I}"),
        ("Eigenvalues[{{2, 0, 0}, {0, 2, 0}, {0, 0, 3}}]", "{3, 2, 2}"),
        ("Eigenvectors[{{2, 0, 0}, {0, 2, 0}, {0, 0, 3}}]", "{{0, 0, 1}, {0, 1, 0}, {1, 0, 0}}"),
        ("Eigenvectors[{{1, 1}, {0, 1}}]", "{{1, 0}, {0, 0}}"),
        ("Eigenvalues[{{1, 2, 3}, {4, 5, 6}, {7, 8, 10}}]", "{Root[3 - 12 #1 - 16 #1^2 + #1^3 &, 3], Root[3 - 12 #1 - 16 #1^2 + #1^3 &, 1], Root[3 - 12 #1 - 16 #1^2 + #1^3 &, 2]}"),
        ("Eigenvectors[{{2, 1, 0}, {1, 2, 1}, {0, 1, 2}}]", "{{1, Sqrt[2], 1}, {-1, 0, 1}, {1, -Sqrt[2], 1}}"),
        ("Eigenvalues[{{a, b}, {c, d}}]", "{(a + d - Sqrt[a^2 + 4 b c - 2 a d + d^2])/2, (a + d + Sqrt[a^2 + 4 b c - 2 a d + d^2])/2}"),
        ("Eigenvalues[{{2, 1}, {1, 2}}, 1]", "{3}"),
        ("Eigenvalues[{{1., 2.}, {3., 4.}}]", "{5.37228, -0.372281}"),
        ("Eigensystem[{{2., 1.}, {1., 2.}}]", "{{3., 1.}, {{0.707107, 0.707107}, {0.707107, -0.707107}}}"),
        ("MatrixExp[{{0, 1}, {0, 0}}]", "{{1, 1}, {0, 1}}"),
        ("MatrixExp[{{1, 1}, {0, 1}}]", "{{E, E}, {0, E}}"),
        ("MatrixExp[{{0, t}, {-t, 0}}]", "{{Cos[t], Sin[t]}, {-Sin[t], Cos[t]}}"),
        ("MatrixExp[{{1., 2.}, {3., 4.}}]", "{{51.969, 74.7366}, {112.105, 164.074}}"),
        ("Solve[x^2 + t^2 == 0, x]", "{{x -> -I t}, {x -> I t}}"),
    ]);
}

#[test]
fn norms_and_decompositions() {
    let mut s = Session::new();
    s.check(&[
        ("Norm[{3, 4}]", "5"),
        ("Norm[{x, y}]", "Sqrt[Abs[x]^2 + Abs[y]^2]"),
        ("Norm[{1, -5, 2}, Infinity]", "5"),
        ("Norm[{{1, 2}, {3, 4}}]", "Sqrt[15 + Sqrt[221]]"),
        ("Norm[{{1, 2}, {3, 4}}, \"Frobenius\"]", "Sqrt[30]"),
        ("Normalize[{1, 1}]", "{1/Sqrt[2], 1/Sqrt[2]}"),
        ("Projection[{1, 2, 3}, {0, 0, 1}]", "{0, 0, 3}"),
        ("Orthogonalize[{{1, 1, 0}, {1, 0, 1}, {0, 1, 1}}]", "{{1/Sqrt[2], 1/Sqrt[2], 0}, {1/Sqrt[6], -1/Sqrt[6], Sqrt[2]/Sqrt[3]}, {-1/Sqrt[3], 1/Sqrt[3], 1/Sqrt[3]}}"),
        ("SingularValueList[{{1, 2}, {3, 4}}]", "{Sqrt[15 + Sqrt[221]], Sqrt[15 - Sqrt[221]]}"),
        ("SingularValueList[{{1., 2.}, {3., 4.}}]", "{5.46499, 0.365966}"),
        ("QRDecomposition[{{1, 2}, {3, 4}}]", "{{{1/Sqrt[10], 3/Sqrt[10]}, {3/Sqrt[10], -1/Sqrt[10]}}, {{Sqrt[10], 14/Sqrt[10]}, {0, 2/Sqrt[10]}}}"),
        ("CholeskyDecomposition[{{4, 2}, {2, 3}}]", "{{2, 1}, {0, Sqrt[2]}}"),
        ("CholeskyDecomposition[{{4., 2.}, {2., 3.}}]", "{{2., 1.}, {0., 1.41421}}"),
        ("Abs[-Sqrt[2]]", "Sqrt[2]"),
        ("Conjugate[Pi/4]", "Pi/4"),
        ("{10/Sqrt[10], Sqrt[2]/2, 6/Sqrt[2], Sqrt[2]/(2 Sqrt[3])}", "{Sqrt[10], 1/Sqrt[2], 3 Sqrt[2], 1/Sqrt[6]}"),
    ]);
}

#[test]
fn messages() {
    let mut s = Session::new();
    let (_, m) = s.run("Inverse[{{1, 2}, {2, 4}}]");
    assert!(m[0].starts_with("Inverse::sing"));
    let (_, m) = s.run("Det[{{1, 2, 3}}]");
    assert!(m[0].starts_with("Det::matsq"));
    let (_, m) = s.run("LinearSolve[{{1, 2}, {2, 4}}, {1, 1}]");
    assert!(m[0].starts_with("LinearSolve::nosol"));
}
