//! Gaussian elimination over any `Field`: reduced row echelon form, and from
//! it determinants, inverses, solutions, null spaces and ranks.

use super::field::Field;
use crate::eval::R;

pub type M<T> = Vec<Vec<T>>;

pub struct Rref<T> {
    pub m: M<T>,
    pub pivots: Vec<usize>,
    /// determinant of the leading square block (valid when it was square)
    pub det: T,
}

/// Gauss–Jordan elimination on the first `ncols` columns (the rest, if any,
/// are carried along, as for an augmented matrix).
pub fn rref<F: Field>(f: &mut F, mut m: M<F::T>, ncols: usize) -> R<Rref<F::T>> {
    let rows = m.len();
    let width = m.first().map_or(0, |r| r.len());
    let mut pivots = Vec::new();
    let mut det = f.one();
    let mut neg = false;
    let mut row = 0;
    for col in 0..ncols {
        if row == rows {
            break;
        }
        let mut best: Option<(usize, f64)> = None;
        for r in row..rows {
            if !f.is_zero(&m[r][col])? {
                let s = f.pivot_score(&m[r][col]);
                if best.map_or(true, |b| s > b.1) {
                    best = Some((r, s));
                }
            }
        }
        let pr = match best {
            Some((r, _)) => r,
            None => {
                det = f.zero();
                for r in row..rows {
                    m[r][col] = f.zero();
                }
                continue;
            }
        };
        if pr != row {
            m.swap(pr, row);
            neg = !neg;
        }
        let piv = m[row][col].clone();
        det = f.mul(&det, &piv)?;
        for j in col + 1..width {
            m[row][j] = f.div(&m[row][j], &piv)?;
        }
        m[row][col] = f.one();
        for r in 0..rows {
            if r == row {
                continue;
            }
            let factor = m[r][col].clone();
            if f.is_zero(&factor)? {
                m[r][col] = f.zero();
                continue;
            }
            for j in col + 1..width {
                let t = f.mul(&factor, &m[row][j])?;
                m[r][j] = f.sub(&m[r][j], &t)?;
            }
            m[r][col] = f.zero();
        }
        pivots.push(col);
        row += 1;
    }
    if pivots.len() < ncols.min(rows) || rows != ncols {
        if pivots.len() < rows.min(ncols) {
            det = f.zero();
        }
    }
    if neg {
        let z = f.zero();
        det = f.sub(&z, &det)?;
    }
    Ok(Rref { m, pivots, det })
}

pub fn det<F: Field>(f: &mut F, m: M<F::T>) -> R<F::T> {
    let n = m.len();
    let r = rref(f, m, n)?;
    if r.pivots.len() < n {
        return Ok(f.zero());
    }
    Ok(r.det)
}

pub fn identity<F: Field>(f: &F, n: usize) -> M<F::T> {
    (0..n).map(|i| (0..n).map(|j| if i == j { f.one() } else { f.zero() }).collect()).collect()
}

pub fn inverse<F: Field>(f: &mut F, m: M<F::T>) -> R<Option<M<F::T>>> {
    let n = m.len();
    let id = identity(f, n);
    let aug: M<F::T> = m.into_iter().zip(id).map(|(mut r, i)| {
        r.extend(i);
        r
    }).collect();
    let r = rref(f, aug, n)?;
    if r.pivots.len() < n {
        return Ok(None);
    }
    Ok(Some(r.m.into_iter().map(|row| row[n..].to_vec()).collect()))
}

/// Solve m x = b for the columns of b; None if there is no solution. With
/// free variables, they are set to zero.
pub fn solve<F: Field>(f: &mut F, m: M<F::T>, b: M<F::T>) -> R<Option<M<F::T>>> {
    let (rows, n) = (m.len(), m.first().map_or(0, |r| r.len()));
    let k = b.first().map_or(0, |r| r.len());
    let aug: M<F::T> = m.into_iter().zip(b).map(|(mut r, bb)| {
        r.extend(bb);
        r
    }).collect();
    let r = rref(f, aug, n)?;
    for i in r.pivots.len()..rows {
        for j in n..n + k {
            if !f.is_zero(&r.m[i][j])? {
                return Ok(None);
            }
        }
    }
    let mut x = vec![vec![f.zero(); k]; n];
    for (i, &pc) in r.pivots.iter().enumerate() {
        for j in 0..k {
            x[pc][j] = r.m[i][n + j].clone();
        }
    }
    Ok(Some(x))
}

/// A basis of the null space, one vector per free column (last free column
/// first, as Mathematica lists them).
pub fn nullspace<F: Field>(f: &mut F, m: M<F::T>) -> R<Vec<Vec<F::T>>> {
    let n = m.first().map_or(0, |r| r.len());
    let r = rref(f, m, n)?;
    let free: Vec<usize> = (0..n).filter(|c| !r.pivots.contains(c)).collect();
    let mut out = Vec::new();
    for &fc in free.iter().rev() {
        let mut v = vec![f.zero(); n];
        v[fc] = f.one();
        for (i, &pc) in r.pivots.iter().enumerate() {
            let z = f.zero();
            v[pc] = f.sub(&z, &r.m[i][fc])?;
        }
        out.push(v);
    }
    Ok(out)
}

pub fn rank<F: Field>(f: &mut F, m: M<F::T>) -> R<usize> {
    let n = m.first().map_or(0, |r| r.len());
    Ok(rref(f, m, n)?.pivots.len())
}

pub fn matmul<F: Field>(f: &mut F, a: &M<F::T>, b: &M<F::T>) -> R<M<F::T>> {
    let (n, m, p) = (a.len(), b.len(), b.first().map_or(0, |r| r.len()));
    let mut out = vec![vec![f.zero(); p]; n];
    for i in 0..n {
        for j in 0..p {
            let mut s = f.zero();
            for t in 0..m {
                let x = f.mul(&a[i][t], &b[t][j])?;
                s = f.add(&s, &x)?;
            }
            out[i][j] = s;
        }
    }
    Ok(out)
}
