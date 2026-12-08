//! Factoring univariate polynomials over the integers (Zassenhaus):
//! squarefree decomposition, factoring modulo a small prime
//! (distinct-degree, then Cantor-Zassenhaus equal-degree), Hensel lifting
//! to a prime power above the Mignotte bound, then recombination of the
//! lifted factors by trial division.
//!
//! Polynomials are coefficient vectors, lowest degree first, with no
//! trailing zeros (the zero polynomial is empty).

use crate::builtins::numtheory::mod_inverse;
use crate::num::{self, ib, IBig, UBig};
use dashu::base::{BitTest, Signed};

pub type ZPoly = Vec<IBig>;
type FP = Vec<u64>;

// ---------------------------------------------------------------------------
// Integer polynomials
// ---------------------------------------------------------------------------

pub fn ztrim(mut a: ZPoly) -> ZPoly {
    while a.last().is_some_and(num::ib_is_zero) {
        a.pop();
    }
    a
}

pub fn zmul(a: &[IBig], b: &[IBig]) -> ZPoly {
    if a.is_empty() || b.is_empty() {
        return vec![];
    }
    let mut r = vec![ib(0); a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        if num::ib_is_zero(x) {
            continue;
        }
        for (j, y) in b.iter().enumerate() {
            r[i + j] += x * y;
        }
    }
    ztrim(r)
}

fn zsub(a: &[IBig], b: &[IBig]) -> ZPoly {
    let n = a.len().max(b.len());
    let mut r = vec![ib(0); n];
    for (i, x) in a.iter().enumerate() {
        r[i] += x;
    }
    for (i, x) in b.iter().enumerate() {
        r[i] -= x;
    }
    ztrim(r)
}

fn zderiv(a: &[IBig]) -> ZPoly {
    ztrim(a.iter().enumerate().skip(1).map(|(i, c)| c * ib(i as i64)).collect())
}

fn zcontent(a: &[IBig]) -> IBig {
    a.iter().fold(ib(0), |g, c| num::ib_gcd(&g, c))
}

/// Primitive part with positive leading coefficient.
fn zprimitive(a: &[IBig]) -> ZPoly {
    if a.is_empty() {
        return vec![];
    }
    let mut c = zcontent(a);
    if a.last().unwrap().is_negative() {
        c = -c;
    }
    a.iter().map(|x| x / &c).collect()
}

/// Exact division over Z; None if b does not divide a.
pub fn zdiv_exact(a: &[IBig], b: &[IBig]) -> Option<ZPoly> {
    if b.is_empty() {
        return None;
    }
    let mut r: ZPoly = a.to_vec();
    if r.len() < b.len() {
        return if r.is_empty() { Some(vec![]) } else { None };
    }
    let lb = b.last().unwrap();
    let mut q = vec![ib(0); r.len() - b.len() + 1];
    while !r.is_empty() && r.len() >= b.len() {
        let lr = r.last().unwrap().clone();
        let (qc, rem) = (&lr / lb, &lr % lb);
        if !num::ib_is_zero(&rem) {
            return None;
        }
        let shift = r.len() - b.len();
        for (i, c) in b.iter().enumerate() {
            r[i + shift] -= &qc * c;
        }
        q[shift] = qc;
        r = ztrim(r);
    }
    if r.is_empty() {
        Some(ztrim(q))
    } else {
        None
    }
}

fn zprem(a: &[IBig], b: &[IBig]) -> ZPoly {
    let mut r = a.to_vec();
    let lb = b.last().unwrap().clone();
    while !r.is_empty() && r.len() >= b.len() {
        let lr = r.last().unwrap().clone();
        let shift = r.len() - b.len();
        let mut nr: ZPoly = r.iter().map(|c| c * &lb).collect();
        for (i, c) in b.iter().enumerate() {
            nr[i + shift] -= &lr * c;
        }
        r = ztrim(nr);
    }
    r
}

/// GCD over Z, primitive with positive leading coefficient.
fn zgcd(a: &[IBig], b: &[IBig]) -> ZPoly {
    let mut p = zprimitive(a);
    let mut q = zprimitive(b);
    if p.is_empty() {
        return q;
    }
    if q.is_empty() {
        return p;
    }
    if p.len() < q.len() {
        std::mem::swap(&mut p, &mut q);
    }
    while !q.is_empty() {
        let r = zprem(&p, &q);
        p = q;
        q = zprimitive(&r);
        if q.len() == 1 {
            return vec![ib(1)];
        }
    }
    zprimitive(&p)
}

/// Yun's algorithm for a primitive polynomial.
fn squarefree(f: &[IBig]) -> Vec<(ZPoly, u32)> {
    let df = zderiv(f);
    let b = zgcd(f, &df);
    let mut c = zdiv_exact(f, &b).unwrap();
    let mut d = zsub(&zdiv_exact(&df, &b).unwrap(), &zderiv(&c));
    let mut out = Vec::new();
    let mut i = 1;
    while c.len() > 1 {
        let a = zgcd(&c, &d);
        if a.len() > 1 {
            out.push((a.clone(), i));
        }
        c = zdiv_exact(&c, &a).unwrap();
        d = zsub(&zdiv_exact(&d, &a).unwrap(), &zderiv(&c));
        i += 1;
    }
    out
}

/// Full factorisation: (signed content, [(primitive irreducible, multiplicity)]).
pub fn factor_int(f: &[IBig]) -> (IBig, Vec<(ZPoly, u32)>) {
    let f = ztrim(f.to_vec());
    if f.is_empty() {
        return (ib(0), vec![]);
    }
    let mut c = zcontent(&f);
    if f.last().unwrap().is_negative() {
        c = -c;
    }
    let mut g: ZPoly = f.iter().map(|x| x / &c).collect();
    let mut out = Vec::new();
    // powers of x
    let z = g.iter().take_while(|x| num::ib_is_zero(x)).count();
    if z > 0 {
        out.push((vec![ib(0), ib(1)], z as u32));
        g = g[z..].to_vec();
    }
    if g.len() > 1 {
        for (s, e) in squarefree(&g) {
            for p in factor_squarefree(&s) {
                out.push((p, e));
            }
        }
    }
    (c, out)
}

// ---------------------------------------------------------------------------
// Polynomials modulo a small prime p
// ---------------------------------------------------------------------------

fn ftrim(mut a: FP) -> FP {
    while a.last() == Some(&0) {
        a.pop();
    }
    a
}

fn fpow(mut b: u64, mut e: u64, p: u64) -> u64 {
    let mut r = 1u64;
    b %= p;
    while e > 0 {
        if e & 1 == 1 {
            r = r * b % p;
        }
        b = b * b % p;
        e >>= 1;
    }
    r
}

fn finv(a: u64, p: u64) -> u64 {
    fpow(a, p - 2, p)
}

fn from_z(a: &[IBig], p: u64) -> FP {
    let pp = ib(p as i64);
    ftrim(a.iter().map(|c| u64::try_from(&num::floor_divmod(c, &pp).1).unwrap()).collect())
}

fn fsub(a: &[u64], b: &[u64], p: u64) -> FP {
    let n = a.len().max(b.len());
    ftrim((0..n).map(|i| (a.get(i).copied().unwrap_or(0) + p - b.get(i).copied().unwrap_or(0)) % p).collect())
}

fn fmul(a: &[u64], b: &[u64], p: u64) -> FP {
    if a.is_empty() || b.is_empty() {
        return vec![];
    }
    let mut r = vec![0u64; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        if x == 0 {
            continue;
        }
        for (j, &y) in b.iter().enumerate() {
            r[i + j] = (r[i + j] + x * y) % p;
        }
    }
    ftrim(r)
}

fn fdivrem(a: &[u64], b: &[u64], p: u64) -> (FP, FP) {
    let mut r = a.to_vec();
    if r.len() < b.len() {
        return (vec![], r);
    }
    let inv = finv(*b.last().unwrap(), p);
    let mut q = vec![0u64; r.len() - b.len() + 1];
    while !r.is_empty() && r.len() >= b.len() {
        let c = r.last().unwrap() * inv % p;
        let shift = r.len() - b.len();
        for (i, &x) in b.iter().enumerate() {
            r[i + shift] = (r[i + shift] + p - c * x % p) % p;
        }
        q[shift] = c;
        r = ftrim(r);
    }
    (ftrim(q), r)
}

fn fmonic(a: &[u64], p: u64) -> FP {
    match a.last() {
        None => vec![],
        Some(&l) => {
            let inv = finv(l, p);
            a.iter().map(|x| x * inv % p).collect()
        }
    }
}

fn fgcd(a: &[u64], b: &[u64], p: u64) -> FP {
    let (mut x, mut y) = (a.to_vec(), b.to_vec());
    while !y.is_empty() {
        let r = fdivrem(&x, &y, p).1;
        x = y;
        y = r;
    }
    fmonic(&x, p)
}

/// s, t with s a + t b = 1 (a, b coprime).
fn fext(a: &[u64], b: &[u64], p: u64) -> (FP, FP) {
    let (mut r0, mut r1) = (a.to_vec(), b.to_vec());
    let (mut s0, mut s1): (FP, FP) = (vec![1], vec![]);
    let (mut t0, mut t1): (FP, FP) = (vec![], vec![1]);
    while !r1.is_empty() {
        let (q, r) = fdivrem(&r0, &r1, p);
        r0 = std::mem::replace(&mut r1, r);
        let s2 = fsub(&s0, &fmul(&q, &s1, p), p);
        s0 = std::mem::replace(&mut s1, s2);
        let t2 = fsub(&t0, &fmul(&q, &t1, p), p);
        t0 = std::mem::replace(&mut t1, t2);
    }
    // r0 is a nonzero constant
    let inv = finv(r0[0], p);
    (fmul(&s0, &[inv], p), fmul(&t0, &[inv], p))
}

fn fpowmod(base: &[u64], e: &UBig, m: &[u64], p: u64) -> FP {
    let mut r: FP = vec![1];
    let b = fdivrem(base, m, p).1;
    let bits = e.bit_len();
    for i in (0..bits).rev() {
        r = fdivrem(&fmul(&r, &r, p), m, p).1;
        if e.bit(i) {
            r = fdivrem(&fmul(&r, &b, p), m, p).1;
        }
    }
    r
}

fn fderiv(a: &[u64], p: u64) -> FP {
    ftrim(a.iter().enumerate().skip(1).map(|(i, &c)| c * (i as u64 % p) % p).collect())
}

/// Distinct-degree factorisation of a monic squarefree polynomial.
fn ddf(f: &[u64], p: u64) -> Vec<(FP, usize)> {
    let mut out = Vec::new();
    let mut f = f.to_vec();
    let x: FP = vec![0, 1];
    let mut h = x.clone();
    let pu = UBig::from(p);
    let mut d = 0;
    while f.len() > 2 * (d + 1) {
        d += 1;
        h = fpowmod(&h, &pu, &f, p);
        let g = fgcd(&fsub(&h, &x, p), &f, p);
        if g.len() > 1 {
            f = fdivrem(&f, &g, p).0;
            h = fdivrem(&h, &f, p).1;
            out.push((g, d));
        }
    }
    if f.len() > 1 {
        let deg = f.len() - 1;
        out.push((fmonic(&f, p), deg));
    }
    out
}

struct Lcg(u64);
impl Lcg {
    fn next(&mut self, m: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % m
    }
}

/// Equal-degree factorisation (Cantor-Zassenhaus), p odd.
fn edf(g: &[u64], d: usize, p: u64, rng: &mut Lcg, out: &mut Vec<FP>) {
    let n = g.len() - 1;
    if n == d {
        out.push(fmonic(g, p));
        return;
    }
    let e = (UBig::from(p).pow(d) - UBig::ONE) >> 1;
    loop {
        let a: FP = ftrim((0..n).map(|_| rng.next(p)).collect());
        if a.len() < 2 {
            continue;
        }
        let b = fsub(&fpowmod(&a, &e, g, p), &[1], p);
        let h = fgcd(&b, g, p);
        if h.len() > 1 && h.len() < g.len() {
            edf(&h, d, p, rng, out);
            edf(&fdivrem(g, &h, p).0, d, p, rng, out);
            return;
        }
    }
}

fn factor_mod_p(f: &[u64], p: u64) -> Vec<FP> {
    let mut rng = Lcg(0x9E37_79B9_7F4A_7C15 ^ p);
    let mut out = Vec::new();
    for (g, d) in ddf(f, p) {
        edf(&g, d, p, &mut rng, &mut out);
    }
    out
}

fn is_small_prime(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    let mut i = 2;
    while i * i <= n {
        if n.is_multiple_of(i) {
            return false;
        }
        i += 1;
    }
    true
}

// ---------------------------------------------------------------------------
// Hensel lifting and recombination
// ---------------------------------------------------------------------------

fn zmod(a: &[IBig], m: &IBig) -> ZPoly {
    ztrim(a.iter().map(|c| num::floor_divmod(c, m).1).collect())
}

fn to_zp(a: &[u64]) -> ZPoly {
    a.iter().map(|&c| IBig::from(c)).collect()
}

/// Lift F = g h (mod p), F monic mod p^k, to monic G H with F = G H (mod p^k).
fn lift2(f: &[IBig], g: &[u64], h: &[u64], p: u64, k: u32) -> (ZPoly, ZPoly) {
    let (_, t) = fext(g, h, p);
    let pb = ib(p as i64);
    let mut gz = to_zp(g);
    let mut hz = to_zp(h);
    let mut pj = pb.clone();
    for _ in 1..k {
        let pj1 = &pj * &pb;
        let diff = zmod(&zsub(&zmod(f, &pj1), &zmul(&gz, &hz)), &pj1);
        let e: FP = ftrim(diff.iter().map(|c| u64::try_from(&(c / &pj)).unwrap() % p).collect());
        if !e.is_empty() {
            let a = fdivrem(&fmul(&e, &t, p), g, p).1;
            let b = fdivrem(&fsub(&e, &fmul(&a, h, p), p), g, p).0;
            let add = |x: &ZPoly, y: &FP| -> ZPoly {
                let n = x.len().max(y.len());
                let mut r = vec![ib(0); n];
                for (i, c) in x.iter().enumerate() {
                    r[i] += c;
                }
                for (i, &c) in y.iter().enumerate() {
                    r[i] += IBig::from(c) * &pj;
                }
                zmod(&r, &pj1)
            };
            gz = add(&gz, &a);
            hz = add(&hz, &b);
        }
        pj = pj1;
    }
    (gz, hz)
}

fn lift_all(f: &[IBig], facs: &[FP], p: u64, k: u32) -> Vec<ZPoly> {
    let m = ib(p as i64).pow(k as usize);
    if facs.len() == 1 {
        return vec![zmod(f, &m)];
    }
    let mut h: FP = vec![1];
    for g in &facs[1..] {
        h = fmul(&h, g, p);
    }
    let (g, hz) = lift2(f, &facs[0], &h, p, k);
    let mut out = vec![g];
    out.extend(lift_all(&hz, &facs[1..], p, k));
    out
}

fn symmetric(a: &[IBig], m: &IBig) -> ZPoly {
    let half = m / ib(2);
    ztrim(
        a.iter()
            .map(|c| {
                let r = num::floor_divmod(c, m).1;
                if r > half {
                    r - m
                } else {
                    r
                }
            })
            .collect(),
    )
}

/// Factor a primitive squarefree polynomial with positive leading coefficient.
pub fn factor_squarefree(f: &[IBig]) -> Vec<ZPoly> {
    let f = zprimitive(f);
    let n = f.len().saturating_sub(1);
    if n <= 1 {
        return vec![f];
    }
    let lc = f.last().unwrap().clone();
    // choose a prime: lc not divisible, squarefree mod p, fewest factors
    let mut best: Option<(u64, Vec<FP>)> = None;
    let mut tried = 0;
    let mut cand = 3u64;
    while tried < 6 && cand < 100_000 {
        if is_small_prime(cand) && !num::ib_is_zero(&(&lc % ib(cand as i64))) {
            let fp = fmonic(&from_z(&f, cand), cand);
            if fp.len() == f.len() && fgcd(&fp, &fderiv(&fp, cand), cand).len() == 1 {
                tried += 1;
                let facs = factor_mod_p(&fp, cand);
                if facs.len() == 1 {
                    return vec![f];
                }
                if best.as_ref().is_none_or(|(_, b)| facs.len() < b.len()) {
                    best = Some((cand, facs));
                }
            }
        }
        cand += 2;
    }
    let (p, facs) = match best {
        Some(x) => x,
        None => return vec![f],
    };
    // Mignotte-style bound on factor coefficients times lc
    let norm2: IBig = f.iter().map(|c| c * c).fold(ib(0), |a, b| a + b);
    let norm = num::iroot(&norm2, 2) + ib(1);
    let bound = ib(2).pow(n) * norm * num::ib_abs(&lc) * ib(2);
    let pb = ib(p as i64);
    let mut k = 1u32;
    let mut m = pb.clone();
    while m <= bound {
        m *= &pb;
        k += 1;
    }
    // monic version of f mod p^k
    let inv = mod_inverse(&lc, &m).unwrap();
    let fm = zmod(&f.iter().map(|c| c * &inv).collect::<Vec<_>>(), &m);
    let lifted = lift_all(&fm, &facs, p, k);

    let mut cur = f.clone();
    let mut remaining: Vec<usize> = (0..lifted.len()).collect();
    let mut out = Vec::new();
    let mut s = 1;
    while 2 * s <= remaining.len() {
        let l = cur.last().unwrap().clone();
        let mut found = None;
        for combo in crate::algebra::poly::combinations(&remaining, s) {
            let mut prod = vec![l.clone()];
            for &i in &combo {
                prod = zmod(&zmul(&prod, &lifted[i]), &m);
            }
            let g = zprimitive(&symmetric(&prod, &m));
            // quick test on constant terms
            let (c0, g0) = (&cur[0], &g[0]);
            if !num::ib_is_zero(c0) && (num::ib_is_zero(g0) || !num::ib_is_zero(&(c0 % g0))) {
                continue;
            }
            if let Some(q) = zdiv_exact(&cur, &g) {
                found = Some((combo, g, q));
                break;
            }
        }
        match found {
            Some((combo, g, q)) => {
                out.push(g);
                cur = q;
                remaining.retain(|i| !combo.contains(i));
            }
            None => s += 1,
        }
    }
    out.push(zprimitive(&cur));
    out
}
