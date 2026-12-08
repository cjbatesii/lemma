//! The number systems matrices are computed in. Gaussian elimination and
//! friends are written once, generically, over the `Field` trait:
//!
//! - `Q`: exact rationals (matrices of integers and fractions)
//! - `F64`, `C64`: machine reals and complexes, with a zero tolerance
//! - `Ex`: general expressions (symbols, radicals, exact complexes), kept as
//!   rational functions with Together and tested for zero carefully
//! - `NF`: an algebraic number field Q[t]/p(t), for exact eigenvectors of
//!   eigenvalues that are roots of an irreducible polynomial p

use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::num::{self, RBig};

pub trait Field {
    type T: Clone;
    fn zero(&self) -> Self::T;
    fn one(&self) -> Self::T;
    fn add(&mut self, a: &Self::T, b: &Self::T) -> R<Self::T>;
    fn sub(&mut self, a: &Self::T, b: &Self::T) -> R<Self::T>;
    fn mul(&mut self, a: &Self::T, b: &Self::T) -> R<Self::T>;
    fn div(&mut self, a: &Self::T, b: &Self::T) -> R<Self::T>;
    fn is_zero(&mut self, a: &Self::T) -> R<bool>;
    /// how good a pivot this is (larger is better); exact fields prefer simple entries
    fn pivot_score(&mut self, a: &Self::T) -> f64;
    fn to_expr(&mut self, a: &Self::T) -> R<Expr>;
}

// ---------------------------------------------------------------------------
// Rationals
// ---------------------------------------------------------------------------

pub struct Q;

impl Field for Q {
    type T = RBig;
    fn zero(&self) -> RBig {
        RBig::ZERO
    }
    fn one(&self) -> RBig {
        RBig::ONE
    }
    fn add(&mut self, a: &RBig, b: &RBig) -> R<RBig> {
        Ok(a + b)
    }
    fn sub(&mut self, a: &RBig, b: &RBig) -> R<RBig> {
        Ok(a - b)
    }
    fn mul(&mut self, a: &RBig, b: &RBig) -> R<RBig> {
        Ok(a * b)
    }
    fn div(&mut self, a: &RBig, b: &RBig) -> R<RBig> {
        Ok(a / b)
    }
    fn is_zero(&mut self, a: &RBig) -> R<bool> {
        Ok(*a == RBig::ZERO)
    }
    fn pivot_score(&mut self, a: &RBig) -> f64 {
        // small numerators and denominators keep the numbers small
        let s = a.numerator().to_string().len() + a.denominator().to_string().len();
        1.0 / s as f64
    }
    fn to_expr(&mut self, a: &RBig) -> R<Expr> {
        Ok(num::mk_rat(a.clone()))
    }
}

// ---------------------------------------------------------------------------
// Machine numbers
// ---------------------------------------------------------------------------

pub struct F64 {
    pub tol: f64,
}

impl Field for F64 {
    type T = f64;
    fn zero(&self) -> f64 {
        0.0
    }
    fn one(&self) -> f64 {
        1.0
    }
    fn add(&mut self, a: &f64, b: &f64) -> R<f64> {
        Ok(a + b)
    }
    fn sub(&mut self, a: &f64, b: &f64) -> R<f64> {
        Ok(a - b)
    }
    fn mul(&mut self, a: &f64, b: &f64) -> R<f64> {
        Ok(a * b)
    }
    fn div(&mut self, a: &f64, b: &f64) -> R<f64> {
        Ok(a / b)
    }
    fn is_zero(&mut self, a: &f64) -> R<bool> {
        Ok(a.abs() <= self.tol)
    }
    fn pivot_score(&mut self, a: &f64) -> f64 {
        a.abs()
    }
    fn to_expr(&mut self, a: &f64) -> R<Expr> {
        Ok(Expr::Real(*a))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C {
    pub re: f64,
    pub im: f64,
}

// add/sub/mul/div are plain methods rather than operator traits so that the
// numeric code reads the same for every field type
#[allow(clippy::should_implement_trait)]
impl C {
    pub const ZERO: C = C { re: 0.0, im: 0.0 };
    pub const ONE: C = C { re: 1.0, im: 0.0 };
    pub fn new(re: f64, im: f64) -> C {
        C { re, im }
    }
    pub fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
    pub fn sub(self, o: C) -> C {
        C::new(self.re - o.re, self.im - o.im)
    }
    pub fn mul(self, o: C) -> C {
        C::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
    pub fn scale(self, s: f64) -> C {
        C::new(self.re * s, self.im * s)
    }
    pub fn conj(self) -> C {
        C::new(self.re, -self.im)
    }
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    pub fn norm2(self) -> f64 {
        self.re * self.re + self.im * self.im
    }
    pub fn div(self, o: C) -> C {
        // scaled to avoid overflow
        if o.re.abs() >= o.im.abs() {
            let r = o.im / o.re;
            let d = o.re + o.im * r;
            C::new((self.re + self.im * r) / d, (self.im - self.re * r) / d)
        } else {
            let r = o.re / o.im;
            let d = o.re * r + o.im;
            C::new((self.re * r + self.im) / d, (self.im * r - self.re) / d)
        }
    }
    pub fn sqrt(self) -> C {
        let r = self.abs();
        if r == 0.0 {
            return C::ZERO;
        }
        let re = ((r + self.re) / 2.0).max(0.0).sqrt();
        let im = ((r - self.re) / 2.0).max(0.0).sqrt();
        C::new(re, if self.im < 0.0 { -im } else { im })
    }
    pub fn to_expr(self) -> Expr {
        if self.im == 0.0 {
            Expr::Real(self.re)
        } else {
            num::complex(Expr::Real(self.re), Expr::Real(self.im))
        }
    }
}

pub struct C64 {
    pub tol: f64,
}

impl Field for C64 {
    type T = C;
    fn zero(&self) -> C {
        C::ZERO
    }
    fn one(&self) -> C {
        C::ONE
    }
    fn add(&mut self, a: &C, b: &C) -> R<C> {
        Ok(a.add(*b))
    }
    fn sub(&mut self, a: &C, b: &C) -> R<C> {
        Ok(a.sub(*b))
    }
    fn mul(&mut self, a: &C, b: &C) -> R<C> {
        Ok(a.mul(*b))
    }
    fn div(&mut self, a: &C, b: &C) -> R<C> {
        Ok(a.div(*b))
    }
    fn is_zero(&mut self, a: &C) -> R<bool> {
        Ok(a.abs() <= self.tol)
    }
    fn pivot_score(&mut self, a: &C) -> f64 {
        a.abs()
    }
    fn to_expr(&mut self, a: &C) -> R<Expr> {
        Ok(a.to_expr())
    }
}

// ---------------------------------------------------------------------------
// Expressions
// ---------------------------------------------------------------------------

pub struct Ex<'a> {
    pub k: &'a mut Kernel,
}

fn c(h: &str, a: Vec<Expr>) -> Expr {
    Expr::call(h, a)
}

/// Sample values for the symbols of an expression, for the numeric zero test.
const SAMPLES: [[f64; 2]; 2] = [[0.731_528_934_7, 1.293_801_557], [-0.418_206_311_9, 2.170_334_652]];

impl<'a> Ex<'a> {
    /// Is e zero? Exactly (after Together), or else numerically at sample
    /// values of its symbols, relative to the size of its terms.
    pub fn zero_test(&mut self, e: &Expr) -> R<bool> {
        if num::is_exact_zero(e) {
            return Ok(true);
        }
        if e.is_number() {
            return Ok(num::is_zero(e));
        }
        let t = crate::builtins::algebra::together(self.k, e)?;
        if num::is_exact_zero(&t) {
            return Ok(true);
        }
        let numer = self.k.eval(&c("Numerator", vec![t]))?;
        let ex = crate::builtins::algebra::expand(self.k, &numer)?;
        if num::is_exact_zero(&ex) {
            return Ok(true);
        }
        let mut syms = Vec::new();
        collect_syms(&ex, &mut syms);
        let terms: Vec<Expr> = if ex.has_head("Plus") { ex.args().to_vec() } else { vec![ex.clone()] };
        for s in SAMPLES {
            let sub = |x: &Expr| -> Expr {
                crate::pattern::subst_with(x, &|n| syms.iter().position(|m| m == n).map(|i| Expr::Real(s[i % 2] + 0.37 * (i / 2) as f64)))
            };
            let mut total = 0.0;
            let mut sum = super::field::C::ZERO;
            for term in &terms {
                self.k.quiet += 1;
                let v = crate::builtins::arith::to_numeric(self.k, &sub(term));
                self.k.quiet -= 1;
                let v = v?;
                match num::to_c64(&v) {
                    Some((re, im)) => {
                        let z = C::new(re, im);
                        total += z.abs();
                        sum = sum.add(z);
                    }
                    None => return Ok(false),
                }
            }
            if sum.abs().is_nan() || sum.abs() > 1e-9 * total.max(1e-300) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn collect_syms(e: &Expr, out: &mut Vec<String>) {
    match e {
        Expr::Sym(s) => {
            if crate::builtins::arith::constant_value(e).is_none() && !out.iter().any(|x| x == &**s) && &**s != "I" {
                out.push(s.to_string());
            }
        }
        Expr::Fn(n) => {
            for a in &n.args {
                collect_syms(a, out);
            }
        }
        _ => {}
    }
}

impl<'a> Field for Ex<'a> {
    type T = Expr;
    fn zero(&self) -> Expr {
        Expr::int(0)
    }
    fn one(&self) -> Expr {
        Expr::int(1)
    }
    fn add(&mut self, a: &Expr, b: &Expr) -> R<Expr> {
        self.k.eval(&c("Plus", vec![a.clone(), b.clone()]))
    }
    fn sub(&mut self, a: &Expr, b: &Expr) -> R<Expr> {
        let s = self.k.eval(&c("Plus", vec![a.clone(), c("Times", vec![Expr::int(-1), b.clone()])]))?;
        if s.is_atom() {
            Ok(s)
        } else {
            crate::builtins::algebra::together(self.k, &s)
        }
    }
    fn mul(&mut self, a: &Expr, b: &Expr) -> R<Expr> {
        self.k.eval(&c("Times", vec![a.clone(), b.clone()]))
    }
    fn div(&mut self, a: &Expr, b: &Expr) -> R<Expr> {
        let q = self.k.eval(&c("Times", vec![a.clone(), c("Power", vec![b.clone(), Expr::int(-1)])]))?;
        if q.is_atom() {
            Ok(q)
        } else {
            crate::builtins::algebra::together(self.k, &q)
        }
    }
    fn is_zero(&mut self, a: &Expr) -> R<bool> {
        self.zero_test(a)
    }
    fn pivot_score(&mut self, a: &Expr) -> f64 {
        // numbers first, then the shortest expression
        if a.is_numeric_atom() {
            1.0
        } else {
            0.5 / crate::algebra::solve::leaf_count(a) as f64
        }
    }
    fn to_expr(&mut self, a: &Expr) -> R<Expr> {
        if a.is_atom() {
            return Ok(a.clone());
        }
        crate::algebra::solve::tidy(self.k, a)
    }
}

// ---------------------------------------------------------------------------
// Algebraic number field Q[t]/p(t), p monic and irreducible
// ---------------------------------------------------------------------------

pub struct NF {
    /// coefficients of p, low to high, monic
    pub p: Vec<RBig>,
}

/// Dense polynomial helpers over Q (low to high).
pub fn ptrim(mut a: Vec<RBig>) -> Vec<RBig> {
    while a.last().is_some_and(|x| *x == RBig::ZERO) {
        a.pop();
    }
    a
}

pub fn pmul(a: &[RBig], b: &[RBig]) -> Vec<RBig> {
    if a.is_empty() || b.is_empty() {
        return vec![];
    }
    let mut r = vec![RBig::ZERO; a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        if *x == RBig::ZERO {
            continue;
        }
        for (j, y) in b.iter().enumerate() {
            r[i + j] += x * y;
        }
    }
    ptrim(r)
}

pub fn psub(a: &[RBig], b: &[RBig]) -> Vec<RBig> {
    let n = a.len().max(b.len());
    let mut r = Vec::with_capacity(n);
    for i in 0..n {
        let x = a.get(i).cloned().unwrap_or(RBig::ZERO);
        let y = b.get(i).cloned().unwrap_or(RBig::ZERO);
        r.push(x - y);
    }
    ptrim(r)
}

/// (quotient, remainder) of a / b
pub fn pdivmod(a: &[RBig], b: &[RBig]) -> (Vec<RBig>, Vec<RBig>) {
    let b = ptrim(b.to_vec());
    let mut r = ptrim(a.to_vec());
    if r.len() < b.len() {
        return (vec![], r);
    }
    let mut q = vec![RBig::ZERO; r.len() - b.len() + 1];
    let lb = b.last().unwrap().clone();
    while r.len() >= b.len() && !r.is_empty() {
        let shift = r.len() - b.len();
        let f = r.last().unwrap() / &lb;
        for (j, y) in b.iter().enumerate() {
            r[shift + j] -= &f * y;
        }
        q[shift] = f;
        r.pop();
        r = ptrim(r);
    }
    (ptrim(q), r)
}

impl NF {
    fn reduce(&self, a: Vec<RBig>) -> Vec<RBig> {
        if a.len() < self.p.len() {
            return ptrim(a);
        }
        pdivmod(&a, &self.p).1
    }
    /// inverse by the extended Euclidean algorithm
    fn inv(&self, a: &[RBig]) -> Vec<RBig> {
        let (mut r0, mut r1) = (self.p.clone(), ptrim(a.to_vec()));
        let (mut s0, mut s1): (Vec<RBig>, Vec<RBig>) = (vec![], vec![RBig::ONE]);
        while !r1.is_empty() {
            let (q, r) = pdivmod(&r0, &r1);
            let s = psub(&s0, &pmul(&q, &s1));
            r0 = r1;
            r1 = r;
            s0 = s1;
            s1 = s;
        }
        // r0 is a nonzero constant (p irreducible)
        let c = r0[0].clone();
        self.reduce(s0.iter().map(|x| x / &c).collect())
    }
}

impl Field for NF {
    type T = Vec<RBig>;
    fn zero(&self) -> Vec<RBig> {
        vec![]
    }
    fn one(&self) -> Vec<RBig> {
        vec![RBig::ONE]
    }
    fn add(&mut self, a: &Vec<RBig>, b: &Vec<RBig>) -> R<Vec<RBig>> {
        let n = a.len().max(b.len());
        Ok(ptrim((0..n).map(|i| a.get(i).cloned().unwrap_or(RBig::ZERO) + b.get(i).cloned().unwrap_or(RBig::ZERO)).collect()))
    }
    fn sub(&mut self, a: &Vec<RBig>, b: &Vec<RBig>) -> R<Vec<RBig>> {
        Ok(psub(a, b))
    }
    fn mul(&mut self, a: &Vec<RBig>, b: &Vec<RBig>) -> R<Vec<RBig>> {
        Ok(self.reduce(pmul(a, b)))
    }
    fn div(&mut self, a: &Vec<RBig>, b: &Vec<RBig>) -> R<Vec<RBig>> {
        let bi = self.inv(b);
        Ok(self.reduce(pmul(a, &bi)))
    }
    fn is_zero(&mut self, a: &Vec<RBig>) -> R<bool> {
        Ok(ptrim(a.clone()).is_empty())
    }
    fn pivot_score(&mut self, a: &Vec<RBig>) -> f64 {
        1.0 / (1 + a.len()) as f64
    }
    fn to_expr(&mut self, a: &Vec<RBig>) -> R<Expr> {
        // as a polynomial in the placeholder symbol; the caller substitutes the root
        let t = Expr::sym("LinearAlgebra`t");
        let terms: Vec<Expr> = a
            .iter()
            .enumerate()
            .filter(|(_, x)| **x != RBig::ZERO)
            .map(|(i, x)| c("Times", vec![num::mk_rat(x.clone()), c("Power", vec![t.clone(), Expr::int(i as i64)])]))
            .collect();
        Ok(c("Plus", terms))
    }
}
