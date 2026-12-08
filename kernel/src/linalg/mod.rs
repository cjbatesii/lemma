//! Linear algebra: constructing matrices, Det, Inverse, LinearSolve,
//! RowReduce, NullSpace, MatrixRank, eigensystems, decompositions, norms,
//! MatrixPower and MatrixExp.
//!
//! A matrix is computed in the best number system its entries allow:
//! exact rationals, machine numbers, or general expressions (see `field`).

pub mod eigen;
pub mod field;
pub mod gauss;
pub mod numeric;

use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::num::{self, RBig};
use field::{Ex, Field, C, C64, F64, Q};

pub type Mat = Vec<Vec<Expr>>;

pub(crate) fn c(h: &str, a: Vec<Expr>) -> Expr {
    Expr::call(h, a)
}

/// A rectangular list of lists whose entries are not lists.
pub fn matrix(e: &Expr) -> Option<Mat> {
    if !e.is_list() || e.args().is_empty() {
        return None;
    }
    let rows = e.args();
    let w = rows[0].args().len();
    if w == 0 {
        return None;
    }
    let mut m = Vec::with_capacity(rows.len());
    for r in rows {
        if !r.is_list() || r.args().len() != w || r.args().iter().any(|x| x.is_list()) {
            return None;
        }
        m.push(r.args().to_vec());
    }
    Some(m)
}

pub fn vector(e: &Expr) -> Option<Vec<Expr>> {
    if e.is_list() && !e.args().is_empty() && e.args().iter().all(|x| !x.is_list()) {
        Some(e.args().to_vec())
    } else {
        None
    }
}

pub fn to_expr_matrix(m: &Mat) -> Expr {
    Expr::list(m.iter().map(|r| Expr::list(r.clone())).collect())
}

pub fn identity_expr(n: usize) -> Expr {
    Expr::list((0..n).map(|i| Expr::list((0..n).map(|j| Expr::int((i == j) as i64)).collect())).collect())
}

pub fn map_entries(k: &mut Kernel, m: &Expr, f: impl Fn(&mut Kernel, &Expr) -> R<Expr>) -> R<Expr> {
    fn go(k: &mut Kernel, m: &Expr, f: &dyn Fn(&mut Kernel, &Expr) -> R<Expr>) -> R<Expr> {
        if m.is_list() {
            let mut out = Vec::new();
            for x in m.args() {
                out.push(go(k, x, f)?);
            }
            return Ok(Expr::list(out));
        }
        f(k, m)
    }
    go(k, m, &f)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// exact rationals
    Q,
    /// machine reals
    F,
    /// machine complexes
    C,
    /// anything else
    E,
}

fn is_machine(e: &Expr) -> bool {
    match e {
        Expr::Real(_) => true,
        Expr::Complex(c) => matches!(c.0, Expr::Real(_)),
        _ => false,
    }
}

pub fn kind(m: &Mat) -> Kind {
    let all = m.iter().flatten();
    if all.clone().all(|x| matches!(x, Expr::Int(_) | Expr::Rat(_))) {
        return Kind::Q;
    }
    if all.clone().any(is_machine) && all.clone().all(|x| x.is_numeric_atom() || crate::builtins::arith::constant_value(x).is_some() || !has_symbol(x)) {
        if all.clone().any(|x| matches!(x, Expr::Complex(_)) || x.contains_sym("I")) {
            return Kind::C;
        }
        return Kind::F;
    }
    Kind::E
}

fn has_symbol(e: &Expr) -> bool {
    match e {
        Expr::Sym(_) => crate::builtins::arith::constant_value(e).is_none(),
        Expr::Fn(n) => n.args.iter().any(has_symbol),
        _ => false,
    }
}

pub fn to_q(m: &Mat) -> Option<Vec<Vec<RBig>>> {
    m.iter().map(|r| r.iter().map(num::to_rat).collect()).collect()
}

/// Machine complex entries (and whether they are all real).
pub fn to_c(k: &mut Kernel, m: &Mat) -> R<(Vec<Vec<C>>, bool)> {
    let mut out = Vec::new();
    let mut real = true;
    for r in m {
        let mut row = Vec::new();
        for x in r {
            let v = if x.is_numeric_atom() { x.clone() } else { crate::builtins::arith::to_numeric(k, x)? };
            let (re, im) = num::to_c64(&v).unwrap_or((f64::NAN, 0.0));
            if im != 0.0 {
                real = false;
            }
            row.push(C::new(re, im));
        }
        out.push(row);
    }
    Ok((out, real))
}

fn tolerance(m: &[Vec<C>]) -> f64 {
    let s = m.iter().flatten().map(|z| z.abs()).fold(0.0, f64::max);
    let n = m.len().max(m.first().map_or(0, |r| r.len())) as f64;
    1e-13 * n * s.max(1e-300)
}

/// Run a generic computation in the field that suits the matrix.
macro_rules! in_field {
    ($k:expr, $m:expr, |$f:ident, $mm:ident| $body:expr) => {{
        let m: &Mat = $m;
        match kind(m) {
            Kind::Q => {
                let mut $f = Q;
                let $mm: Vec<Vec<RBig>> = to_q(m).unwrap();
                $body
            }
            Kind::F => {
                let (cm, _) = to_c($k, m)?;
                let mut $f = F64 { tol: tolerance(&cm) };
                let $mm: Vec<Vec<f64>> = cm.iter().map(|r| r.iter().map(|z| z.re).collect()).collect();
                $body
            }
            Kind::C => {
                let (cm, _) = to_c($k, m)?;
                let mut $f = C64 { tol: tolerance(&cm) };
                let $mm: Vec<Vec<C>> = cm;
                $body
            }
            Kind::E => {
                let mut $f = Ex { k: $k };
                let $mm: Vec<Vec<Expr>> = m.clone();
                $body
            }
        }
    }};
}

fn out_matrix<F: Field>(f: &mut F, m: &[Vec<F::T>]) -> R<Expr> {
    let mut rows = Vec::new();
    for r in m {
        let mut row = Vec::new();
        for x in r {
            row.push(f.to_expr(x)?);
        }
        rows.push(Expr::list(row));
    }
    Ok(Expr::list(rows))
}

fn out_vector<F: Field>(f: &mut F, v: &[F::T]) -> R<Expr> {
    let mut row = Vec::new();
    for x in v {
        row.push(f.to_expr(x)?);
    }
    Ok(Expr::list(row))
}

fn square(k: &mut Kernel, name: &str, e: &Expr, pos: usize) -> Option<Mat> {
    let a = e.args().get(pos - 1)?;
    match matrix(a) {
        Some(m) if m.len() == m[0].len() => Some(m),
        _ => {
            k.message(name, "matsq", &format!("Argument {} at position {} is not a non-empty square matrix.", crate::format::standard(a), pos));
            None
        }
    }
}

fn rect(k: &mut Kernel, name: &str, e: &Expr, pos: usize) -> Option<Mat> {
    let a = e.args().get(pos - 1)?;
    match matrix(a) {
        Some(m) => Some(m),
        None => {
            k.message(name, "matrix", &format!("Argument {} at position {} is not a non-empty rectangular matrix.", crate::format::standard(a), pos));
            None
        }
    }
}

/// Dimensions of a nested list, as far as it is rectangular.
pub fn dimensions(e: &Expr) -> Vec<usize> {
    let mut dims = Vec::new();
    let mut level: Vec<&Expr> = vec![e];
    loop {
        let h = level[0].head();
        if level[0].is_atom() || level.iter().any(|x| x.is_atom() || x.head() != h) {
            break;
        }
        let len = level[0].args().len();
        if level.iter().any(|x| x.args().len() != len) {
            break;
        }
        dims.push(len);
        if len == 0 {
            break;
        }
        level = level.iter().flat_map(|x| x.args().iter()).collect();
    }
    dims
}

fn int_arg(e: &Expr) -> Option<i64> {
    e.as_i64()
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    let r = match name {
        "IdentityMatrix" | "DiagonalMatrix" | "Diagonal" | "Tr" | "Dimensions" | "ArrayDepth" | "UnitVector" | "HilbertMatrix" | "ConjugateTranspose"
        | "Cross" | "KroneckerProduct" | "UpperTriangularize" | "LowerTriangularize" | "SquareMatrixQ" | "SymmetricMatrixQ" | "HermitianMatrixQ" => {
            construct(k, name, e)
        }
        "Det" | "Inverse" | "LinearSolve" | "RowReduce" | "MatrixRank" | "NullSpace" | "MatrixPower" | "CharacteristicPolynomial" | "PseudoInverse"
        | "LeastSquares" => solve_like(k, name, e),
        "Eigenvalues" | "Eigenvectors" | "Eigensystem" | "MatrixExp" => eig_like(k, name, e),
        "Norm" | "Normalize" | "Projection" | "Orthogonalize" | "SingularValueList" | "SingularValueDecomposition" | "QRDecomposition"
        | "CholeskyDecomposition" | "PositiveDefiniteMatrixQ" => metric(k, name, e),
        _ => return None,
    };
    Some(r)
}

// ---------------------------------------------------------------------------
// Construction and structure
// ---------------------------------------------------------------------------

fn construct(k: &mut Kernel, name: &str, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    match name {
        "IdentityMatrix" if a.len() == 1 => match int_arg(&a[0]) {
            Some(n) if (1..=10_000).contains(&n) => Ok(Some(identity_expr(n as usize))),
            _ => Ok(None),
        },
        "DiagonalMatrix" if !a.is_empty() && a[0].is_list() => {
            let d = a[0].args();
            let off = if a.len() == 2 { int_arg(&a[1]).unwrap_or(0) } else { 0 };
            let n = d.len().saturating_add(off.unsigned_abs() as usize);
            if crate::builtins::too_many(k, "DiagonalMatrix", &[n as i64, n as i64]) {
                return Ok(None);
            }
            let rows = (0..n)
                .map(|i| {
                    Expr::list((0..n).map(|j| {
                        let (i, j) = (i as i64, j as i64);
                        if j - i == off {
                            let t = if off >= 0 { i } else { j };
                            d.get(t as usize).cloned().unwrap_or(Expr::int(0))
                        } else {
                            Expr::int(0)
                        }
                    }).collect())
                })
                .collect();
            Ok(Some(Expr::list(rows)))
        }
        "Diagonal" if !a.is_empty() => {
            let m = match matrix(&a[0]) {
                Some(m) => m,
                None => return Ok(None),
            };
            let off = if a.len() == 2 { int_arg(&a[1]).unwrap_or(0) } else { 0 };
            let mut out = Vec::new();
            for i in 0..m.len() as i64 {
                let j = i + off;
                if j >= 0 && (j as usize) < m[0].len() {
                    out.push(m[i as usize][j as usize].clone());
                }
            }
            Ok(Some(Expr::list(out)))
        }
        "Tr" if a.len() == 1 => {
            if let Some(m) = matrix(&a[0]) {
                let d: Vec<Expr> = (0..m.len().min(m[0].len())).map(|i| m[i][i].clone()).collect();
                return Ok(Some(c("Plus", d)));
            }
            if let Some(v) = vector(&a[0]) {
                return Ok(Some(c("Plus", v)));
            }
            Ok(None)
        }
        "Dimensions" if a.len() == 1 => Ok(Some(Expr::list(dimensions(&a[0]).into_iter().map(|d| Expr::int(d as i64)).collect()))),
        "ArrayDepth" if a.len() == 1 => Ok(Some(Expr::int(dimensions(&a[0]).len() as i64))),
        "UnitVector" if !a.is_empty() => {
            let (n, j) = if a.len() == 2 { (int_arg(&a[0]), int_arg(&a[1])) } else { (Some(2), int_arg(&a[0])) };
            match (n, j) {
                (Some(n), Some(_)) if crate::builtins::too_many(k, "UnitVector", &[n]) => Ok(None),
                (Some(n), Some(j)) if n >= 1 && j >= 1 && j <= n => Ok(Some(Expr::list((1..=n).map(|i| Expr::int((i == j) as i64)).collect()))),
                _ => Ok(None),
            }
        }
        "HilbertMatrix" if a.len() == 1 => match int_arg(&a[0]) {
            Some(n) if (1..=1000).contains(&n) => Ok(Some(Expr::list(
                (1..=n).map(|i| Expr::list((1..=n).map(|j| num::rat(num::ib(1), num::ib(i + j - 1))).collect())).collect(),
            ))),
            _ => Ok(None),
        },
        "ConjugateTranspose" if a.len() == 1 => {
            if matrix(&a[0]).is_none() {
                return Ok(None);
            }
            Ok(Some(c("Conjugate", vec![c("Transpose", vec![a[0].clone()])])))
        }
        "Cross" => {
            if a.len() == 1 {
                if let Some(v) = vector(&a[0]) {
                    if v.len() == 2 {
                        return Ok(Some(Expr::list(vec![c("Times", vec![Expr::int(-1), v[1].clone()]), v[0].clone()])));
                    }
                }
                return Ok(None);
            }
            if a.len() != 2 {
                return Ok(None);
            }
            match (vector(&a[0]), vector(&a[1])) {
                (Some(u), Some(v)) if u.len() == 3 && v.len() == 3 => {
                    let t = |i: usize, j: usize| c("Plus", vec![c("Times", vec![u[i].clone(), v[j].clone()]), c("Times", vec![Expr::int(-1), u[j].clone(), v[i].clone()])]);
                    Ok(Some(Expr::list(vec![t(1, 2), t(2, 0), t(0, 1)])))
                }
                _ => Ok(None),
            }
        }
        "KroneckerProduct" if a.len() >= 2 => {
            let mut acc = match matrix(&a[0]).or_else(|| vector(&a[0]).map(|v| vec![v])) {
                Some(m) => m,
                None => return Ok(None),
            };
            let all_vectors = a.iter().all(|x| vector(x).is_some());
            for x in &a[1..] {
                let b = match matrix(x).or_else(|| vector(x).map(|v| vec![v])) {
                    Some(m) => m,
                    None => return Ok(None),
                };
                let mut out = Vec::new();
                for ra in &acc {
                    for rb in &b {
                        let mut row = Vec::new();
                        for xa in ra {
                            for xb in rb {
                                row.push(c("Times", vec![xa.clone(), xb.clone()]));
                            }
                        }
                        out.push(row);
                    }
                }
                acc = out;
            }
            if all_vectors {
                // the Kronecker product of vectors is their outer product
                let u = vector(&a[0]).unwrap();
                let v = vector(&a[1]).unwrap();
                if a.len() == 2 {
                    return Ok(Some(Expr::list(u.iter().map(|x| Expr::list(v.iter().map(|y| c("Times", vec![x.clone(), y.clone()])).collect())).collect())));
                }
            }
            Ok(Some(to_expr_matrix(&acc)))
        }
        "UpperTriangularize" | "LowerTriangularize" if !a.is_empty() => {
            let m = match matrix(&a[0]) {
                Some(m) => m,
                None => return Ok(None),
            };
            let off = if a.len() == 2 { int_arg(&a[1]).unwrap_or(0) } else { 0 };
            let up = name == "UpperTriangularize";
            let out: Mat = m
                .iter()
                .enumerate()
                .map(|(i, r)| r.iter().enumerate().map(|(j, x)| {
                    let d = j as i64 - i as i64;
                    let keep = if up { d >= off } else { d <= off };
                    if keep { x.clone() } else { Expr::int(0) }
                }).collect())
                .collect();
            Ok(Some(to_expr_matrix(&out)))
        }
        "SquareMatrixQ" if a.len() == 1 => Ok(Some(Expr::boolean(matches!(matrix(&a[0]), Some(m) if m.len() == m[0].len())))),
        "SymmetricMatrixQ" | "HermitianMatrixQ" if a.len() == 1 => {
            let m = match matrix(&a[0]) {
                Some(m) if m.len() == m[0].len() => m,
                _ => return Ok(Some(Expr::fals())),
            };
            let n = m.len();
            for i in 0..n {
                for j in i..n {
                    let other = if name == "HermitianMatrixQ" { k.eval(&c("Conjugate", vec![m[j][i].clone()]))? } else { m[j][i].clone() };
                    let d = k.eval(&c("Plus", vec![m[i][j].clone(), c("Times", vec![Expr::int(-1), other])]))?;
                    let mut f = Ex { k };
                    if !f.zero_test(&d)? {
                        return Ok(Some(Expr::fals()));
                    }
                }
            }
            Ok(Some(Expr::tru()))
        }
        _ => Ok(None),
    }
}

// ---------------------------------------------------------------------------
// Determinants, inverses, systems
// ---------------------------------------------------------------------------

fn solve_like(k: &mut Kernel, name: &str, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    match name {
        "Det" => {
            if a.len() != 1 {
                return Ok(None);
            }
            let m = match square(k, "Det", e, 1) {
                Some(m) => m,
                None => return Ok(None),
            };
            if kind(&m) == Kind::E {
                return Ok(Some(eigen::det_expr(k, &m)?));
            }
            in_field!(k, &m, |f, mm| {
                let d = gauss::det(&mut f, mm)?;
                Ok(Some(f.to_expr(&d)?))
            })
        }
        "Inverse" => {
            if a.len() != 1 {
                return Ok(None);
            }
            let m = match square(k, "Inverse", e, 1) {
                Some(m) => m,
                None => return Ok(None),
            };
            let r = in_field!(k, &m, |f, mm| {
                match gauss::inverse(&mut f, mm)? {
                    Some(inv) => Some(out_matrix(&mut f, &inv)?),
                    None => None,
                }
            });
            match r {
                Some(x) => Ok(Some(x)),
                None => {
                    k.message("Inverse", "sing", &format!("Matrix {} is singular.", crate::format::standard(&a[0])));
                    Ok(None)
                }
            }
        }
        "LinearSolve" => {
            if a.len() != 2 {
                return Ok(None);
            }
            let m = match rect(k, "LinearSolve", e, 1) {
                Some(m) => m,
                None => return Ok(None),
            };
            let (b, is_vec) = match (vector(&a[1]), matrix(&a[1])) {
                (Some(v), _) => (v.into_iter().map(|x| vec![x]).collect::<Mat>(), true),
                (None, Some(bm)) => (bm, false),
                _ => return Ok(None),
            };
            if b.len() != m.len() {
                k.message("LinearSolve", "lslc", "Coefficient matrix and target vector or matrix do not have the same dimensions.");
                return Ok(None);
            }
            // compute with b's entries too, so the number system covers both
            let w = m[0].len();
            let joined: Mat = m.iter().zip(&b).map(|(r, br)| r.iter().chain(br).cloned().collect()).collect();
            let r = in_field!(k, &joined, |f, mm| {
                let (am, bm): (Vec<_>, Vec<_>) = mm.into_iter().map(|row| (row[..w].to_vec(), row[w..].to_vec())).unzip();
                match gauss::solve(&mut f, am, bm)? {
                    Some(x) => Some(out_matrix(&mut f, &x)?),
                    None => None,
                }
            });
            match r {
                Some(x) => {
                    if is_vec {
                        Ok(Some(Expr::list(x.args().iter().map(|r| r.args()[0].clone()).collect())))
                    } else {
                        Ok(Some(x))
                    }
                }
                None => {
                    k.message("LinearSolve", "nosol", "Linear equation encountered that has no solution.");
                    Ok(None)
                }
            }
        }
        "RowReduce" => {
            if a.len() != 1 {
                return Ok(None);
            }
            let m = match rect(k, "RowReduce", e, 1) {
                Some(m) => m,
                None => return Ok(None),
            };
            let w = m[0].len();
            in_field!(k, &m, |f, mm| {
                let r = gauss::rref(&mut f, mm, w)?;
                Ok(Some(out_matrix(&mut f, &r.m)?))
            })
        }
        "MatrixRank" => {
            if a.len() != 1 {
                return Ok(None);
            }
            let m = match rect(k, "MatrixRank", e, 1) {
                Some(m) => m,
                None => return Ok(None),
            };
            if kind(&m) == Kind::F {
                let (cm, _) = to_c(k, &m)?;
                let fm: Vec<Vec<f64>> = cm.iter().map(|r| r.iter().map(|z| z.re).collect()).collect();
                let (_, s, _) = numeric::svd(&fm);
                let tol = s.first().copied().unwrap_or(0.0) * 1e-12 * (m.len().max(m[0].len()) as f64);
                return Ok(Some(Expr::int(s.iter().filter(|&&x| x > tol).count() as i64)));
            }
            in_field!(k, &m, |f, mm| Ok(Some(Expr::int(gauss::rank(&mut f, mm)? as i64))))
        }
        "NullSpace" => {
            if a.len() != 1 {
                return Ok(None);
            }
            let m = match rect(k, "NullSpace", e, 1) {
                Some(m) => m,
                None => return Ok(None),
            };
            if kind(&m) == Kind::F {
                // orthonormal basis from the singular value decomposition
                let (cm, _) = to_c(k, &m)?;
                let fm: Vec<Vec<f64>> = cm.iter().map(|r| r.iter().map(|z| z.re).collect()).collect();
                let (_, s, v) = numeric::svd(&fm);
                let n = m[0].len();
                let tol = s.first().copied().unwrap_or(0.0) * 1e-12 * (m.len().max(n) as f64);
                let rank = s.iter().filter(|&&x| x > tol).count();
                let mut out = Vec::new();
                for j in (rank..n).rev() {
                    let col: Vec<C> = (0..n).map(|i| C::new(v[i][j], 0.0)).collect();
                    let col = numeric::normalize_phase(col);
                    out.push(Expr::list(col.iter().map(|z| Expr::Real(z.re)).collect()));
                }
                return Ok(Some(Expr::list(out)));
            }
            in_field!(k, &m, |f, mm| {
                let ns = gauss::nullspace(&mut f, mm)?;
                let mut out = Vec::new();
                for v in &ns {
                    out.push(out_vector(&mut f, v)?);
                }
                Ok(Some(Expr::list(out)))
            })
        }
        "MatrixPower" => {
            if a.len() != 2 {
                return Ok(None);
            }
            let m = match square(k, "MatrixPower", e, 1) {
                Some(m) => m,
                None => return Ok(None),
            };
            let p = match int_arg(&a[1]) {
                Some(p) => p,
                None => return Ok(None),
            };
            let n = m.len();
            let base = if p < 0 {
                let inv = k.eval(&c("Inverse", vec![a[0].clone()]))?;
                match matrix(&inv) {
                    Some(m) => m,
                    None => return Ok(None),
                }
            } else {
                m
            };
            let symbolic = kind(&base) == Kind::E;
            let r = in_field!(k, &base, |f, mm| {
                let mut result = gauss::identity(&f, n);
                let mut b = mm;
                let mut e2 = p.unsigned_abs();
                while e2 > 0 {
                    if e2 & 1 == 1 {
                        result = gauss::matmul(&mut f, &result, &b)?;
                    }
                    e2 >>= 1;
                    if e2 > 0 {
                        b = gauss::matmul(&mut f, &b, &b)?;
                    }
                }
                out_matrix(&mut f, &result)?
            });
            if symbolic {
                return Ok(Some(map_entries(k, &r, crate::builtins::algebra::expand)?));
            }
            Ok(Some(r))
        }
        "CharacteristicPolynomial" => {
            if a.len() != 2 {
                return Ok(None);
            }
            let m = match square(k, "CharacteristicPolynomial", e, 1) {
                Some(m) => m,
                None => return Ok(None),
            };
            Ok(Some(eigen::characteristic(k, &m, &a[1])?))
        }
        "PseudoInverse" | "LeastSquares" => {
            let want = if name == "PseudoInverse" { 1 } else { 2 };
            if a.len() != want {
                return Ok(None);
            }
            let m = match rect(k, name, e, 1) {
                Some(m) => m,
                None => return Ok(None),
            };
            let pinv = match kind(&m) {
                Kind::F => {
                    let (cm, _) = to_c(k, &m)?;
                    let fm: Vec<Vec<f64>> = cm.iter().map(|r| r.iter().map(|z| z.re).collect()).collect();
                    let (u, s, v) = numeric::svd(&fm);
                    let (rows, cols) = (m.len(), m[0].len());
                    let tol = s.first().copied().unwrap_or(0.0) * 1e-12 * (rows.max(cols) as f64);
                    let mut out = vec![vec![0.0; rows]; cols];
                    for (t, &sig) in s.iter().enumerate() {
                        if sig <= tol {
                            continue;
                        }
                        for i in 0..cols {
                            for j in 0..rows {
                                out[i][j] += v[i][t] * u[j][t] / sig;
                            }
                        }
                    }
                    Expr::list(out.into_iter().map(|r| Expr::list(r.into_iter().map(Expr::Real).collect())).collect())
                }
                Kind::C => return Ok(None),
                _ => {
                    // full-rank factorization m = C F (C: the pivot columns, F: the
                    // nonzero rows of RowReduce[m]); then m+ = F* (F F*)^-1 (C* C)^-1 C*
                    let me = to_expr_matrix(&m);
                    let rr = k.eval(&c("RowReduce", vec![me.clone()]))?;
                    let rrm = match matrix(&rr) {
                        Some(x) => x,
                        None => return Ok(None),
                    };
                    let mut piv = Vec::new();
                    let mut frows = Vec::new();
                    for row in &rrm {
                        if let Some(j) = row.iter().position(|x| !num::is_exact_zero(x)) {
                            piv.push(j);
                            frows.push(Expr::list(row.clone()));
                        }
                    }
                    if piv.is_empty() {
                        return Ok(Some(Expr::list(vec![Expr::list(vec![Expr::int(0); m.len()]); m[0].len()])));
                    }
                    let cm = Expr::list(m.iter().map(|r| Expr::list(piv.iter().map(|&j| r[j].clone()).collect())).collect());
                    let fm = Expr::list(frows);
                    let ct = c("ConjugateTranspose", vec![cm.clone()]);
                    let ft = c("ConjugateTranspose", vec![fm.clone()]);
                    let r = k.eval(&c("Dot", vec![ft.clone(), c("Inverse", vec![c("Dot", vec![fm, ft])]), c("Inverse", vec![c("Dot", vec![ct.clone(), cm])]), ct]))?;
                    map_entries(k, &r, crate::algebra::solve::tidy)?
                }
            };
            if name == "PseudoInverse" {
                Ok(Some(pinv))
            } else {
                Ok(Some(k.eval(&c("Dot", vec![pinv, a[1].clone()]))?))
            }
        }
        _ => Ok(None),
    }
}

// ---------------------------------------------------------------------------
// Eigensystems
// ---------------------------------------------------------------------------

fn eig_like(k: &mut Kernel, name: &str, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.is_empty() || a.len() > 2 {
        return Ok(None);
    }
    let m = match square(k, name, e, 1) {
        Some(m) => m,
        None => return Ok(None),
    };
    if name == "MatrixExp" {
        if a.len() != 1 {
            return Ok(None);
        }
        return match kind(&m) {
            Kind::F | Kind::C => Ok(Some(eigen::numeric_exp(k, &m)?)),
            _ => eigen::matrix_exp_exact(k, &m),
        };
    }
    let vectors = name != "Eigenvalues";
    let (mut vals, mut vecs) = match eigen::eigensystem(k, &m, vectors)? {
        Some(v) => v,
        None => return Ok(None),
    };
    // Eigenvalues[m, k]: the k largest (or, for negative k, smallest)
    if a.len() == 2 {
        let t = match int_arg(&a[1]) {
            Some(t) => t,
            None => return Ok(None),
        };
        let n = vals.len() as i64;
        let (from, to) = if t >= 0 { (0, t.min(n)) } else { ((n + t).max(0), n) };
        vals = vals[from as usize..to as usize].to_vec();
        if vectors {
            vecs = vecs[from as usize..to as usize].to_vec();
        }
    }
    Ok(Some(match name {
        "Eigenvalues" => Expr::list(vals),
        "Eigenvectors" => Expr::list(vecs),
        _ => Expr::list(vec![Expr::list(vals), Expr::list(vecs)]),
    }))
}

// ---------------------------------------------------------------------------
// Norms, orthogonality, decompositions
// ---------------------------------------------------------------------------

fn abs_pow(x: &Expr, p: Expr) -> Expr {
    c("Power", vec![c("Abs", vec![x.clone()]), p])
}

fn metric(k: &mut Kernel, name: &str, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    match name {
        "Norm" => {
            if a.is_empty() || a.len() > 2 {
                return Ok(None);
            }
            let p = a.get(1).cloned();
            if let Some(v) = vector(&a[0]) {
                return Ok(Some(match &p {
                    None => c("Sqrt", vec![c("Plus", v.iter().map(|x| abs_pow(x, Expr::int(2))).collect())]),
                    Some(q) if q.is_sym("Infinity") => c("Max", v.iter().map(|x| c("Abs", vec![x.clone()])).collect()),
                    Some(q) if q.as_i64() == Some(1) => c("Plus", v.iter().map(|x| c("Abs", vec![x.clone()])).collect()),
                    Some(q) => c("Power", vec![c("Plus", v.iter().map(|x| abs_pow(x, q.clone())).collect()), c("Power", vec![q.clone(), Expr::int(-1)])]),
                }));
            }
            let m = match matrix(&a[0]) {
                Some(m) => m,
                None => return Ok(None),
            };
            match &p {
                Some(q) if q.as_str() == Some("Frobenius") => Ok(Some(c("Sqrt", vec![c("Plus", m.iter().flatten().map(|x| abs_pow(x, Expr::int(2))).collect())]))),
                Some(q) if q.as_i64() == Some(1) => {
                    let cols = (0..m[0].len()).map(|j| c("Plus", m.iter().map(|r| c("Abs", vec![r[j].clone()])).collect())).collect();
                    Ok(Some(c("Max", cols)))
                }
                Some(q) if q.is_sym("Infinity") => {
                    let rows = m.iter().map(|r| c("Plus", r.iter().map(|x| c("Abs", vec![x.clone()])).collect())).collect();
                    Ok(Some(c("Max", rows)))
                }
                None => {
                    // the largest singular value
                    if matches!(kind(&m), Kind::F) {
                        let (cm, _) = to_c(k, &m)?;
                        let fm: Vec<Vec<f64>> = cm.iter().map(|r| r.iter().map(|z| z.re).collect()).collect();
                        let (_, s, _) = numeric::svd(&fm);
                        return Ok(Some(Expr::Real(s.first().copied().unwrap_or(0.0))));
                    }
                    let sv = k.eval(&c("SingularValueList", vec![a[0].clone()]))?;
                    if sv.is_list() {
                        return Ok(Some(sv.args().first().cloned().unwrap_or(Expr::int(0))));
                    }
                    Ok(None)
                }
                _ => Ok(None),
            }
        }
        "Normalize" if a.len() == 1 => {
            let v = match vector(&a[0]) {
                Some(v) => v,
                None => return Ok(None),
            };
            let n = k.eval(&c("Norm", vec![a[0].clone()]))?;
            let mut f = Ex { k };
            if f.zero_test(&n)? {
                return Ok(Some(a[0].clone()));
            }
            let k = f.k;
            let r = k.eval(&Expr::list(v.iter().map(|x| c("Times", vec![x.clone(), c("Power", vec![n.clone(), Expr::int(-1)])])).collect()))?;
            Ok(Some(map_entries(k, &r, crate::builtins::algebra::simplify)?))
        }
        "Projection" if a.len() == 2 => {
            let (u, v) = match (vector(&a[0]), vector(&a[1])) {
                (Some(u), Some(v)) if u.len() == v.len() => (u, v),
                _ => return Ok(None),
            };
            let dot = |x: &[Expr], y: &[Expr]| c("Plus", x.iter().zip(y).map(|(p, q)| c("Times", vec![p.clone(), c("Conjugate", vec![q.clone()])])).collect());
            let f = c("Times", vec![dot(&u, &v), c("Power", vec![dot(&v, &v), Expr::int(-1)])]);
            let r = k.eval(&Expr::list(v.iter().map(|x| c("Times", vec![f.clone(), x.clone()])).collect()))?;
            Ok(Some(map_entries(k, &r, crate::algebra::solve::tidy)?))
        }
        "Orthogonalize" if a.len() == 1 => {
            let vs: Vec<Vec<Expr>> = match a[0].args().iter().map(vector).collect::<Option<Vec<_>>>() {
                Some(v) if !v.is_empty() && v.iter().all(|x| x.len() == v[0].len()) => v,
                _ => return Ok(None),
            };
            // Gram-Schmidt on the unnormalized vectors w_j, projecting with
            // (v . w_j*) / (w_j . w_j*): the same result as projecting on the
            // normalized vectors, without nesting square roots into every later
            // vector (which made symbolic input swell until it never finished)
            // Simplify keeps exact numeric answers tidy, but on symbolic entries the
            // expressions are large and Simplify dominates the time; Mathematica
            // leaves symbolic results unsimplified too
            let symbolic = vs.iter().flatten().any(|x| !crate::builtins::arith::numeric_q(k, x));
            let tidy = |k: &mut Kernel, t: &Expr| -> R<Expr> { if symbolic { Ok(t.clone()) } else { crate::builtins::algebra::simplify(k, t) } };
            let mut basis: Vec<(Vec<Expr>, Expr)> = Vec::new();
            let mut out = Vec::new();
            let dot = |k: &mut Kernel, x: &[Expr], y: &[Expr]| -> R<Expr> {
                k.eval(&c("Plus", x.iter().zip(y).map(|(x, y)| c("Times", vec![x.clone(), c("Conjugate", vec![y.clone()])])).collect()))
            };
            for v in vs {
                let mut w = v.clone();
                for (b, bb) in &basis {
                    let d = dot(k, &w, b)?;
                    let d = k.eval(&c("Times", vec![d, c("Power", vec![bb.clone(), Expr::int(-1)])]))?;
                    let mut nw = Vec::new();
                    for (x, y) in w.iter().zip(b) {
                        let t = k.eval(&c("Plus", vec![x.clone(), c("Times", vec![Expr::int(-1), d.clone(), y.clone()])]))?;
                        nw.push(tidy(k, &t)?);
                    }
                    w = nw;
                }
                let nrm = k.eval(&c("Norm", vec![Expr::list(w.clone())]))?;
                let nrm = tidy(k, &nrm)?;
                let mut f = Ex { k };
                let zero = f.zero_test(&nrm)?;
                let k2 = f.k;
                if zero {
                    out.push(Expr::list(vec![Expr::int(0); w.len()]));
                    continue;
                }
                let mut u = Vec::new();
                for x in &w {
                    let t = k2.eval(&c("Times", vec![x.clone(), c("Power", vec![nrm.clone(), Expr::int(-1)])]))?;
                    u.push(tidy(k2, &t)?);
                }
                out.push(Expr::list(u));
                let ww = dot(k2, &w, &w)?;
                let ww = tidy(k2, &ww)?;
                basis.push((w, ww));
            }
            Ok(Some(Expr::list(out)))
        }
        "SingularValueList" | "SingularValueDecomposition" if a.len() == 1 => {
            let m = match rect(k, name, e, 1) {
                Some(m) => m,
                None => return Ok(None),
            };
            let kd = kind(&m);
            if name == "SingularValueList" && kd != Kind::F && kd != Kind::C {
                // exact: square roots of the nonzero eigenvalues of m* m
                let me = to_expr_matrix(&m);
                let small = if m.len() <= m[0].len() { c("Dot", vec![me.clone(), c("ConjugateTranspose", vec![me])]) } else { c("Dot", vec![c("ConjugateTranspose", vec![me.clone()]), me]) };
                let ev = k.eval(&c("Eigenvalues", vec![small]))?;
                if !ev.is_list() {
                    return Ok(None);
                }
                let mut out = Vec::new();
                for v in ev.args() {
                    let mut f = Ex { k };
                    if f.zero_test(v)? {
                        continue;
                    }
                    let k = f.k;
                    let s = k.eval(&c("Sqrt", vec![v.clone()]))?;
                    out.push(crate::algebra::solve::tidy(k, &s)?);
                }
                return Ok(Some(Expr::list(out)));
            }
            if kd == Kind::C {
                return Ok(None);
            }
            let (cm, _) = to_c(k, &m)?;
            let fm: Vec<Vec<f64>> = cm.iter().map(|r| r.iter().map(|z| z.re).collect()).collect();
            let (u, s, v) = numeric::svd(&fm);
            let tol = s.first().copied().unwrap_or(0.0) * 1e-12 * (m.len().max(m[0].len()) as f64);
            if name == "SingularValueList" {
                return Ok(Some(Expr::list(s.iter().filter(|&&x| x > tol).map(|&x| Expr::Real(x)).collect())));
            }
            let (rows, cols) = (m.len(), m[0].len());
            let mf = |x: &Vec<Vec<f64>>| Expr::list(x.iter().map(|r| Expr::list(r.iter().map(|&y| Expr::Real(y)).collect())).collect());
            let w: Vec<Vec<f64>> = (0..rows).map(|i| (0..cols).map(|j| if i == j && i < s.len() { s[i] } else { 0.0 }).collect()).collect();
            Ok(Some(Expr::list(vec![mf(&u), mf(&w), mf(&v)])))
        }
        "QRDecomposition" if a.len() == 1 => {
            let m = match rect(k, name, e, 1) {
                Some(m) => m,
                None => return Ok(None),
            };
            // Gram–Schmidt on the columns; q has orthonormal rows, m = q* r
            let numeric = matches!(kind(&m), Kind::F | Kind::C);
            let cols: Vec<Vec<Expr>> = (0..m[0].len()).map(|j| m.iter().map(|r| r[j].clone()).collect()).collect();
            if numeric {
                let (cm, real) = to_c(k, &m)?;
                let (rows, ncols) = (cm.len(), cm[0].len());
                let mut q: Vec<Vec<C>> = Vec::new();
                for j in 0..ncols {
                    let mut w: Vec<C> = (0..rows).map(|i| cm[i][j]).collect();
                    for _ in 0..2 {
                        for b in &q {
                            let d = b.iter().zip(&w).fold(C::ZERO, |s, (x, y)| s.add(x.conj().mul(*y)));
                            for (wi, bi) in w.iter_mut().zip(b) {
                                *wi = wi.sub(bi.mul(d));
                            }
                        }
                    }
                    let nrm = w.iter().map(|z| z.norm2()).sum::<f64>().sqrt();
                    let scale = (0..rows).map(|i| cm[i][j].abs()).fold(0.0, f64::max);
                    if nrm > 1e-12 * scale.max(1e-300) && q.len() < rows {
                        q.push(w.iter().map(|z| z.scale(1.0 / nrm)).collect());
                    }
                }
                let r: Vec<Vec<C>> = q.iter().map(|b| (0..ncols).map(|j| b.iter().zip(0..rows).fold(C::ZERO, |s, (x, i)| s.add(x.conj().mul(cm[i][j])))).collect()).collect();
                let out = |x: &Vec<Vec<C>>| Expr::list(x.iter().map(|row| Expr::list(row.iter().map(|z| if real { Expr::Real(z.re) } else { z.to_expr() }).collect())).collect());
                return Ok(Some(Expr::list(vec![out(&q), out(&r)])));
            }
            let qrows = k.eval(&c("Orthogonalize", vec![Expr::list(cols.into_iter().map(Expr::list).collect())]))?;
            if !qrows.is_list() {
                return Ok(None);
            }
            let q: Vec<Expr> = qrows.args().iter().filter(|v| !v.args().iter().all(num::is_exact_zero)).cloned().collect();
            let qm = Expr::list(q);
            let r = k.eval(&c("Dot", vec![c("Conjugate", vec![qm.clone()]), to_expr_matrix(&m)]))?;
            let r = map_entries(k, &r, crate::builtins::algebra::simplify)?;
            Ok(Some(Expr::list(vec![qm, r])))
        }
        "CholeskyDecomposition" if a.len() == 1 => {
            let m = match square(k, name, e, 1) {
                Some(m) => m,
                None => return Ok(None),
            };
            let n = m.len();
            if matches!(kind(&m), Kind::F | Kind::C) {
                let (cm, real) = to_c(k, &m)?;
                return Ok(match numeric::cholesky(&cm) {
                    Some(r) => Some(Expr::list(r.iter().map(|row| Expr::list(row.iter().map(|z| if real { Expr::Real(z.re) } else { z.to_expr() }).collect())).collect())),
                    None => {
                        k.message("CholeskyDecomposition", "posdef", &format!("The matrix {} is not sufficiently positive definite.", crate::format::standard(&a[0])));
                        None
                    }
                });
            }
            // exact: r[i][i] = Sqrt[m[i][i] - Σ |r[k][i]|^2], r[i][j] = (m[i][j] - Σ conj(r[k][i]) r[k][j]) / r[i][i]
            let mut r = vec![vec![Expr::int(0); n]; n];
            for i in 0..n {
                let mut s = vec![m[i][i].clone()];
                for t in 0..i {
                    s.push(c("Times", vec![Expr::int(-1), c("Conjugate", vec![r[t][i].clone()]), r[t][i].clone()]));
                }
                let d = k.eval(&c("Plus", s))?;
                let d = crate::builtins::algebra::simplify(k, &d)?;
                let dv = crate::builtins::arith::nvalue(k, &d)?;
                if dv.is_some_and(|v| v <= 0.0) {
                    k.message("CholeskyDecomposition", "posdef", &format!("The matrix {} is not sufficiently positive definite.", crate::format::standard(&a[0])));
                    return Ok(None);
                }
                let rii = k.eval(&c("Sqrt", vec![d]))?;
                r[i][i] = rii.clone();
                for j in i + 1..n {
                    let mut s = vec![m[i][j].clone()];
                    for t in 0..i {
                        s.push(c("Times", vec![Expr::int(-1), c("Conjugate", vec![r[t][i].clone()]), r[t][j].clone()]));
                    }
                    let v = k.eval(&c("Times", vec![c("Plus", s), c("Power", vec![rii.clone(), Expr::int(-1)])]))?;
                    r[i][j] = crate::builtins::algebra::simplify(k, &v)?;
                }
            }
            Ok(Some(to_expr_matrix(&r)))
        }
        "PositiveDefiniteMatrixQ" if a.len() == 1 => {
            let m = match matrix(&a[0]) {
                Some(m) if m.len() == m[0].len() => m,
                _ => return Ok(Some(Expr::fals())),
            };
            // Hermitian with positive eigenvalues
            let h = k.eval(&c("HermitianMatrixQ", vec![a[0].clone()]))?;
            if !h.is_true() {
                return Ok(Some(Expr::fals()));
            }
            let ev = k.eval(&c("Eigenvalues", vec![to_expr_matrix(&m)]))?;
            if !ev.is_list() {
                return Ok(None);
            }
            for v in ev.args() {
                match crate::builtins::arith::nvalue(k, v)? {
                    Some(x) if x > 0.0 => {}
                    Some(_) => return Ok(Some(Expr::fals())),
                    None => return Ok(None),
                }
            }
            Ok(Some(Expr::tru()))
        }
        _ => Ok(None),
    }
}
