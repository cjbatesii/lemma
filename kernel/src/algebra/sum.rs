//! Symbolic sums: polynomials (Faulhaber), geometric series, p-series and
//! Zeta, the exponential series, and telescoping rational sums. Also the
//! functions Zeta, BernoulliB and HarmonicNumber.

use super::apart;
use crate::builtins::{algebra, arith};
use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::num::{self, ib, IBig, RBig};

fn c(h: &str, a: Vec<Expr>) -> Expr {
    Expr::call(h, a)
}
fn plus(a: Vec<Expr>) -> Expr {
    c("Plus", a)
}
fn times(a: Vec<Expr>) -> Expr {
    c("Times", a)
}
fn pow(b: Expr, e: Expr) -> Expr {
    c("Power", vec![b, e])
}
fn neg(e: Expr) -> Expr {
    times(vec![Expr::int(-1), e])
}

/// Bernoulli numbers B_0 .. B_n (with B_1 = -1/2).
pub fn bernoulli(n: usize) -> Vec<RBig> {
    let mut b = vec![RBig::ONE];
    for m in 1..=n {
        let mut s = RBig::ZERO;
        let mut binom = IBig::from(1); // C(m+1, j)
        for (j, bj) in b.iter().enumerate() {
            s += RBig::from(binom.clone()) * bj.clone();
            binom = binom * ib((m + 1 - j) as i64) / ib(j as i64 + 1);
        }
        b.push(-s / RBig::from(ib(m as i64 + 1)));
    }
    b
}

fn binom(n: i64, k: i64) -> IBig {
    let mut r = ib(1);
    for i in 0..k {
        r = r * ib(n - i) / ib(i + 1);
    }
    r
}

pub struct S<'a> {
    pub k: &'a mut Kernel,
    pub i: Expr,
}

fn is_inf(e: &Expr) -> bool {
    e.is_sym("Infinity")
}

impl<'a> S<'a> {
    fn free(&self, e: &Expr) -> bool {
        !e.contains(&self.i)
    }
    fn ev(&mut self, e: Expr) -> R<Expr> {
        self.k.eval(&e)
    }
    fn diverge(&mut self) -> R<Option<Expr>> {
        self.k.message("Sum", "div", "Sum does not converge.");
        Ok(None)
    }

    /// Sum of f for i from a to b (b may be Infinity).
    pub fn sum(&mut self, f: &Expr, a: &Expr, b: &Expr) -> R<Option<Expr>> {
        self.k.check_abort()?;
        let inf = is_inf(b);
        if self.free(f) {
            if num::is_zero(f) {
                return Ok(Some(Expr::int(0)));
            }
            if inf {
                return self.diverge();
            }
            return Ok(Some(self.ev(times(vec![f.clone(), plus(vec![b.clone(), neg(a.clone()), Expr::int(1)])]))?));
        }
        if f.has_head("Plus") {
            // a polynomial is summed whole, so the result factors nicely
            if let Some(v) = self.polynomial(f, a, b)? {
                return Ok(Some(v));
            }
            // convergent pieces may diverge separately; try the whole first when infinite
            if inf {
                if let Some(v) = self.telescoping(f, a, b)? {
                    return Ok(Some(v));
                }
            }
            let mut parts = Vec::new();
            for t in f.args() {
                match self.sum(t, a, b)? {
                    Some(v) => parts.push(v),
                    None => return Ok(None),
                }
            }
            let r = self.ev(plus(parts))?;
            return Ok(Some(algebra::simplify(self.k, &r)?));
        }
        if f.has_head("Times") {
            let (cs, vs): (Vec<Expr>, Vec<Expr>) = f.args().iter().cloned().partition(|g| self.free(g));
            if !cs.is_empty() {
                let rest = self.ev(times(vs))?;
                return Ok(match self.sum(&rest, a, b)? {
                    Some(v) => Some(self.ev(times(vec![times(cs), v]))?),
                    None => None,
                });
            }
        }
        if let Some(v) = self.polynomial(f, a, b)? {
            return Ok(Some(v));
        }
        if let Some(v) = self.geometric(f, a, b)? {
            return Ok(Some(v));
        }
        if let Some(v) = self.p_series(f, a, b)? {
            return Ok(Some(v));
        }
        if let Some(v) = self.exponential(f, a, b)? {
            return Ok(Some(v));
        }
        if let Some(v) = self.telescoping(f, a, b)? {
            return Ok(Some(v));
        }
        Ok(None)
    }

    fn polynomial(&mut self, f: &Expr, a: &Expr, b: &Expr) -> R<Option<Expr>> {
        let cl = self.ev(c("CoefficientList", vec![f.clone(), self.i.clone()]))?;
        if !cl.is_list() || cl.args().iter().any(|q| !self.free(q)) || !algebra_is_poly(f, &self.i) {
            return Ok(None);
        }
        if is_inf(b) {
            return self.diverge();
        }
        let cs = cl.args().to_vec();
        let bern = bernoulli(cs.len() + 1);
        // F(m) = sum_{i=1}^{m} i^p by Faulhaber; the sum from a to b is F(b) - F(a - 1)
        let m = Expr::sym("Sum$m");
        let mut big_f = Vec::new();
        for (p, cp) in cs.iter().enumerate() {
            if num::is_exact_zero(cp) {
                continue;
            }
            let p = p as i64;
            if p == 0 {
                big_f.push(times(vec![cp.clone(), m.clone()]));
                continue;
            }
            let mut terms = Vec::new();
            for j in 0..=p {
                let mut bj = bern[j as usize].clone();
                if j == 1 {
                    bj = -bj; // B_1 = +1/2 in this formula
                }
                let coef = RBig::from(binom(p + 1, j)) * bj / RBig::from(ib(p + 1));
                terms.push(times(vec![num::mk_rat(coef), pow(m.clone(), Expr::int(p + 1 - j))]));
            }
            big_f.push(times(vec![cp.clone(), plus(terms)]));
        }
        let fm = self.ev(plus(big_f))?;
        let at = |s: &mut S, v: Expr| -> R<Expr> { s.ev(c("ReplaceAll", vec![fm.clone(), c("Rule", vec![m.clone(), v])])) };
        let hi = at(self, b.clone())?;
        let lo = at(self, plus(vec![a.clone(), Expr::int(-1)]))?;
        let r = self.ev(plus(vec![hi, neg(lo)]))?;
        Ok(Some(self.ev(c("Factor", vec![r]))?))
    }

    /// C q^i: Some((C, q)).
    fn geometric_parts(&mut self, f: &Expr) -> R<Option<(Expr, Expr)>> {
        let factors: Vec<Expr> = if f.has_head("Times") { f.args().to_vec() } else { vec![f.clone()] };
        let mut cs = Vec::new();
        let mut qs = Vec::new();
        for g in factors {
            if self.free(&g) {
                cs.push(g);
                continue;
            }
            if g.has_head("Power") && g.args().len() == 2 && self.free(&g.args()[0]) {
                let (r, e) = (g.args()[0].clone(), g.args()[1].clone());
                // e = al i + be
                let al = self.ev(super::calculus::d(&e, &self.i))?;
                if !self.free(&al) {
                    return Ok(None);
                }
                let be = self.ev(plus(vec![e, neg(times(vec![al.clone(), self.i.clone()]))]))?;
                let be = algebra::expand(self.k, &be)?;
                if !self.free(&be) {
                    return Ok(None);
                }
                cs.push(pow(r.clone(), be));
                qs.push(pow(r, al));
                continue;
            }
            return Ok(None);
        }
        if qs.is_empty() {
            return Ok(None);
        }
        Ok(Some((self.ev(times(cs))?, self.ev(times(qs))?)))
    }

    fn geometric(&mut self, f: &Expr, a: &Expr, b: &Expr) -> R<Option<Expr>> {
        let (cc, q) = match self.geometric_parts(f)? {
            Some(x) => x,
            None => return Ok(None),
        };
        if is_inf(b) {
            if let Some((qr, qi)) = num::to_c64(&arith::to_numeric(self.k, &q)?) {
                if qr.hypot(qi) >= 1.0 {
                    return self.diverge();
                }
            }
            let r = times(vec![cc, pow(q.clone(), a.clone()), pow(plus(vec![Expr::int(1), neg(q)]), Expr::int(-1))]);
            let r = self.ev(r)?;
            return Ok(Some(algebra::simplify(self.k, &r)?));
        }
        let r = times(vec![cc, plus(vec![pow(q.clone(), a.clone()), neg(pow(q.clone(), plus(vec![b.clone(), Expr::int(1)])))]), pow(plus(vec![Expr::int(1), neg(q)]), Expr::int(-1))]);
        let r = self.ev(r)?;
        Ok(Some(algebra::simplify(self.k, &r)?))
    }

    /// 1/i^s
    fn p_series(&mut self, f: &Expr, a: &Expr, b: &Expr) -> R<Option<Expr>> {
        if !(f.has_head("Power") && f.args().len() == 2 && f.args()[0] == self.i) {
            return Ok(None);
        }
        let s = num::neg(&f.args()[1]);
        let sv = match s.as_i64() {
            Some(v) if v >= 1 => v,
            _ => return Ok(None),
        };
        let a1 = num::is_exact_one(a);
        if is_inf(b) {
            if sv == 1 {
                return self.diverge();
            }
            let z = self.ev(c("Zeta", vec![Expr::int(sv)]))?;
            if a1 {
                return Ok(Some(z));
            }
            // subtract the first a - 1 terms
            let head = c("HarmonicNumber", vec![plus(vec![a.clone(), Expr::int(-1)]), Expr::int(sv)]);
            return Ok(Some(self.ev(plus(vec![z, neg(head)]))?));
        }
        let h = |s: &mut S, n: Expr| -> R<Expr> { s.ev(if sv == 1 { c("HarmonicNumber", vec![n]) } else { c("HarmonicNumber", vec![n, Expr::int(sv)]) }) };
        let hi = h(self, b.clone())?;
        let lo = h(self, plus(vec![a.clone(), Expr::int(-1)]))?;
        Ok(Some(self.ev(plus(vec![hi, neg(lo)]))?))
    }

    /// C q^i / i! summed from 0 (or 1) to Infinity.
    fn exponential(&mut self, f: &Expr, a: &Expr, b: &Expr) -> R<Option<Expr>> {
        if !is_inf(b) {
            return Ok(None);
        }
        let fact = pow(c("Factorial", vec![self.i.clone()]), Expr::int(-1));
        let factors: Vec<Expr> = if f.has_head("Times") { f.args().to_vec() } else { vec![f.clone()] };
        let pos = match factors.iter().position(|g| *g == fact) {
            Some(p) => p,
            None => return Ok(None),
        };
        let rest: Vec<Expr> = factors.iter().enumerate().filter(|(j, _)| *j != pos).map(|(_, g)| g.clone()).collect();
        let rest = self.ev(times(rest))?;
        let (cc, q) = if self.free(&rest) { (rest, Expr::int(1)) } else {
            match self.geometric_parts(&rest)? {
                Some(x) => x,
                None => return Ok(None),
            }
        };
        let e = pow(Expr::sym("E"), q.clone());
        let r = match a.as_i64() {
            Some(0) => times(vec![cc, e]),
            Some(1) => times(vec![cc, plus(vec![e, Expr::int(-1)])]),
            _ => return Ok(None),
        };
        Ok(Some(self.ev(r)?))
    }

    /// Rational terms that telescope: sum c_j/(i + r_j) with sum c_j = 0.
    fn telescoping(&mut self, f: &Expr, a: &Expr, b: &Expr) -> R<Option<Expr>> {
        let vars = super::poly::vars_of(&[f], true);
        if vars.len() != 1 || vars[0] != self.i {
            return Ok(None);
        }
        let (_, n, d) = match super::ratfun::num_den(f) {
            Ok(v) => v,
            Err(_) => return Ok(None),
        };
        if !n.is_exact() || !d.is_exact() || d.is_const() {
            return Ok(None);
        }
        let q = |p: &super::poly::Poly| -> Vec<RBig> { p.coeffs_in(0).iter().map(|x| num::to_rat(&x.const_val()).unwrap()).collect() };
        let res = apart::apart(&q(&n), &q(&d));
        if !res.poly_part.is_empty() {
            return Ok(None);
        }
        // every term must be c/(i + r)
        let mut terms: Vec<(RBig, RBig)> = Vec::new();
        for (bn, p, m) in &res.terms {
            if *m != 1 || p.len() != 2 || bn.len() != 1 {
                return Ok(None);
            }
            terms.push((bn[0].clone() / p[1].clone(), p[0].clone() / p[1].clone()));
        }
        let total: RBig = terms.iter().fold(RBig::ZERO, |s, t| s + t.0.clone());
        if total != RBig::ZERO {
            return Ok(None);
        }
        let r0 = terms.iter().map(|t| t.1.clone()).min().unwrap();
        let mut ds = Vec::new();
        for (_, r) in &terms {
            let dd = r.clone() - r0.clone();
            if !dd.is_int() {
                return Ok(None);
            }
            ds.push(i64::try_from(dd.numerator()).unwrap_or(0));
        }
        if ds.iter().any(|&x| x > 1000) {
            return Ok(None);
        }
        // sum_j c_j (T(b + d_j) - T(a - 1 + d_j)), T an antidifference of 1/(i + r0)
        let r0e = num::mk_rat(r0);
        let tail = |s: &mut S, top: &Expr| -> R<Expr> {
            let mut parts = Vec::new();
            for ((cj, _), dj) in terms.iter().zip(&ds) {
                for m in 1..=*dj {
                    parts.push(times(vec![num::mk_rat(cj.clone()), pow(plus(vec![top.clone(), Expr::int(m), r0e.clone()]), Expr::int(-1))]));
                }
            }
            s.ev(plus(parts))
        };
        let hi = if is_inf(b) { Expr::int(0) } else { tail(self, b)? };
        let lo = tail(self, &plus(vec![a.clone(), Expr::int(-1)]))?;
        let r = self.ev(plus(vec![hi, neg(lo)]))?;
        Ok(Some(algebra::simplify(self.k, &r)?))
    }
}

fn algebra_is_poly(e: &Expr, x: &Expr) -> bool {
    if !e.contains(x) || e == x {
        return true;
    }
    if e.has_head("Plus") || e.has_head("Times") {
        return e.args().iter().all(|a| algebra_is_poly(a, x));
    }
    e.has_head("Power") && e.args().len() == 2 && e.args()[1].as_i64().is_some_and(|n| n >= 0) && algebra_is_poly(&e.args()[0], x)
}

/// Sum[f, {i, a, b}] with a symbolic or infinite upper limit.
pub fn symbolic_sum(k: &mut Kernel, f: &Expr, spec: &Expr) -> R<Option<Expr>> {
    let s = spec.args();
    let (i, a, b) = match s.len() {
        2 => (s[0].clone(), Expr::int(1), k.eval(&s[1])?),
        3 => (s[0].clone(), k.eval(&s[1])?, k.eval(&s[2])?),
        _ => return Ok(None),
    };
    if !matches!(i, Expr::Sym(_)) {
        return Ok(None);
    }
    let f = k.eval(f)?;
    let mut sm = S { k, i, };
    sm.sum(&f, &a, &b)
}

// ---------------------------------------------------------------------------
// Zeta, BernoulliB, HarmonicNumber
// ---------------------------------------------------------------------------

fn zeta_f64(s: f64) -> f64 {
    // direct sum plus an Euler-Maclaurin tail
    let n = 40.0f64;
    let mut sum = 0.0;
    for i in 1..40 {
        sum += (i as f64).powf(-s);
    }
    sum += n.powf(1.0 - s) / (s - 1.0) + 0.5 * n.powf(-s);
    sum += s * n.powf(-s - 1.0) / 12.0;
    sum -= s * (s + 1.0) * (s + 2.0) * n.powf(-s - 3.0) / 720.0;
    sum
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    let a = e.args();
    Some(match name {
        "Zeta" if a.len() == 1 => {
            let s = &a[0];
            if let Some(n) = s.as_i64() {
                if n == 1 {
                    return Some(Ok(Some(Expr::sym("ComplexInfinity"))));
                }
                if n == 0 {
                    return Some(Ok(Some(num::rat(ib(-1), ib(2)))));
                }
                if (-500..0).contains(&n) {
                    // Zeta[-n] = -B_(n+1)/(n+1)
                    let m = (1 - n) as usize;
                    return Some(Ok(Some(num::mk_rat(-bernoulli(m)[m].clone() / RBig::from(m as i64)))));
                }
                if n > 0 && n % 2 == 0 && n <= 200 {
                    // Zeta[2k] = (-1)^(k+1) B_2k (2 Pi)^2k / (2 (2k)!)
                    let bn = bernoulli(n as usize)[n as usize].clone();
                    let fact = super::series::factorial(n);
                    let coef = bn * RBig::from(ib(2).pow(n as usize)) / RBig::from(ib(2) * fact);
                    let coef = if (n / 2) % 2 == 0 { -coef } else { coef };
                    return Some(Ok(Some(times(vec![num::mk_rat(coef), pow(Expr::sym("Pi"), Expr::int(n))]))));
                }
            }
            if let Expr::Real(v) = s {
                if *v > 1.0 {
                    return Some(Ok(Some(Expr::Real(zeta_f64(*v)))));
                }
            }
            Ok(None)
        }
        "BernoulliB" if a.len() == 1 => match a[0].as_i64() {
            Some(n) if (0..=500).contains(&n) => Ok(Some(num::mk_rat(bernoulli(n as usize)[n as usize].clone()))),
            _ => Ok(None),
        },
        "HarmonicNumber" if a.len() == 1 || a.len() == 2 => {
            // the order may arrive as 2. after N[...]; a non-integer order is not handled
            let r = match a.get(1) {
                None => 1,
                Some(Expr::Real(v)) if v.fract() == 0.0 && v.abs() < 1e9 => *v as i64,
                Some(x) => match x.as_i64() {
                    Some(r) => r,
                    None => return Some(Ok(None)),
                },
            };
            match a[0].as_i64() {
                Some(n) if (0..=100_000).contains(&n) => {
                    let mut s = RBig::ZERO;
                    for i in 1..=n {
                        s += RBig::from_parts(ib(1), num::UBig::from(i as u64).pow(r.max(0) as usize));
                    }
                    Ok(Some(num::mk_rat(s)))
                }
                _ => {
                    if let Expr::Real(v) = &a[0] {
                        if r == 1 && *v >= 0.0 {
                            // H(x) = digamma(x + 1) + EulerGamma, by recurrence and asymptotics
                            let mut x = *v + 1.0;
                            let mut acc = 0.0;
                            while x < 20.0 {
                                acc -= 1.0 / x;
                                x += 1.0;
                            }
                            let dg = x.ln() - 0.5 / x - 1.0 / (12.0 * x * x) + 1.0 / (120.0 * x.powi(4)) - 1.0 / (252.0 * x.powi(6));
                            let _ = k;
                            return Some(Ok(Some(Expr::Real(dg + acc + std::f64::consts::EULER_GAMMA))));
                        }
                        if r >= 2 && *v >= 0.0 {
                            // H(x, r) = Zeta(r) - HurwitzZeta(r, x + 1); the Hurwitz zeta by
                            // recurrence up to q >= 20, then Euler-Maclaurin
                            let s = r as f64;
                            let mut q = *v + 1.0;
                            let mut acc = 0.0;
                            while q < 20.0 {
                                acc += q.powf(-s);
                                q += 1.0;
                            }
                            let hz = acc + q.powf(1.0 - s) / (s - 1.0) + 0.5 * q.powf(-s) + s * q.powf(-s - 1.0) / 12.0
                                - s * (s + 1.0) * (s + 2.0) * q.powf(-s - 3.0) / 720.0;
                            return Some(Ok(Some(Expr::Real(zeta_f64(s) - hz))));
                        }
                    }
                    Ok(None)
                }
            }
        }
        _ => return None,
    })
}
