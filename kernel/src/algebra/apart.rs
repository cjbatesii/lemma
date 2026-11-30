//! Partial fractions for rational functions of one variable with rational
//! coefficients.

use super::factor;
use crate::num::{self, IBig, RBig};

pub type QPoly = Vec<RBig>; // lowest degree first, no trailing zeros

fn trim(mut a: QPoly) -> QPoly {
    while a.last().map_or(false, |c| *c == RBig::ZERO) {
        a.pop();
    }
    a
}

fn add(a: &[RBig], b: &[RBig]) -> QPoly {
    let n = a.len().max(b.len());
    trim((0..n).map(|i| a.get(i).cloned().unwrap_or(RBig::ZERO) + b.get(i).cloned().unwrap_or(RBig::ZERO)).collect())
}

fn sub(a: &[RBig], b: &[RBig]) -> QPoly {
    let n = a.len().max(b.len());
    trim((0..n).map(|i| a.get(i).cloned().unwrap_or(RBig::ZERO) - b.get(i).cloned().unwrap_or(RBig::ZERO)).collect())
}

pub fn mul(a: &[RBig], b: &[RBig]) -> QPoly {
    if a.is_empty() || b.is_empty() {
        return vec![];
    }
    let mut r = vec![RBig::ZERO; a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            r[i + j] += x * y;
        }
    }
    trim(r)
}

pub fn divrem(a: &[RBig], b: &[RBig]) -> (QPoly, QPoly) {
    let mut r = a.to_vec();
    if r.len() < b.len() {
        return (vec![], r);
    }
    let lb = b.last().unwrap().clone();
    let mut q = vec![RBig::ZERO; r.len() - b.len() + 1];
    while !r.is_empty() && r.len() >= b.len() {
        let c = r.last().unwrap() / &lb;
        let s = r.len() - b.len();
        for (i, x) in b.iter().enumerate() {
            r[i + s] -= &c * x;
        }
        q[s] = c;
        r.pop();
        r = trim(r);
    }
    (trim(q), r)
}

/// s with s a = 1 mod m (a, m coprime).
fn inverse_mod(a: &[RBig], m: &[RBig]) -> QPoly {
    let (mut r0, mut r1) = (m.to_vec(), divrem(a, m).1);
    let (mut s0, mut s1): (QPoly, QPoly) = (vec![], vec![RBig::ONE]);
    while !r1.is_empty() {
        let (q, r) = divrem(&r0, &r1);
        r0 = std::mem::replace(&mut r1, r);
        let s2 = sub(&s0, &mul(&q, &s1));
        s0 = std::mem::replace(&mut s1, s2);
    }
    let inv = RBig::ONE / r0[0].clone();
    divrem(&mul(&s0, &[inv]), m).1
}

pub struct Partial {
    pub poly_part: QPoly,
    /// (numerator, irreducible factor, power)
    pub terms: Vec<(QPoly, QPoly, u32)>,
}

/// num/den with den = c * prod factors^e (factors irreducible over Q).
pub fn apart(num: &[RBig], den: &[RBig]) -> Partial {
    let (q, r) = divrem(num, den);
    let lc = den.last().unwrap().clone();
    // factor den over Q
    let (dl, zden) = to_int(den);
    let (_, facs) = factor::factor_int(&zden);
    let pieces: Vec<(QPoly, u32)> = facs.into_iter().map(|(f, e)| (from_int(&f), e)).collect();
    let _ = dl;
    // den = lc' * prod pieces; work with monic-free scaling: R/den = (R / k) / prod
    let mut prodall: QPoly = vec![RBig::ONE];
    for (p, e) in &pieces {
        for _ in 0..*e {
            prodall = mul(&prodall, p);
        }
    }
    let k = lc / prodall.last().unwrap().clone();
    let r = mul(&r, &[RBig::ONE / k]);
    let mut terms = Vec::new();
    for (i, (p, e)) in pieces.iter().enumerate() {
        let mut pe: QPoly = vec![RBig::ONE];
        for _ in 0..*e {
            pe = mul(&pe, p);
        }
        let mut other: QPoly = vec![RBig::ONE];
        for (j, (pj, ej)) in pieces.iter().enumerate() {
            if j != i {
                for _ in 0..*ej {
                    other = mul(&other, pj);
                }
            }
        }
        // A = R * other^-1 mod p^e
        let a = divrem(&mul(&r, &inverse_mod(&other, &pe)), &pe).1;
        // p-adic expansion A = sum B_j p^j; A/p^e = sum B_j / p^(e-j)
        let mut a = a;
        for j in 0..*e {
            let (qq, b) = divrem(&a, p);
            if !b.is_empty() {
                terms.push((b, p.clone(), e - j));
            }
            a = qq;
        }
    }
    Partial { poly_part: q, terms }
}

fn to_int(a: &[RBig]) -> (IBig, Vec<IBig>) {
    let mut l = IBig::from(1);
    for c in a {
        let d = IBig::from(c.denominator().clone());
        l = &l / num::ib_gcd(&l, &d) * d;
    }
    let z = a.iter().map(|c| (c.clone() * RBig::from(l.clone())).numerator().clone()).collect();
    (l, z)
}

fn from_int(a: &[IBig]) -> QPoly {
    a.iter().map(|c| RBig::from(c.clone())).collect()
}

#[allow(dead_code)]
fn unused(a: &[RBig], b: &[RBig]) -> QPoly {
    add(a, b)
}
