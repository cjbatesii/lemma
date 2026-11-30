//! Sparse multivariate polynomials with numeric coefficients.
//!
//! "Variables" are whatever is not arithmetic: symbols, but also Sin[x],
//! Sqrt[2] or (1 + x)^-1, depending on the conversion mode. Coefficients
//! are Lemma numbers (exact integers and rationals, or machine reals).
//! Monomials are exponent vectors compared lexicographically, variable 0
//! most significant, so the leading term is the last entry of the map.

use crate::expr::{order, Expr};
use crate::num::{self, IBig};
use std::collections::{BTreeMap, HashSet};

pub type Mono = Vec<u32>;

#[derive(Clone, Debug, PartialEq)]
pub struct Poly {
    pub n: usize,
    pub t: BTreeMap<Mono, Expr>,
}

fn divides(a: &Mono, b: &Mono) -> bool {
    a.iter().zip(b).all(|(x, y)| x <= y)
}

impl Poly {
    pub fn zero(n: usize) -> Poly {
        Poly { n, t: BTreeMap::new() }
    }
    pub fn constant(n: usize, c: Expr) -> Poly {
        let mut p = Poly::zero(n);
        p.add_term(vec![0; n], c);
        p
    }
    pub fn one(n: usize) -> Poly {
        Poly::constant(n, Expr::int(1))
    }
    pub fn var(n: usize, i: usize) -> Poly {
        let mut m = vec![0; n];
        m[i] = 1;
        let mut p = Poly::zero(n);
        p.t.insert(m, Expr::int(1));
        p
    }
    pub fn is_zero(&self) -> bool {
        self.t.is_empty()
    }
    pub fn is_const(&self) -> bool {
        self.t.keys().all(|m| m.iter().all(|&e| e == 0))
    }
    pub fn const_val(&self) -> Expr {
        self.t.get(&vec![0; self.n]).cloned().unwrap_or_else(|| Expr::int(0))
    }
    pub fn is_exact(&self) -> bool {
        self.t.values().all(num::is_exact)
    }

    pub fn add_term(&mut self, m: Mono, c: Expr) {
        if num::is_zero(&c) {
            return;
        }
        match self.t.get_mut(&m) {
            Some(old) => {
                let s = num::add(old, &c);
                if num::is_zero(&s) {
                    self.t.remove(&m);
                } else {
                    *old = s;
                }
            }
            None => {
                self.t.insert(m, c);
            }
        }
    }

    pub fn add(&self, o: &Poly) -> Poly {
        let mut r = self.clone();
        for (m, c) in &o.t {
            r.add_term(m.clone(), c.clone());
        }
        r
    }
    pub fn neg(&self) -> Poly {
        Poly { n: self.n, t: self.t.iter().map(|(m, c)| (m.clone(), num::neg(c))).collect() }
    }
    pub fn sub(&self, o: &Poly) -> Poly {
        let mut r = self.clone();
        for (m, c) in &o.t {
            r.add_term(m.clone(), num::neg(c));
        }
        r
    }
    pub fn scale(&self, c: &Expr) -> Poly {
        if num::is_zero(c) {
            return Poly::zero(self.n);
        }
        Poly { n: self.n, t: self.t.iter().map(|(m, x)| (m.clone(), num::mul(x, c))).collect() }
    }
    pub fn mul_mono(&self, mono: &Mono, c: &Expr) -> Poly {
        let mut r = Poly::zero(self.n);
        for (m, x) in &self.t {
            let mm: Mono = m.iter().zip(mono).map(|(a, b)| a + b).collect();
            r.add_term(mm, num::mul(x, c));
        }
        r
    }
    pub fn mul(&self, o: &Poly) -> Poly {
        let mut r = Poly::zero(self.n);
        for (m1, c1) in &self.t {
            for (m2, c2) in &o.t {
                let mm: Mono = m1.iter().zip(m2).map(|(a, b)| a + b).collect();
                r.add_term(mm, num::mul(c1, c2));
            }
        }
        r
    }
    pub fn pow(&self, mut k: u32) -> Poly {
        let mut base = self.clone();
        let mut r = Poly::one(self.n);
        while k > 0 {
            if k & 1 == 1 {
                r = r.mul(&base);
            }
            k >>= 1;
            if k > 0 {
                base = base.mul(&base);
            }
        }
        r
    }

    /// Leading term in lex order.
    pub fn lt(&self) -> Option<(&Mono, &Expr)> {
        self.t.iter().next_back()
    }
    pub fn deg(&self, i: usize) -> u32 {
        self.t.keys().map(|m| m[i]).max().unwrap_or(0)
    }
    pub fn mindeg(&self, i: usize) -> u32 {
        self.t.keys().map(|m| m[i]).min().unwrap_or(0)
    }
    pub fn uses(&self, i: usize) -> bool {
        self.t.keys().any(|m| m[i] > 0)
    }
    pub fn total_deg(&self) -> u32 {
        self.t.keys().map(|m| m.iter().sum()).max().unwrap_or(0)
    }

    /// Coefficients as polynomials in var i: result[d] is the coefficient of v^d.
    pub fn coeffs_in(&self, i: usize) -> Vec<Poly> {
        let mut out = vec![Poly::zero(self.n); self.deg(i) as usize + 1];
        for (m, c) in &self.t {
            let d = m[i] as usize;
            let mut mm = m.clone();
            mm[i] = 0;
            out[d].t.insert(mm, c.clone());
        }
        out
    }
    pub fn lc_in(&self, i: usize) -> Poly {
        let d = self.deg(i);
        let mut r = Poly::zero(self.n);
        for (m, c) in &self.t {
            if m[i] == d {
                let mut mm = m.clone();
                mm[i] = 0;
                r.t.insert(mm, c.clone());
            }
        }
        r
    }
    /// Multiply by var_i^k.
    pub fn shift(&self, i: usize, k: u32) -> Poly {
        Poly {
            n: self.n,
            t: self
                .t
                .iter()
                .map(|(m, c)| {
                    let mut mm = m.clone();
                    mm[i] += k;
                    (mm, c.clone())
                })
                .collect(),
        }
    }
    pub fn deriv(&self, i: usize) -> Poly {
        let mut r = Poly::zero(self.n);
        for (m, c) in &self.t {
            if m[i] > 0 {
                let mut mm = m.clone();
                let e = mm[i];
                mm[i] -= 1;
                r.add_term(mm, num::mul(c, &Expr::int(e as i64)));
            }
        }
        r
    }

    /// Exact division; None if `d` does not divide `self`.
    pub fn div_exact(&self, d: &Poly) -> Option<Poly> {
        let (dm, dc) = d.lt()?;
        let (dm, dc) = (dm.clone(), dc.clone());
        let mut r = self.clone();
        let mut q = Poly::zero(self.n);
        let mut steps = 0usize;
        while let Some((rm, rc)) = r.lt().map(|(a, b)| (a.clone(), b.clone())) {
            if !divides(&dm, &rm) {
                return None;
            }
            let m: Mono = rm.iter().zip(&dm).map(|(a, b)| a - b).collect();
            let c = num::div(&rc, &dc);
            r = r.sub(&d.mul_mono(&m, &c));
            // with machine reals the leading term may not cancel exactly
            r.t.remove(&rm);
            q.add_term(m, c);
            steps += 1;
            if steps > 2_000_000 {
                return None;
            }
        }
        Some(q)
    }

    /// The number c such that self/c has coprime integer coefficients and a
    /// positive leading coefficient (for exact polynomials), or the leading
    /// coefficient for inexact ones.
    pub fn content_num(&self) -> Expr {
        let lc = match self.lt() {
            Some((_, c)) => c.clone(),
            None => return Expr::int(1),
        };
        if !self.is_exact() {
            // no content is pulled out of machine or complex coefficients
            return Expr::int(1);
        }
        let mut g = IBig::from(0);
        let mut l = IBig::from(1);
        for c in self.t.values() {
            let r = num::to_rat(c).unwrap();
            g = num::ib_gcd(&g, r.numerator());
            let d = IBig::from(r.denominator().clone());
            l = &l / num::ib_gcd(&l, &d) * d;
        }
        let c = num::rat(g, l);
        if num::is_neg(&lc) {
            num::neg(&c)
        } else {
            c
        }
    }

    /// (content, primitive part) with the primitive part normalised.
    pub fn primitive(&self) -> (Expr, Poly) {
        if self.is_zero() {
            return (Expr::int(0), self.clone());
        }
        let c = self.content_num();
        let inv = num::div(&Expr::int(1), &c);
        (c, self.scale(&inv))
    }

    pub fn normalize(&self) -> Poly {
        self.primitive().1
    }
}

// ---------------------------------------------------------------------------
// Conversion between expressions and polynomials
// ---------------------------------------------------------------------------

/// Small non-negative integer exponent, if this is Power[b, n].
fn int_power(e: &Expr, allow_negative: bool) -> Option<(&Expr, i64)> {
    if e.has_head("Power") && e.args().len() == 2 {
        if let Some(n) = e.args()[1].as_i64() {
            if (n >= 0 || allow_negative) && n.unsigned_abs() <= u32::MAX as u64 {
                return Some((&e.args()[0], n));
            }
        }
    }
    None
}

/// Collect the "variables" of an expression. In rational mode, negative
/// integer powers are looked through (they become denominators).
pub fn collect_vars(e: &Expr, rational: bool, out: &mut Vec<Expr>, seen: &mut HashSet<Expr>) {
    if e.is_numeric_atom() {
        return;
    }
    if e.has_head("Plus") || e.has_head("Times") {
        for a in e.args() {
            collect_vars(a, rational, out, seen);
        }
        return;
    }
    if let Some((b, _)) = int_power(e, rational) {
        collect_vars(b, rational, out, seen);
        return;
    }
    if seen.insert(e.clone()) {
        out.push(e.clone());
    }
}

pub fn vars_of(es: &[&Expr], rational: bool) -> Vec<Expr> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for e in es {
        collect_vars(e, rational, &mut out, &mut seen);
    }
    out.sort_by(order);
    out
}

/// Polynomial in the given variables (non-negative powers only).
pub fn to_poly(e: &Expr, vars: &[Expr]) -> Option<Poly> {
    let n = vars.len();
    if e.is_numeric_atom() {
        return Some(Poly::constant(n, e.clone()));
    }
    if let Some(i) = vars.iter().position(|v| v == e) {
        return Some(Poly::var(n, i));
    }
    if e.has_head("Plus") {
        let mut r = Poly::zero(n);
        for a in e.args() {
            r = r.add(&to_poly(a, vars)?);
        }
        return Some(r);
    }
    if e.has_head("Times") {
        let mut r = Poly::one(n);
        for a in e.args() {
            r = r.mul(&to_poly(a, vars)?);
        }
        return Some(r);
    }
    if let Some((b, k)) = int_power(e, false) {
        return Some(to_poly(b, vars)?.pow(k as u32));
    }
    None
}

/// Unevaluated expression for a polynomial (the caller evaluates it).
pub fn from_poly(p: &Poly, vars: &[Expr]) -> Expr {
    if p.is_zero() {
        return Expr::int(0);
    }
    let mut terms = Vec::new();
    for (m, c) in &p.t {
        let mut f = vec![c.clone()];
        for (i, &e) in m.iter().enumerate() {
            if e == 1 {
                f.push(vars[i].clone());
            } else if e > 1 {
                f.push(Expr::call("Power", vec![vars[i].clone(), Expr::int(e as i64)]));
            }
        }
        terms.push(Expr::call("Times", f));
    }
    Expr::call("Plus", terms)
}

/// Rough number of terms (a+b+...)^k would have when expanded.
pub fn expansion_size(terms: usize, k: u32) -> f64 {
    // binomial(k + t - 1, t - 1)
    let t = terms.max(1) as f64;
    let mut r = 1.0f64;
    for i in 1..terms {
        r *= (k as f64 + i as f64) / i as f64;
        if r > 1e12 {
            break;
        }
    }
    let _ = t;
    r
}

// ---------------------------------------------------------------------------
// GCD
// ---------------------------------------------------------------------------

/// Lazy pseudo-remainder of a by b with respect to var v.
pub fn prem(a: &Poly, b: &Poly, v: usize) -> Poly {
    let db = b.deg(v);
    let lb = b.lc_in(v);
    let mut r = a.clone();
    while !r.is_zero() && r.uses(v) && r.deg(v) >= db {
        let dr = r.deg(v);
        let lr = r.lc_in(v);
        r = r.mul(&lb).sub(&lr.mul(b).shift(v, dr - db));
    }
    if db == 0 {
        return Poly::zero(a.n);
    }
    r
}

/// Content of p regarded as a polynomial in var v (a polynomial in the other variables).
pub fn content_in(p: &Poly, v: usize) -> Poly {
    let mut g = Poly::zero(p.n);
    for c in p.coeffs_in(v) {
        if c.is_zero() {
            continue;
        }
        g = gcd(&g, &c);
        if g.is_const() {
            return Poly::one(p.n);
        }
    }
    g
}

/// Greatest common divisor, normalised (primitive, positive leading
/// coefficient). Numeric content is ignored. Inexact input gives 1.
pub fn gcd(a: &Poly, b: &Poly) -> Poly {
    let n = a.n;
    if a.is_zero() {
        return b.normalize();
    }
    if b.is_zero() {
        return a.normalize();
    }
    if a.is_const() || b.is_const() || !a.is_exact() || !b.is_exact() {
        return Poly::one(n);
    }
    if a == b {
        return a.normalize();
    }
    let v = match (0..n).find(|&i| a.uses(i) || b.uses(i)) {
        Some(v) => v,
        None => return Poly::one(n),
    };
    if !a.uses(v) {
        return gcd(a, &content_in(b, v));
    }
    if !b.uses(v) {
        return gcd(&content_in(a, v), b);
    }
    let ca = content_in(a, v);
    let cb = content_in(b, v);
    let c = gcd(&ca, &cb);
    // primitive parts, with numeric content removed too (keeps coefficients small)
    let mut p = a.div_exact(&ca).unwrap_or_else(|| a.clone()).normalize();
    let mut q = b.div_exact(&cb).unwrap_or_else(|| b.clone()).normalize();
    if p.deg(v) < q.deg(v) {
        std::mem::swap(&mut p, &mut q);
    }
    let g = loop {
        let r = prem(&p, &q, v);
        if r.is_zero() {
            break q;
        }
        if !r.uses(v) {
            break Poly::one(n);
        }
        let rc = content_in(&r, v);
        p = q;
        q = r.div_exact(&rc).unwrap_or(r).normalize();
    };
    let g = g.div_exact(&content_in(&g, v)).unwrap_or(g);
    c.mul(&g).normalize()
}

// ---------------------------------------------------------------------------
// Factoring
// ---------------------------------------------------------------------------

/// Factor an exact polynomial: (numeric content, [(irreducible factor, multiplicity)]).
/// Factors are primitive with a positive leading coefficient.
pub fn factor(p: &Poly) -> (Expr, Vec<(Poly, u32)>) {
    if p.is_zero() {
        return (Expr::int(0), vec![]);
    }
    let (c, mut q) = p.primitive();
    let mut out: Vec<(Poly, u32)> = Vec::new();
    // monomial content x^a y^b
    for i in 0..p.n {
        let m = q.mindeg(i);
        if m > 0 {
            let mut mono = vec![0; p.n];
            mono[i] = m;
            let mut nq = Poly::zero(p.n);
            for (mm, cc) in &q.t {
                let mut k = mm.clone();
                k[i] -= m;
                nq.t.insert(k, cc.clone());
            }
            q = nq;
            out.push((Poly::var(p.n, i), m));
        }
    }
    factor_rec(&q, 1, &mut out);
    merge(&mut out);
    (c, out)
}

fn merge(f: &mut Vec<(Poly, u32)>) {
    let mut out: Vec<(Poly, u32)> = Vec::new();
    for (p, e) in f.drain(..) {
        match out.iter_mut().find(|(q, _)| *q == p) {
            Some((_, x)) => *x += e,
            None => out.push((p, e)),
        }
    }
    *f = out;
}

/// q primitive, positive leading coefficient.
fn factor_rec(q: &Poly, mult: u32, out: &mut Vec<(Poly, u32)>) {
    if q.is_const() {
        return;
    }
    let v = (0..q.n).find(|&i| q.uses(i)).unwrap();
    // content with respect to v
    let cv = content_in(q, v);
    let q = if !cv.is_const() {
        factor_rec(&cv, mult, out);
        q.div_exact(&cv).unwrap().normalize()
    } else {
        q.clone()
    };
    // squarefree decomposition in v (Yun)
    for (s, e) in squarefree(&q, v) {
        let used: Vec<usize> = (0..q.n).filter(|&i| s.uses(i)).collect();
        let parts = if used.len() == 1 { factor_univariate(&s, used[0]) } else { factor_kronecker(&s, &used) };
        for f in parts {
            out.push((f.normalize(), e * mult));
        }
    }
}

/// Yun's squarefree decomposition of a polynomial primitive in v.
pub fn squarefree(p: &Poly, v: usize) -> Vec<(Poly, u32)> {
    let mut out = Vec::new();
    let dp = p.deriv(v);
    let b = gcd(p, &dp);
    let mut c = p.div_exact(&b).unwrap();
    let mut d = dp.div_exact(&b).unwrap().sub(&c.deriv(v));
    let mut i = 1;
    while c.uses(v) {
        let a = gcd(&c, &d);
        if !a.is_const() {
            out.push((a.clone(), i));
        }
        c = c.div_exact(&a).unwrap();
        d = d.div_exact(&a).unwrap().sub(&c.deriv(v));
        i += 1;
        if i > 100_000 {
            break;
        }
    }
    out
}

fn to_zpoly(p: &Poly, v: usize) -> Vec<IBig> {
    let mut z = vec![IBig::from(0); p.deg(v) as usize + 1];
    for (m, c) in &p.t {
        if let Expr::Int(i) = c {
            z[m[v] as usize] = i.clone();
        }
    }
    z
}

fn from_zpoly(z: &[IBig], n: usize, v: usize) -> Poly {
    let mut p = Poly::zero(n);
    for (d, c) in z.iter().enumerate() {
        let mut m = vec![0; n];
        m[v] = d as u32;
        p.add_term(m, Expr::Int(c.clone()));
    }
    p
}

fn factor_univariate(p: &Poly, v: usize) -> Vec<Poly> {
    let z = to_zpoly(&p.normalize(), v);
    crate::algebra::factor::factor_squarefree(&z).into_iter().map(|f| from_zpoly(&f, p.n, v)).collect()
}

/// Multivariate factoring by Kronecker substitution: map y -> x^d so the
/// polynomial becomes univariate, factor that, and test products of the
/// univariate factors mapped back.
fn factor_kronecker(p: &Poly, used: &[usize]) -> Vec<Poly> {
    let p = p.normalize();
    let mut weights = vec![0u64; p.n];
    let mut w = 1u64;
    for &i in used {
        weights[i] = w;
        w = match w.checked_mul(p.deg(i) as u64 + 1) {
            Some(x) => x,
            None => return vec![p],
        };
    }
    let total: u64 = used.iter().map(|&i| p.deg(i) as u64 * weights[i]).sum();
    if total > 600 {
        return vec![p];
    }
    let mut z = vec![IBig::from(0); total as usize + 1];
    for (m, c) in &p.t {
        let e: u64 = used.iter().map(|&i| m[i] as u64 * weights[i]).sum();
        if let Expr::Int(i) = c {
            z[e as usize] = i.clone();
        } else {
            return vec![p];
        }
    }
    let (_, ufac) = crate::algebra::factor::factor_int(&z);
    let mut pieces: Vec<Vec<IBig>> = Vec::new();
    for (f, e) in ufac {
        for _ in 0..e {
            pieces.push(f.clone());
        }
    }
    if pieces.len() <= 1 || pieces.len() > 14 {
        return vec![p];
    }
    // inverse map of an exponent to a monomial
    let back = |z: &[IBig]| -> Poly {
        let mut q = Poly::zero(p.n);
        for (e, c) in z.iter().enumerate() {
            if num::ib_is_zero(c) {
                continue;
            }
            let mut rem = e as u64;
            let mut m = vec![0u32; p.n];
            for &i in used.iter().rev() {
                m[i] = (rem / weights[i]) as u32;
                rem %= weights[i];
            }
            q.add_term(m, Expr::Int(c.clone()));
        }
        q
    };
    let mut cur = p.clone();
    let mut remaining: Vec<usize> = (0..pieces.len()).collect();
    let mut out = Vec::new();
    let mut s = 1;
    while 2 * s <= remaining.len() {
        let mut found = None;
        for combo in combinations(&remaining, s) {
            let mut prod = vec![IBig::from(1)];
            for &i in &combo {
                prod = crate::algebra::factor::zmul(&prod, &pieces[i]);
            }
            let g = back(&prod);
            if g.is_const() {
                continue;
            }
            if let Some(qt) = cur.div_exact(&g) {
                found = Some((combo, g, qt));
                break;
            }
        }
        match found {
            Some((combo, g, qt)) => {
                out.push(g);
                cur = qt;
                remaining.retain(|i| !combo.contains(i));
            }
            None => s += 1,
        }
    }
    if !cur.is_const() {
        out.push(cur);
    }
    out
}

pub fn combinations(items: &[usize], k: usize) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    fn go(items: &[usize], k: usize, start: usize, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if cur.len() == k {
            out.push(cur.clone());
            return;
        }
        for i in start..items.len() {
            cur.push(items[i]);
            go(items, k, i + 1, cur, out);
            cur.pop();
        }
    }
    go(items, k, 0, &mut Vec::new(), &mut out);
    out
}
