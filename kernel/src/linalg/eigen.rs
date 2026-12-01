//! Characteristic polynomials and eigensystems.
//!
//! Rational matrices: the characteristic polynomial (Faddeev–LeVerrier) is
//! factored over Q; each irreducible factor p gives eigenvalues (radicals or
//! Root objects) and its eigenvectors come from the null space of A - t I
//! over the field Q[t]/p, so they are exact and need no simplification.
//! Symbolic matrices: Det and Solve, then null spaces with zero testing.
//! Machine matrices: Jacobi (symmetric) or QR, then inverse iteration.

use super::field::{Ex, Field, NF, C, C64, Q};
use super::gauss;
use super::numeric;
use super::{c, Kind, Mat};
use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::num::{self, RBig};

/// Monic characteristic polynomial det(x I - A) of a rational matrix, low to high.
pub fn charpoly_q(a: &[Vec<RBig>]) -> Vec<RBig> {
    let n = a.len();
    let mut coef = vec![RBig::ZERO; n + 1];
    coef[n] = RBig::ONE;
    let mut m: Vec<Vec<RBig>> = vec![vec![RBig::ZERO; n]; n];
    for k in 1..=n {
        // M_k = A M_{k-1} + c_{n-k+1} I
        let mut next = vec![vec![RBig::ZERO; n]; n];
        for i in 0..n {
            for j in 0..n {
                let mut s = RBig::ZERO;
                for t in 0..n {
                    if a[i][t] != RBig::ZERO && m[t][j] != RBig::ZERO {
                        s += &a[i][t] * &m[t][j];
                    }
                }
                next[i][j] = s;
            }
            next[i][i] += &coef[n - k + 1];
        }
        m = next;
        // c_{n-k} = -tr(A M_k) / k
        let mut tr = RBig::ZERO;
        for i in 0..n {
            for t in 0..n {
                if a[i][t] != RBig::ZERO && m[t][i] != RBig::ZERO {
                    tr += &a[i][t] * &m[t][i];
                }
            }
        }
        coef[n - k] = -tr / RBig::from(k as u64);
    }
    coef
}

fn poly_expr(coef: &[RBig], x: &Expr) -> Expr {
    let terms: Vec<Expr> = coef
        .iter()
        .enumerate()
        .filter(|(_, v)| **v != RBig::ZERO)
        .map(|(i, v)| c("Times", vec![num::mk_rat(v.clone()), c("Power", vec![x.clone(), Expr::int(i as i64)])]))
        .collect();
    c("Plus", terms)
}

/// Determinant by cofactor expansion, expanded (for small symbolic matrices).
fn det_laplace(k: &mut Kernel, m: &[Vec<Expr>]) -> R<Expr> {
    let n = m.len();
    if n == 1 {
        return Ok(m[0][0].clone());
    }
    if n == 2 {
        return k.eval(&c("Plus", vec![c("Times", vec![m[0][0].clone(), m[1][1].clone()]), c("Times", vec![Expr::int(-1), m[0][1].clone(), m[1][0].clone()])]));
    }
    let mut terms = Vec::new();
    for j in 0..n {
        if num::is_exact_zero(&m[0][j]) {
            continue;
        }
        let minor: Vec<Vec<Expr>> = m[1..].iter().map(|r| r.iter().enumerate().filter(|(t, _)| *t != j).map(|(_, x)| x.clone()).collect()).collect();
        let d = det_laplace(k, &minor)?;
        let sign = if j % 2 == 0 { Expr::int(1) } else { Expr::int(-1) };
        terms.push(c("Times", vec![sign, m[0][j].clone(), d]));
    }
    let s = k.eval(&c("Plus", terms))?;
    crate::builtins::algebra::expand(k, &s)
}

/// Determinant of a symbolic matrix.
pub fn det_expr(k: &mut Kernel, m: &[Vec<Expr>]) -> R<Expr> {
    if m.len() <= 6 {
        return det_laplace(k, m);
    }
    let mut f = Ex { k };
    let d = gauss::det(&mut f, m.to_vec())?;
    crate::builtins::algebra::together(f.k, &d)
}

/// CharacteristicPolynomial[m, x] = Det[m - x I]
pub fn characteristic(k: &mut Kernel, m: &Mat, x: &Expr) -> R<Expr> {
    let n = m.len();
    if let Some(q) = super::to_q(m) {
        let mut cp = charpoly_q(&q);
        if n % 2 == 1 {
            cp = cp.into_iter().map(|v| -v).collect();
        }
        return k.eval(&poly_expr(&cp, x));
    }
    let shifted: Vec<Vec<Expr>> = (0..n)
        .map(|i| (0..n).map(|j| if i == j { c("Plus", vec![m[i][j].clone(), c("Times", vec![Expr::int(-1), x.clone()])]) } else { m[i][j].clone() }).collect())
        .collect();
    let mut sh = Vec::new();
    for r in shifted {
        let mut row = Vec::new();
        for e in r {
            row.push(k.eval(&e)?);
        }
        sh.push(row);
    }
    let d = det_expr(k, &sh)?;
    crate::builtins::algebra::expand(k, &d)
}

/// One eigenvalue with its multiplicity and eigenvectors.
pub struct Eig {
    pub value: Expr,
    pub mult: usize,
    pub vectors: Vec<Vec<Expr>>,
    /// numeric value, for ordering
    pub z: Option<C>,
}

fn numeric_value(k: &mut Kernel, e: &Expr) -> R<Option<C>> {
    k.quiet += 1;
    let v = crate::builtins::arith::to_numeric(k, e);
    k.quiet -= 1;
    Ok(num::to_c64(&v?).map(|(re, im)| C::new(re, im)))
}

/// Order by decreasing absolute value, as Mathematica does.
pub fn sort_eigs(v: &mut [Eig]) {
    v.sort_by(|a, b| match (a.z, b.z) {
        (Some(x), Some(y)) => {
            let (ax, ay) = (x.abs(), y.abs());
            if (ax - ay).abs() > 1e-10 * ax.max(ay) {
                ay.partial_cmp(&ax).unwrap()
            } else {
                crate::expr::order(&a.value, &b.value)
            }
        }
        _ => std::cmp::Ordering::Equal,
    });
}

fn roots_of(k: &mut Kernel, f: &Expr, x: &Expr) -> R<Option<Vec<Expr>>> {
    let s = k.eval_quiet(&c("Solve", vec![c("Equal", vec![f.clone(), Expr::int(0)]), x.clone()]))?;
    if !s.is_list() {
        return Ok(None);
    }
    let mut out = Vec::new();
    for r in s.args() {
        match r.args().first() {
            Some(rule) if rule.has_head("Rule") => out.push(rule.args()[1].clone()),
            _ => return Ok(None),
        }
    }
    Ok(Some(out))
}

/// Exact eigensystem of a rational matrix.
fn eig_q(k: &mut Kernel, a: &[Vec<RBig>], vectors: bool) -> R<Option<Vec<Eig>>> {
    let n = a.len();
    let cp = charpoly_q(a);
    let x = Expr::sym("LinearAlgebra`x");
    let fl = k.eval(&c("FactorList", vec![poly_expr(&cp, &x)]))?;
    if !fl.is_list() {
        return Ok(None);
    }
    let mut out = Vec::new();
    for item in fl.args() {
        let (f, e) = (&item.args()[0], item.args()[1].as_i64().unwrap_or(1) as usize);
        if f.is_number() {
            continue;
        }
        // monic coefficients of the factor
        let cl = k.eval(&c("CoefficientList", vec![f.clone(), x.clone()]))?;
        let coef: Option<Vec<RBig>> = cl.args().iter().map(num::to_rat).collect();
        let mut coef = match coef {
            Some(v) if v.len() >= 2 => v,
            _ => return Ok(None),
        };
        let lc = coef.last().unwrap().clone();
        coef = coef.into_iter().map(|v| v / &lc).collect();
        let roots = match roots_of(k, f, &x)? {
            Some(r) => r,
            None => return Ok(None),
        };
        // eigenvectors over Q[t]/p
        let basis: Vec<Vec<Vec<RBig>>> = if vectors {
            let mut nf = NF { p: coef.clone() };
            let t: Vec<RBig> = if coef.len() == 2 { vec![-coef[0].clone()] } else { vec![RBig::ZERO, RBig::ONE] };
            let m: Vec<Vec<Vec<RBig>>> = (0..n)
                .map(|i| (0..n).map(|j| {
                    let aij = if a[i][j] == RBig::ZERO { vec![] } else { vec![a[i][j].clone()] };
                    if i == j { super::field::psub(&aij, &t) } else { aij }
                }).collect())
                .collect();
            gauss::nullspace(&mut nf, m)?
        } else {
            vec![]
        };
        for r in roots.iter() {
            let mut vecs = Vec::new();
            for b in &basis {
                let mut v = Vec::new();
                for comp in b {
                    // c0 + c1 r + c2 r^2 + ...
                    let terms: Vec<Expr> = comp
                        .iter()
                        .enumerate()
                        .filter(|(_, q)| **q != RBig::ZERO)
                        .map(|(i, q)| if i == 0 { num::mk_rat(q.clone()) } else { c("Times", vec![num::mk_rat(q.clone()), c("Power", vec![r.clone(), Expr::int(i as i64)])]) })
                        .collect();
                    let s = k.eval(&c("Plus", terms))?;
                    v.push(if s.is_atom() { s } else { crate::algebra::solve::tidy(k, &s)? });
                }
                vecs.push(v);
            }
            let z = numeric_value(k, r)?;
            out.push(Eig { value: r.clone(), mult: 1, vectors: vecs, z });
        }
        // Solve lists repeated roots once per factor here (factor is squarefree)
        let _ = e;
        let base = out.len() - roots.len();
        for item in &mut out[base..] {
            item.mult = e;
        }
    }
    Ok(Some(out))
}

/// Eigensystem of a symbolic (or radical, or exact complex) matrix.
fn eig_ex(k: &mut Kernel, m: &Mat, vectors: bool) -> R<Option<Vec<Eig>>> {
    let n = m.len();
    let x = Expr::sym("LinearAlgebra`x");
    let cp = characteristic(k, m, &x)?;
    let roots = match roots_of(k, &cp, &x)? {
        Some(r) if r.len() == n => r,
        _ => return Ok(None),
    };
    // group equal roots
    let mut groups: Vec<(Expr, usize)> = Vec::new();
    for r in roots {
        let r = expand_radicands(k, &r)?;
        match groups.iter_mut().find(|g| g.0 == r) {
            Some(g) => g.1 += 1,
            None => groups.push((r, 1)),
        }
    }
    let mut out = Vec::new();
    for (r, mult) in groups {
        let mut vecs = Vec::new();
        if vectors {
            let mut sh = m.clone();
            for i in 0..n {
                sh[i][i] = k.eval(&c("Plus", vec![m[i][i].clone(), c("Times", vec![Expr::int(-1), r.clone()])]))?;
            }
            let mut f = Ex { k };
            let ns = gauss::nullspace(&mut f, sh)?;
            for v in ns {
                let mut w = Vec::new();
                for e in v {
                    w.push(f.to_expr(&e)?);
                }
                vecs.push(w);
            }
        }
        let z = numeric_value(k, &r)?;
        out.push(Eig { value: r, mult, vectors: vecs, z });
    }
    Ok(Some(out))
}

/// Eigensystem of a machine-number matrix.
fn eig_numeric(m: &[Vec<C>], real: bool, vectors: bool) -> Vec<Eig> {
    let n = m.len();
    let symmetric = real && (0..n).all(|i| (0..n).all(|j| (m[i][j].re - m[j][i].re).abs() <= 1e-13 * (m[i][j].re.abs() + m[j][i].re.abs()).max(1e-300)));
    let mut out = Vec::new();
    if symmetric {
        let a: Vec<Vec<f64>> = m.iter().map(|r| r.iter().map(|z| z.re).collect()).collect();
        let (vals, vecs) = numeric::jacobi(&a);
        for (v, vec) in vals.into_iter().zip(vecs) {
            let vec = numeric::normalize_phase(vec.into_iter().map(|x| C::new(x, 0.0)).collect());
            out.push(Eig {
                value: Expr::Real(v),
                mult: 1,
                vectors: if vectors { vec![vec.into_iter().map(|z| Expr::Real(z.re)).collect()] } else { vec![] },
                z: Some(C::new(v, 0.0)),
            });
        }
        return out;
    }
    let vals = numeric::eigenvalues(&m.to_vec());
    let scale = m.iter().flatten().map(|z| z.abs()).fold(0.0, f64::max).max(1e-300);
    let mut found: Vec<(C, Vec<C>)> = Vec::new();
    for lam in vals {
        let lam = if real && lam.im.abs() <= 1e-12 * scale { C::new(lam.re, 0.0) } else { lam };
        let mut vecs = vec![];
        if vectors {
            let avoid: Vec<Vec<C>> = found.iter().filter(|(l, _)| l.sub(lam).abs() <= 1e-8 * scale).map(|(_, v)| v.clone()).collect();
            let v = numeric::eigenvector(&m.to_vec(), lam, &avoid);
            let all_real = v.iter().all(|z| z.im.abs() <= 1e-12);
            let ex: Vec<Expr> = v.iter().map(|z| if all_real { Expr::Real(z.re) } else { z.to_expr() }).collect();
            found.push((lam, v));
            vecs.push(ex);
        }
        out.push(Eig { value: lam.to_expr(), mult: 1, vectors: vecs, z: Some(lam) });
    }
    out
}

/// Eigenvalues and (if asked) eigenvectors, sorted, with multiplicities
/// expanded and defective eigenvalues padded with zero vectors.
pub fn eigensystem(k: &mut Kernel, m: &Mat, vectors: bool) -> R<Option<(Vec<Expr>, Vec<Expr>)>> {
    let n = m.len();
    let mut eigs = match super::kind(m) {
        Kind::Q => {
            let q = super::to_q(m).unwrap();
            match eig_q(k, &q, vectors)? {
                Some(v) => v,
                None => return Ok(None),
            }
        }
        Kind::F | Kind::C => {
            let (cm, real) = super::to_c(k, m)?;
            eig_numeric(&cm, real, vectors)
        }
        Kind::E => match eig_ex(k, m, vectors)? {
            Some(v) => v,
            None => return Ok(None),
        },
    };
    if eigs.iter().all(|e| e.z.is_some()) {
        sort_eigs(&mut eigs);
    }
    let mut vals = Vec::new();
    let mut vecs = Vec::new();
    for e in eigs {
        for _ in 0..e.mult {
            vals.push(e.value.clone());
        }
        if vectors {
            let mut vs = e.vectors.clone();
            vs.truncate(e.mult);
            while vs.len() < e.mult {
                vs.push(vec![Expr::int(0); n]);
            }
            for v in vs {
                vecs.push(Expr::list(v));
            }
        }
    }
    Ok(Some((vals, vecs)))
}

/// e^m for exact matrices: diagonalize, or e^λ (I + N + N^2/2 + ...) when
/// there is a single eigenvalue. None when neither applies.
pub fn matrix_exp_exact(k: &mut Kernel, m: &Mat) -> R<Option<Expr>> {
    let n = m.len();
    let (vals, vecs) = match eigensystem(k, m, true)? {
        Some(v) => v,
        None => return Ok(None),
    };
    let distinct: Vec<&Expr> = vals.iter().fold(Vec::new(), |mut acc, v| {
        if !acc.contains(&v) {
            acc.push(v);
        }
        acc
    });
    let mexpr = super::to_expr_matrix(m);
    if distinct.len() == 1 {
        // m = λ I + N with N nilpotent
        let lam = distinct[0].clone();
        let id = super::identity_expr(n);
        let nil = k.eval(&c("Plus", vec![mexpr.clone(), c("Times", vec![Expr::int(-1), lam.clone(), id.clone()])]))?;
        let mut term = id.clone();
        let mut sum = id;
        for j in 1..n {
            term = k.eval(&c("Dot", vec![term, nil.clone()]))?;
            sum = k.eval(&c("Plus", vec![sum, c("Times", vec![c("Power", vec![c("Factorial", vec![Expr::int(j as i64)]), Expr::int(-1)]), term.clone()])]))?;
        }
        let r = k.eval(&c("Times", vec![c("Power", vec![Expr::sym("E"), lam]), sum]))?;
        return Ok(Some(super::map_entries(k, &r, |k, e| crate::algebra::solve::tidy(k, e))?));
    }
    if vecs.iter().any(|v| v.args().iter().all(num::is_exact_zero)) {
        return Ok(None);
    }
    // m = P D P^-1 with the eigenvectors as the columns of P
    let p = k.eval(&c("Transpose", vec![Expr::list(vecs)]))?;
    let d = k.eval(&c("DiagonalMatrix", vec![Expr::list(vals.iter().map(|v| c("Power", vec![Expr::sym("E"), v.clone()])).collect())]))?;
    let pinv = k.eval(&c("Inverse", vec![p.clone()]))?;
    if pinv.has_head("Inverse") {
        return Ok(None);
    }
    let r = k.eval(&c("Dot", vec![p, d, pinv]))?;
    let real = !m.iter().flatten().any(|x| x.contains_sym("I") || matches!(x, Expr::Complex(_)));
    Ok(Some(super::map_entries(k, &r, |k, e| {
        let e = if real {
            let t = exp_to_trig(k, e)?;
            crate::builtins::algebra::expand(k, &t)?
        } else {
            e.clone()
        };
        crate::builtins::algebra::simplify(k, &e)
    })?))
}

pub fn numeric_exp(k: &mut Kernel, m: &Mat) -> R<Expr> {
    let (cm, real) = super::to_c(k, m)?;
    let r = numeric::expm(&cm);
    Ok(Expr::list(r.into_iter().map(|row| Expr::list(row.into_iter().map(|z| if real { Expr::Real(z.re) } else { z.to_expr() }).collect())).collect()))
}

pub fn c64(tol: f64) -> C64 {
    C64 { tol }
}

pub fn q() -> Q {
    Q
}

/// Sqrt[(-a - d)^2 - 4 (-b c + a d)] → Sqrt[a^2 + 4 b c - 2 a d + d^2]
fn expand_radicands(k: &mut Kernel, e: &Expr) -> R<Expr> {
    match e {
        Expr::Fn(n) => {
            let mut args = Vec::new();
            for a in &n.args {
                args.push(expand_radicands(k, a)?);
            }
            if e.has_head("Power") && args.len() == 2 && matches!(args[1], Expr::Rat(_)) && !args[0].is_atom() {
                args[0] = crate::builtins::algebra::expand(k, &args[0])?;
            }
            k.eval(&Expr::new(n.head.clone(), args))
        }
        _ => Ok(e.clone()),
    }
}

/// E^(a + I b) → E^a (Cos[b] + I Sin[b]), for results of real matrices.
pub fn exp_to_trig(k: &mut Kernel, e: &Expr) -> R<Expr> {
    match e {
        Expr::Fn(n) => {
            let mut args = Vec::new();
            for a in &n.args {
                args.push(exp_to_trig(k, a)?);
            }
            if e.has_head("Power") && args.len() == 2 && args[0].is_sym("E") {
                let (re, im) = split_complex(k, &args[1])?;
                if !num::is_exact_zero(&im) {
                    let t = c("Times", vec![c("Power", vec![Expr::sym("E"), re]), c("Plus", vec![c("Cos", vec![im.clone()]), c("Times", vec![Expr::sym("I"), c("Sin", vec![im])])])]);
                    return k.eval(&t);
                }
            }
            k.eval(&Expr::new(n.head.clone(), args))
        }
        _ => Ok(e.clone()),
    }
}

/// Real and imaginary parts of a sum whose terms are real except for
/// numeric complex coefficients.
pub(crate) fn split_complex(k: &mut Kernel, z: &Expr) -> R<(Expr, Expr)> {
    let terms: Vec<Expr> = if z.has_head("Plus") { z.args().to_vec() } else { vec![z.clone()] };
    let (mut re, mut im) = (Vec::new(), Vec::new());
    for t in terms {
        if t.is_numeric_atom() {
            let (a, b) = num::parts(&t);
            re.push(a);
            im.push(b);
        } else if t.has_head("Times") && t.args()[0].is_numeric_atom() {
            let (a, b) = num::parts(&t.args()[0]);
            let rest = c("Times", t.args()[1..].to_vec());
            re.push(c("Times", vec![a, rest.clone()]));
            im.push(c("Times", vec![b, rest]));
        } else {
            re.push(t);
        }
    }
    Ok((k.eval(&c("Plus", re))?, k.eval(&c("Plus", im))?))
}
