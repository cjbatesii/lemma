//! Machine-precision algorithms: Jacobi eigenvalues for symmetric matrices,
//! Hessenberg + shifted QR for general (complex) matrices, inverse iteration
//! for eigenvectors, one-sided Jacobi SVD, Cholesky, QR and the matrix
//! exponential by scaling and squaring.

use super::field::C;

pub type MF = Vec<Vec<f64>>;
pub type MC = Vec<Vec<C>>;

const EPS: f64 = f64::EPSILON;

/// Eigenvalues and orthonormal eigenvectors (rows) of a real symmetric matrix.
pub fn jacobi(a: &MF) -> (Vec<f64>, MF) {
    let n = a.len();
    let mut a = a.clone();
    let mut v: MF = (0..n).map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect()).collect();
    for _sweep in 0..100 {
        let off: f64 = (0..n).flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j))).map(|(i, j)| a[i][j] * a[i][j]).sum();
        let diag: f64 = (0..n).map(|i| a[i][i] * a[i][i]).sum();
        if off <= EPS * EPS * diag.max(1e-300) || off == 0.0 {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                if a[p][q].abs() < 1e-300 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let (akp, akq) = (a[k][p], a[k][q]);
                    a[k][p] = c * akp - s * akq;
                    a[k][q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let (apk, aqk) = (a[p][k], a[q][k]);
                    a[p][k] = c * apk - s * aqk;
                    a[q][k] = s * apk + c * aqk;
                }
                for k in 0..n {
                    let (vkp, vkq) = (v[k][p], v[k][q]);
                    v[k][p] = c * vkp - s * vkq;
                    v[k][q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let vals: Vec<f64> = (0..n).map(|i| a[i][i]).collect();
    let vecs: MF = (0..n).map(|j| (0..n).map(|i| v[i][j]).collect()).collect();
    (vals, vecs)
}

/// Eigenvalues of a complex matrix: Householder reduction to Hessenberg
/// form, then single-shift QR with Wilkinson shifts and deflation.
pub fn eigenvalues(a: &MC) -> Vec<C> {
    let n = a.len();
    let mut h = a.clone();
    // Hessenberg reduction
    for k in 0..n.saturating_sub(2) {
        let x: Vec<C> = (k + 1..n).map(|i| h[i][k]).collect();
        let norm = x.iter().map(|z| z.norm2()).sum::<f64>().sqrt();
        if norm == 0.0 {
            continue;
        }
        let phase = if x[0].abs() > 0.0 { x[0].scale(1.0 / x[0].abs()) } else { C::ONE };
        let alpha = phase.scale(-norm);
        let mut v = x.clone();
        v[0] = v[0].sub(alpha);
        let vn = v.iter().map(|z| z.norm2()).sum::<f64>().sqrt();
        if vn == 0.0 {
            continue;
        }
        for z in v.iter_mut() {
            *z = z.scale(1.0 / vn);
        }
        // H = (I - 2 v v*) H
        for j in 0..n {
            let mut s = C::ZERO;
            for (t, vi) in v.iter().enumerate() {
                s = s.add(vi.conj().mul(h[k + 1 + t][j]));
            }
            for (t, vi) in v.iter().enumerate() {
                h[k + 1 + t][j] = h[k + 1 + t][j].sub(vi.mul(s).scale(2.0));
            }
        }
        // H = H (I - 2 v v*)
        for i in 0..n {
            let mut s = C::ZERO;
            for (t, vi) in v.iter().enumerate() {
                s = s.add(h[i][k + 1 + t].mul(*vi));
            }
            for (t, vi) in v.iter().enumerate() {
                h[i][k + 1 + t] = h[i][k + 1 + t].sub(s.mul(vi.conj()).scale(2.0));
            }
        }
    }
    let mut vals = Vec::with_capacity(n);
    let mut hi = n;
    let mut iter = 0;
    let scale = a.iter().flatten().map(|z| z.abs()).fold(0.0, f64::max).max(1e-300);
    while hi > 0 {
        if hi == 1 {
            vals.push(h[0][0]);
            break;
        }
        // find a negligible subdiagonal entry
        let mut l = hi - 1;
        while l > 0 {
            let s = h[l - 1][l - 1].abs() + h[l][l].abs();
            if h[l][l - 1].abs() <= EPS * if s == 0.0 { scale } else { s } {
                h[l][l - 1] = C::ZERO;
                break;
            }
            l -= 1;
        }
        if l == hi - 1 {
            vals.push(h[hi - 1][hi - 1]);
            hi -= 1;
            iter = 0;
            continue;
        }
        iter += 1;
        if iter > 300 {
            // give up on this block: report its diagonal
            for i in l..hi {
                vals.push(h[i][i]);
            }
            hi = l;
            iter = 0;
            continue;
        }
        // Wilkinson shift from the trailing 2x2 block
        let (a11, a12, a21, a22) = (h[hi - 2][hi - 2], h[hi - 2][hi - 1], h[hi - 1][hi - 2], h[hi - 1][hi - 1]);
        let tr = a11.add(a22);
        let det = a11.mul(a22).sub(a12.mul(a21));
        let disc = tr.mul(tr).sub(det.scale(4.0)).sqrt();
        let l1 = tr.add(disc).scale(0.5);
        let l2 = tr.sub(disc).scale(0.5);
        let mut mu = if l1.sub(a22).abs() < l2.sub(a22).abs() { l1 } else { l2 };
        if iter % 11 == 10 {
            // exceptional shift to break cycles
            mu = mu.add(C::new(h[hi - 1][hi - 2].abs() * 0.75, h[hi - 1][hi - 2].abs() * 0.3));
        }
        // QR step on rows/columns l..hi with Givens rotations
        for i in l..hi {
            h[i][i] = h[i][i].sub(mu);
        }
        let mut rots = Vec::with_capacity(hi - l);
        for k in l..hi - 1 {
            let (x, y) = (h[k][k], h[k + 1][k]);
            let r = (x.norm2() + y.norm2()).sqrt();
            let (cc, s) = if r == 0.0 {
                (1.0, C::ZERO)
            } else if x.abs() == 0.0 {
                (0.0, C::ONE)
            } else {
                let ph = x.scale(1.0 / x.abs());
                (x.abs() / r, ph.mul(y.conj()).scale(1.0 / r))
            };
            for j in k..n {
                let (p, q) = (h[k][j], h[k + 1][j]);
                h[k][j] = p.scale(cc).add(s.mul(q));
                h[k + 1][j] = q.scale(cc).sub(s.conj().mul(p));
            }
            rots.push((cc, s));
        }
        for (t, k) in (l..hi - 1).enumerate() {
            let (cc, s) = rots[t];
            for i in 0..(k + 2).min(hi) {
                let (p, q) = (h[i][k], h[i][k + 1]);
                h[i][k] = p.scale(cc).add(q.mul(s.conj()));
                h[i][k + 1] = q.scale(cc).sub(p.mul(s));
            }
        }
        for i in l..hi {
            h[i][i] = h[i][i].add(mu);
        }
    }
    vals
}

/// Solve a x = b by LU with partial pivoting (None if singular).
pub fn lu_solve(a: &MC, b: &[C]) -> Option<Vec<C>> {
    let n = a.len();
    let mut m = a.clone();
    let mut x = b.to_vec();
    for k in 0..n {
        let p = (k..n).max_by(|&i, &j| m[i][k].abs().partial_cmp(&m[j][k].abs()).unwrap())?;
        if m[p][k].abs() == 0.0 {
            return None;
        }
        m.swap(k, p);
        x.swap(k, p);
        for i in k + 1..n {
            let f = m[i][k].div(m[k][k]);
            for j in k..n {
                m[i][j] = m[i][j].sub(f.mul(m[k][j]));
            }
            x[i] = x[i].sub(f.mul(x[k]));
        }
    }
    for k in (0..n).rev() {
        let mut s = x[k];
        for j in k + 1..n {
            s = s.sub(m[k][j].mul(x[j]));
        }
        x[k] = s.div(m[k][k]);
    }
    Some(x)
}

/// An eigenvector for the eigenvalue lambda, by inverse iteration; unit
/// length, with its largest component made real and positive.
pub fn eigenvector(a: &MC, lambda: C, avoid: &[Vec<C>]) -> Vec<C> {
    let n = a.len();
    let scale = a.iter().flatten().map(|z| z.abs()).fold(0.0, f64::max).max(1e-300);
    let shift = lambda.add(C::new(scale * 1e-10, scale * 1e-11));
    let mut m = a.clone();
    for i in 0..n {
        m[i][i] = m[i][i].sub(shift);
    }
    let mut v: Vec<C> = (0..n).map(|i| C::new(1.0 + 0.1 * ((i * 7 + 3) % 5) as f64, 0.05 * i as f64)).collect();
    for _ in 0..4 {
        // keep away from vectors already found for the same eigenvalue
        for w in avoid {
            let d = w.iter().zip(&v).fold(C::ZERO, |s, (x, y)| s.add(x.conj().mul(*y)));
            for (vi, wi) in v.iter_mut().zip(w) {
                *vi = vi.sub(wi.mul(d));
            }
        }
        match lu_solve(&m, &v) {
            Some(x) => v = x,
            None => break,
        }
        let nrm = v.iter().map(|z| z.norm2()).sum::<f64>().sqrt();
        if nrm == 0.0 || !nrm.is_finite() {
            break;
        }
        for z in v.iter_mut() {
            *z = z.scale(1.0 / nrm);
        }
    }
    normalize_phase(v)
}

pub fn normalize_phase(mut v: Vec<C>) -> Vec<C> {
    let nrm = v.iter().map(|z| z.norm2()).sum::<f64>().sqrt();
    if nrm == 0.0 {
        return v;
    }
    let big = v.iter().cloned().fold(C::ZERO, |b, z| if z.abs() > b.abs() * (1.0 + 1e-9) { z } else { b });
    let ph = big.conj().scale(1.0 / (big.abs() * nrm));
    for z in v.iter_mut() {
        *z = z.mul(ph);
    }
    v
}

/// Singular value decomposition a = u diag(s) v^T by one-sided Jacobi; u is
/// m×m, v is n×n, s has min(m, n) entries in decreasing order.
pub fn svd(a: &MF) -> (MF, Vec<f64>, MF) {
    let (m, n) = (a.len(), a[0].len());
    if m < n {
        let at: MF = (0..n).map(|j| (0..m).map(|i| a[i][j]).collect()).collect();
        let (u, s, v) = svd(&at);
        return (v, s, u);
    }
    // columns of u, rotated until orthogonal
    let mut u: MF = a.clone();
    let mut v: MF = (0..n).map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect()).collect();
    for _ in 0..60 {
        let mut rotated = false;
        for p in 0..n {
            for q in p + 1..n {
                let (mut al, mut be, mut ga) = (0.0, 0.0, 0.0);
                for i in 0..m {
                    al += u[i][p] * u[i][p];
                    be += u[i][q] * u[i][q];
                    ga += u[i][p] * u[i][q];
                }
                if ga.abs() <= EPS * (al * be).sqrt() || ga == 0.0 {
                    continue;
                }
                rotated = true;
                let zeta = (be - al) / (2.0 * ga);
                let t = zeta.signum() / (zeta.abs() + (1.0 + zeta * zeta).sqrt());
                let t = if zeta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (1.0 + t * t).sqrt();
                let s = c * t;
                for row in u.iter_mut() {
                    let (x, y) = (row[p], row[q]);
                    row[p] = c * x - s * y;
                    row[q] = s * x + c * y;
                }
                for row in v.iter_mut() {
                    let (x, y) = (row[p], row[q]);
                    row[p] = c * x - s * y;
                    row[q] = s * x + c * y;
                }
            }
        }
        if !rotated {
            break;
        }
    }
    let mut sv: Vec<(f64, usize)> = (0..n).map(|j| ((0..m).map(|i| u[i][j] * u[i][j]).sum::<f64>().sqrt(), j)).collect();
    sv.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let smax = sv.first().map_or(0.0, |x| x.0);
    let mut ucols: Vec<Vec<f64>> = Vec::new();
    let mut vcols: Vec<Vec<f64>> = Vec::new();
    let mut s = Vec::new();
    for &(sig, j) in &sv {
        s.push(sig);
        vcols.push((0..n).map(|i| v[i][j]).collect());
        if sig > smax * 1e-14 * (m.max(n) as f64) && sig > 0.0 {
            ucols.push((0..m).map(|i| u[i][j] / sig).collect());
        }
    }
    // complete u to an orthonormal basis
    let mut e = 0;
    while ucols.len() < m && e < m {
        let mut w: Vec<f64> = (0..m).map(|i| if i == e { 1.0 } else { 0.0 }).collect();
        for _ in 0..2 {
            for c in &ucols {
                let d: f64 = c.iter().zip(&w).map(|(x, y)| x * y).sum();
                for (wi, ci) in w.iter_mut().zip(c) {
                    *wi -= d * ci;
                }
            }
        }
        let nrm = w.iter().map(|x| x * x).sum::<f64>().sqrt();
        if nrm > 1e-8 {
            ucols.push(w.iter().map(|x| x / nrm).collect());
        }
        e += 1;
    }
    let um: MF = (0..m).map(|i| ucols.iter().map(|c| c[i]).collect()).collect();
    let vm: MF = (0..n).map(|i| vcols.iter().map(|c| c[i]).collect()).collect();
    (um, s, vm)
}

/// Upper triangular r with r* r = a, for a Hermitian positive definite a.
pub fn cholesky(a: &MC) -> Option<MC> {
    let n = a.len();
    let mut r = vec![vec![C::ZERO; n]; n];
    for i in 0..n {
        let mut s = a[i][i];
        for k in 0..i {
            s = s.sub(r[k][i].conj().mul(r[k][i]));
        }
        if s.re <= 0.0 || s.im.abs() > 1e-10 * s.re.abs().max(1.0) {
            return None;
        }
        let d = s.re.sqrt();
        r[i][i] = C::new(d, 0.0);
        for j in i + 1..n {
            let mut t = a[i][j];
            for k in 0..i {
                t = t.sub(r[k][i].conj().mul(r[k][j]));
            }
            r[i][j] = t.scale(1.0 / d);
        }
    }
    Some(r)
}

pub fn matmul(a: &MC, b: &MC) -> MC {
    let (n, m, p) = (a.len(), b.len(), b[0].len());
    let mut out = vec![vec![C::ZERO; p]; n];
    for i in 0..n {
        for t in 0..m {
            let x = a[i][t];
            if x == C::ZERO {
                continue;
            }
            for j in 0..p {
                out[i][j] = out[i][j].add(x.mul(b[t][j]));
            }
        }
    }
    out
}

/// e^a by scaling and squaring with a Taylor series.
pub fn expm(a: &MC) -> MC {
    let n = a.len();
    let norm = a.iter().map(|r| r.iter().map(|z| z.abs()).sum::<f64>()).fold(0.0, f64::max);
    let mut s = 0;
    while norm / 2f64.powi(s) > 0.5 && s < 60 {
        s += 1;
    }
    let f = 1.0 / 2f64.powi(s);
    let b: MC = a.iter().map(|r| r.iter().map(|z| z.scale(f)).collect()).collect();
    let mut result: MC = (0..n).map(|i| (0..n).map(|j| if i == j { C::ONE } else { C::ZERO }).collect()).collect();
    let mut term = result.clone();
    for k in 1..=20 {
        term = matmul(&term, &b);
        for row in term.iter_mut() {
            for z in row.iter_mut() {
                *z = z.scale(1.0 / k as f64);
            }
        }
        for i in 0..n {
            for j in 0..n {
                result[i][j] = result[i][j].add(term[i][j]);
            }
        }
    }
    for _ in 0..s {
        result = matmul(&result, &result);
    }
    result
}
