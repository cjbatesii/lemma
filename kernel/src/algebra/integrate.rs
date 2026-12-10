//! Integrate and NIntegrate.
//!
//! Indefinite integrals are found by a sequence of methods, each tried in
//! turn: linearity; a table of elementary integrals with linear arguments;
//! rational functions by partial fractions; u-substitution
//! ("derivative divides"); integration by parts; powers of trigonometric
//! functions; square roots of quadratics. Definite integrals evaluate the
//! antiderivative at the endpoints (through Limit where needed) after
//! checking for poles inside the interval.

use super::apart;
use crate::builtins::{algebra, arith};
use crate::eval::{Kernel, R};
use crate::expr::{intern, Expr};
use crate::num::{self, RBig};

fn c(h: &str, a: Vec<Expr>) -> Expr {
    Expr::call(h, a)
}
fn times(a: Vec<Expr>) -> Expr {
    c("Times", a)
}
fn plus(a: Vec<Expr>) -> Expr {
    c("Plus", a)
}
fn pow(b: Expr, e: Expr) -> Expr {
    c("Power", vec![b, e])
}
fn inv(e: Expr) -> Expr {
    pow(e, Expr::int(-1))
}
fn neg(e: Expr) -> Expr {
    times(vec![Expr::int(-1), e])
}
fn half() -> Expr {
    num::rat(num::ib(1), num::ib(2))
}

pub struct Integrator<'a> {
    pub k: &'a mut Kernel,
    pub x: Expr,
    pub depth: u32,
}

impl<'a> Integrator<'a> {
    fn free(&self, e: &Expr) -> bool {
        !e.contains(&self.x)
    }

    fn ev(&mut self, e: Expr) -> R<Expr> {
        self.k.eval(&e)
    }

    fn d(&mut self, e: &Expr) -> R<Expr> {
        self.k.eval(&super::calculus::d(e, &self.x))
    }

    /// u = a x + b: Some((a, b)).
    fn linear(&mut self, u: &Expr) -> R<Option<(Expr, Expr)>> {
        if self.free(u) {
            return Ok(None);
        }
        let a = self.d(u)?;
        if !self.free(&a) || num::is_zero(&a) {
            return Ok(None);
        }
        let b = self.ev(plus(vec![u.clone(), neg(times(vec![a.clone(), self.x.clone()]))]))?;
        let b = algebra::expand(self.k, &b)?;
        if !self.free(&b) {
            return Ok(None);
        }
        Ok(Some((a, b)))
    }

    /// Integrate with respect to another variable (for substitutions).
    fn sub(&mut self, e: &Expr, v: &Expr) -> R<Option<Expr>> {
        let mut s = Integrator { k: &mut *self.k, x: v.clone(), depth: self.depth + 1 };
        s.integ(e)
    }

    pub fn integ(&mut self, e: &Expr) -> R<Option<Expr>> {
        self.k.check_abort()?;
        if self.depth > 14 {
            return Ok(None);
        }
        self.depth += 1;
        let r = self.integ_inner(e);
        self.depth -= 1;
        r
    }

    fn integ_inner(&mut self, e: &Expr) -> R<Option<Expr>> {
        let x = self.x.clone();
        if self.free(e) {
            return Ok(Some(self.ev(times(vec![e.clone(), x]))?));
        }
        if *e == x {
            return Ok(Some(self.ev(times(vec![half(), pow(x, Expr::int(2))]))?));
        }
        if e.has_head("Plus") {
            let mut parts = Vec::new();
            for t in e.args() {
                match self.integ(t)? {
                    Some(v) => parts.push(v),
                    None => return Ok(None),
                }
            }
            return Ok(Some(self.ev(plus(parts))?));
        }
        // constant factors
        if e.has_head("Times") {
            let (cs, vs): (Vec<Expr>, Vec<Expr>) = e.args().iter().cloned().partition(|f| self.free(f));
            if !cs.is_empty() {
                let rest = self.ev(times(vs))?;
                return Ok(match self.integ(&rest)? {
                    Some(v) => Some(self.ev(times(vec![times(cs), v]))?),
                    None => None,
                });
            }
        }
        if let Some(v) = self.table(e)? {
            return Ok(Some(v));
        }
        if let Some(v) = self.rational(e)? {
            return Ok(Some(v));
        }
        if let Some(v) = self.trig_powers(e)? {
            return Ok(Some(v));
        }
        if let Some(v) = self.exp_trig(e)? {
            return Ok(Some(v));
        }
        if let Some(v) = self.substitution(e)? {
            return Ok(Some(v));
        }
        if let Some(v) = self.exp_rational(e)? {
            return Ok(Some(v));
        }
        if let Some(v) = self.by_parts(e)? {
            return Ok(Some(v));
        }
        if let Some(v) = self.sqrt_quadratic(e)? {
            return Ok(Some(v));
        }
        if let Some(v) = self.product_to_sum(e)? {
            return self.integ(&v);
        }
        // products of sums: expand and integrate term by term
        let ex = algebra::expand(self.k, e)?;
        if ex != *e && ex.has_head("Plus") {
            return self.integ(&ex);
        }
        Ok(None)
    }

    // -----------------------------------------------------------------
    // Table of integrals with a linear argument u = a x + b
    // -----------------------------------------------------------------

    fn table(&mut self, e: &Expr) -> R<Option<Expr>> {
        let x = self.x.clone();
        let a = e.args();
        // u^n
        if e.has_head("Power") && a.len() == 2 {
            let (b, p) = (&a[0], &a[1]);
            if self.free(p) {
                if let Some((al, _)) = self.linear(b)? {
                    if num::is_exact_one(&num::neg(p)) || p == &Expr::int(-1) {
                        return Ok(Some(self.ev(times(vec![inv(al), c("Log", vec![b.clone()])]))?));
                    }
                    let p1 = plus(vec![p.clone(), Expr::int(1)]);
                    return Ok(Some(self.ev(times(vec![pow(b.clone(), p1.clone()), inv(times(vec![p1, al]))]))?));
                }
                // Sec[u]^2, Csc[u]^2, Sech[u]^2
                if p == &Expr::int(2) && b.args().len() == 1 {
                    if let Some((al, _)) = self.linear(&b.args()[0])? {
                        let u = b.args()[0].clone();
                        let r = match b.head_name() {
                            Some("Sec") => Some(c("Tan", vec![u])),
                            Some("Csc") => Some(neg(c("Cot", vec![u]))),
                            Some("Sech") => Some(c("Tanh", vec![u])),
                            Some("Csch") => Some(neg(c("Coth", vec![u]))),
                            _ => None,
                        };
                        if let Some(r) = r {
                            return Ok(Some(self.ev(times(vec![r, inv(al)]))?));
                        }
                    }
                }
            }
            // c^u, E^u
            if self.free(b) {
                if let Some((al, _)) = self.linear(p)? {
                    let r = if b.is_sym("E") { e.clone() } else { times(vec![e.clone(), inv(c("Log", vec![b.clone()]))]) };
                    return Ok(Some(self.ev(times(vec![r, inv(al)]))?));
                }
            }
            return Ok(None);
        }
        // Sec[u] Tan[u], Csc[u] Cot[u]
        if e.has_head("Times") && a.len() == 2 {
            let names: Vec<&str> = a.iter().filter_map(|f| f.head_name()).collect();
            if names.len() == 2 && a[0].args().len() == 1 && a[1].args().len() == 1 && a[0].args()[0] == a[1].args()[0] {
                let u = a[0].args()[0].clone();
                if let Some((al, _)) = self.linear(&u)? {
                    let mut ns = names.clone();
                    ns.sort();
                    let r = match (ns[0], ns[1]) {
                        ("Sec", "Tan") => Some(c("Sec", vec![u])),
                        ("Cot", "Csc") => Some(neg(c("Csc", vec![u]))),
                        ("Sech", "Tanh") => Some(neg(c("Sech", vec![u]))),
                        _ => None,
                    };
                    if let Some(r) = r {
                        return Ok(Some(self.ev(times(vec![r, inv(al)]))?));
                    }
                }
            }
            return Ok(None);
        }
        let f = match e.head_name() {
            Some(f) if a.len() == 1 => f,
            _ => return Ok(None),
        };
        let u = a[0].clone();
        let (al, _) = match self.linear(&u)? {
            Some(l) => l,
            None => return Ok(None),
        };
        let r = match f {
            "Sin" => neg(c("Cos", vec![u])),
            "Cos" => c("Sin", vec![u]),
            "Tan" => neg(c("Log", vec![c("Cos", vec![u])])),
            "Cot" => c("Log", vec![c("Sin", vec![u])]),
            "Sec" => c("Log", vec![plus(vec![c("Sec", vec![u.clone()]), c("Tan", vec![u])])]),
            "Csc" => neg(c("Log", vec![plus(vec![c("Csc", vec![u.clone()]), c("Cot", vec![u])])])),
            "Sinh" => c("Cosh", vec![u]),
            "Cosh" => c("Sinh", vec![u]),
            "Tanh" => c("Log", vec![c("Cosh", vec![u])]),
            "Coth" => c("Log", vec![c("Sinh", vec![u])]),
            "Log" => plus(vec![times(vec![u.clone(), c("Log", vec![u.clone()])]), neg(u)]),
            "ArcTan" => plus(vec![
                times(vec![u.clone(), c("ArcTan", vec![u.clone()])]),
                times(vec![num::rat(num::ib(-1), num::ib(2)), c("Log", vec![plus(vec![Expr::int(1), pow(u, Expr::int(2))])])]),
            ]),
            "ArcSin" => plus(vec![
                times(vec![u.clone(), c("ArcSin", vec![u.clone()])]),
                c("Sqrt", vec![plus(vec![Expr::int(1), neg(pow(u, Expr::int(2)))])]),
            ]),
            "ArcCos" => plus(vec![
                times(vec![u.clone(), c("ArcCos", vec![u.clone()])]),
                neg(c("Sqrt", vec![plus(vec![Expr::int(1), neg(pow(u, Expr::int(2)))])])),
            ]),
            _ => return Ok(None),
        };
        let _ = x;
        Ok(Some(self.ev(times(vec![r, inv(al)]))?))
    }

    // -----------------------------------------------------------------
    // Rational functions
    // -----------------------------------------------------------------

    fn rational(&mut self, e: &Expr) -> R<Option<Expr>> {
        let vars = super::poly::vars_of(&[e], true);
        if !vars.contains(&self.x) || vars.iter().any(|v| *v != self.x && v.contains(&self.x)) {
            return Ok(None);
        }
        if vars.len() == 1 {
            return self.rational_exact(e);
        }
        self.rational_symbolic(e)
    }

    fn rational_exact(&mut self, e: &Expr) -> R<Option<Expr>> {
        let x = self.x.clone();
        let (_, n, d) = match super::ratfun::num_den(e) {
            Ok(v) => v,
            Err(_) => return Ok(None),
        };
        if !n.is_exact() || !d.is_exact() {
            return Ok(None);
        }
        let q = |p: &super::poly::Poly| -> Vec<RBig> { p.coeffs_in(0).iter().map(|c0| num::to_rat(&c0.const_val()).unwrap()).collect() };
        let (nq, dq) = (q(&n), q(&d));
        let to_e = |p: &[RBig]| -> Expr { plus(p.iter().enumerate().map(|(i, c0)| times(vec![num::mk_rat(c0.clone()), pow(x.clone(), Expr::int(i as i64))])).collect()) };
        if dq.len() <= 1 {
            // a polynomial
            let terms: Vec<Expr> = nq
                .iter()
                .enumerate()
                .map(|(i, c0)| times(vec![num::mk_rat(c0.clone() / dq[0].clone()), pow(x.clone(), Expr::int(i as i64 + 1)), num::rat(num::ib(1), num::ib(i as i64 + 1))]))
                .collect();
            return Ok(Some(self.ev(plus(terms))?));
        }
        let res = apart::apart(&nq, &dq);
        let mut parts = Vec::new();
        for (i, c0) in res.poly_part.iter().enumerate() {
            parts.push(times(vec![num::mk_rat(c0.clone()), pow(x.clone(), Expr::int(i as i64 + 1)), num::rat(num::ib(1), num::ib(i as i64 + 1))]));
        }
        for (b, p, m) in &res.terms {
            let m = *m as i64;
            match p.len() {
                2 => {
                    // b0 / (al x + be)^m
                    let pe = self.ev(to_e(p))?;
                    let al = num::mk_rat(p[1].clone());
                    let b0 = num::mk_rat(b[0].clone());
                    let t = if m == 1 {
                        times(vec![b0, inv(al), c("Log", vec![pe])])
                    } else {
                        times(vec![b0, inv(al), pow(pe, Expr::int(1 - m)), num::rat(num::ib(1), num::ib(1 - m))])
                    };
                    parts.push(t);
                }
                3 => {
                    // (b1 x + b0) / (al Q)^m with Q = x^2 + P x + S
                    let al = p[2].clone();
                    let pp = num::mk_rat(p[1].clone() / al.clone());
                    let ss = num::mk_rat(p[0].clone() / al.clone());
                    let b0 = num::mk_rat(b.first().cloned().unwrap_or(RBig::ZERO));
                    let b1 = num::mk_rat(b.get(1).cloned().unwrap_or(RBig::ZERO));
                    let qe = self.ev(plus(vec![pow(x.clone(), Expr::int(2)), times(vec![pp.clone(), x.clone()]), ss.clone()]))?;
                    let j = self.quad_term(&b1, &b0, &pp, &ss, &qe, m)?;
                    parts.push(times(vec![pow(num::mk_rat(al), Expr::int(-m)), j]));
                }
                _ => return Ok(None),
            }
        }
        Ok(Some(self.ev(plus(parts))?))
    }

    /// Integral of (b1 x + b0)/Q^m, Q = x^2 + P x + S irreducible.
    fn quad_term(&mut self, b1: &Expr, b0: &Expr, pp: &Expr, ss: &Expr, q: &Expr, m: i64) -> R<Expr> {
        let x = self.x.clone();
        // b1 x + b0 = b1/2 (2x + P) + (b0 - b1 P/2)
        let lin = plus(vec![times(vec![Expr::int(2), x.clone()]), pp.clone()]);
        let first = if m == 1 {
            c("Log", vec![q.clone()])
        } else {
            neg(times(vec![inv(Expr::int(m - 1)), pow(q.clone(), Expr::int(1 - m))]))
        };
        let rest = self.ev(plus(vec![b0.clone(), neg(times(vec![b1.clone(), pp.clone(), half()]))]))?;
        let delta = self.ev(plus(vec![times(vec![Expr::int(4), ss.clone()]), neg(pow(pp.clone(), Expr::int(2)))]))?;
        let im = self.quad_inv(&lin, &delta, q, m)?;
        self.ev(plus(vec![times(vec![b1.clone(), half(), first]), times(vec![rest, im])]))
    }

    /// Integral of 1/Q^m with Delta = 4S - P^2.
    fn quad_inv(&mut self, lin: &Expr, delta: &Expr, q: &Expr, m: i64) -> R<Expr> {
        if m == 1 {
            let dv = arith::nvalue(self.k, delta)?;
            return self.ev(match dv {
                Some(d) if d < 0.0 => {
                    let sd = c("Sqrt", vec![neg(delta.clone())]);
                    times(vec![
                        inv(sd.clone()),
                        plus(vec![c("Log", vec![plus(vec![lin.clone(), neg(sd.clone())])]), neg(c("Log", vec![plus(vec![lin.clone(), sd])]))]),
                    ])
                }
                _ => {
                    let sd = c("Sqrt", vec![delta.clone()]);
                    times(vec![Expr::int(2), inv(sd.clone()), c("ArcTan", vec![times(vec![lin.clone(), inv(sd)])])])
                }
            });
        }
        let prev = self.quad_inv(lin, delta, q, m - 1)?;
        let mm = Expr::int(m - 1);
        self.ev(plus(vec![
            times(vec![lin.clone(), inv(times(vec![mm.clone(), delta.clone(), pow(q.clone(), mm.clone())]))]),
            times(vec![Expr::int(2 * (2 * m - 3)), inv(times(vec![mm, delta.clone()])), prev]),
        ]))
    }

    /// Rational functions with symbolic coefficients and a denominator of degree <= 2.
    fn rational_symbolic(&mut self, e: &Expr) -> R<Option<Expr>> {
        let x = self.x.clone();
        let t = algebra::together(self.k, e)?;
        let n = self.ev(c("Numerator", vec![t.clone()]))?;
        let d = self.ev(c("Denominator", vec![t]))?;
        let d = algebra::expand(self.k, &d)?;
        let dl = self.ev(c("CoefficientList", vec![d.clone(), x.clone()]))?;
        if !dl.is_list() || dl.args().iter().any(|q| !self.free(q)) {
            return Ok(None);
        }
        let dc = dl.args().to_vec();
        if dc.len() < 2 || dc.len() > 3 {
            return Ok(None);
        }
        let quot = self.ev(c("PolynomialQuotient", vec![n.clone(), d.clone(), x.clone()]))?;
        let rem = self.ev(c("PolynomialRemainder", vec![n, d.clone(), x.clone()]))?;
        if quot.has_head("PolynomialQuotient") {
            return Ok(None);
        }
        let qi = if num::is_zero(&quot) { Expr::int(0) } else {
            match self.integ(&quot)? {
                Some(v) => v,
                None => return Ok(None),
            }
        };
        let r = if dc.len() == 2 {
            // r / (p1 x + p0)
            times(vec![rem, inv(dc[1].clone()), c("Log", vec![d])])
        } else {
            // (r1 x + r0) / (p2 x^2 + p1 x + p0)
            let rl = self.ev(c("CoefficientList", vec![rem, x.clone()]))?;
            let r0 = rl.args().first().cloned().unwrap_or_else(|| Expr::int(0));
            let r1 = rl.args().get(1).cloned().unwrap_or_else(|| Expr::int(0));
            let p2 = dc[2].clone();
            let pp = self.ev(times(vec![dc[1].clone(), inv(p2.clone())]))?;
            let ss = self.ev(times(vec![dc[0].clone(), inv(p2.clone())]))?;
            let qe = self.ev(times(vec![d, inv(p2.clone())]))?;
            let j = self.quad_term(&r1, &r0, &pp, &ss, &qe, 1)?;
            times(vec![inv(p2), j])
        };
        Ok(Some(self.ev(plus(vec![qi, r]))?))
    }

    // -----------------------------------------------------------------
    // Substitution: integrand = g(u) u'
    // -----------------------------------------------------------------

    fn candidates(&self, e: &Expr, out: &mut Vec<Expr>) {
        if let Expr::Fn(n) = e {
            for a in &n.args {
                if a.contains(&self.x) && *a != self.x && !out.contains(a) {
                    out.push(a.clone());
                }
                self.candidates(a, out);
            }
        }
    }

    fn substitution(&mut self, e: &Expr) -> R<Option<Expr>> {
        let mut cands = Vec::new();
        self.candidates(e, &mut cands);
        if e.contains(&self.x) && *e != self.x && !cands.contains(e) {
            // e itself as a factor of a product, e.g. u^n u'
        }
        cands.sort_by_key(|u| std::cmp::Reverse(crate::algebra::solve::leaf_count(u)));
        let uvar = Expr::Sym(intern(&format!("Integrate$u{}", self.depth)));
        for u in cands {
            if u.is_numeric_atom() || self.linear(&u)?.is_some() {
                continue;
            }
            let du = self.d(&u)?;
            if num::is_zero(&du) {
                continue;
            }
            let q = self.ev(times(vec![e.clone(), inv(du)]))?;
            let q = algebra::together(self.k, &q)?;
            let q2 = self.ev(c("ReplaceAll", vec![q, c("Rule", vec![u.clone(), uvar.clone()])]))?;
            if !self.free(&q2) {
                continue;
            }
            if let Some(f) = self.sub(&q2, &uvar)? {
                let back = self.ev(c("ReplaceAll", vec![f, c("Rule", vec![uvar.clone(), u.clone()])]))?;
                return Ok(Some(back));
            }
        }
        Ok(None)
    }

    // -----------------------------------------------------------------
    // Integration by parts
    // -----------------------------------------------------------------

    fn is_poly(&self, e: &Expr) -> bool {
        if self.free(e) || *e == self.x {
            return true;
        }
        if e.has_head("Plus") || e.has_head("Times") {
            return e.args().iter().all(|a| self.is_poly(a));
        }
        e.has_head("Power") && e.args().len() == 2 && e.args()[1].as_i64().is_some_and(|n| n > 0) && self.is_poly(&e.args()[0])
    }

    fn by_parts(&mut self, e: &Expr) -> R<Option<Expr>> {
        let factors: Vec<Expr> = if e.has_head("Times") { e.args().to_vec() } else { vec![e.clone()] };
        // a factor to differentiate: Log, inverse trig, or a power of Log
        let is_inverse = |f: &Expr| -> bool {
            matches!(f.head_name(), Some("Log") | Some("ArcTan") | Some("ArcSin") | Some("ArcCos") | Some("ArcSinh") | Some("ArcTanh"))
                || (f.has_head("Power") && f.args()[0].has_head("Log") && f.args()[1].as_i64().is_some_and(|n| n > 0))
        };
        if let Some(i) = factors.iter().position(is_inverse) {
            let g = factors[i].clone();
            let rest: Vec<Expr> = factors.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, f)| f.clone()).collect();
            let p = self.ev(times(rest))?;
            let laurent = p.has_head("Power") && p.args()[0] == self.x && p.args()[1].is_number() && p.args()[1].as_i64() != Some(-1)
                || (p.has_head("Times") && p.args().len() == 2 && self.free(&p.args()[0]) && p.args()[1].has_head("Power") && p.args()[1].args()[0] == self.x && p.args()[1].args()[1].is_number() && p.args()[1].args()[1].as_i64() != Some(-1));
            if self.is_poly(&p) || laurent {
                // integral of p g = Q g - integral of Q g'
                let q = match self.integ(&p)? {
                    Some(q) => q,
                    None => return Ok(None),
                };
                let dg = self.d(&g)?;
                let inner = self.ev(times(vec![q.clone(), dg]))?;
                let inner = algebra::together(self.k, &inner)?;
                return Ok(match self.integ(&inner)? {
                    Some(v) => Some(self.ev(plus(vec![times(vec![q, g]), neg(v)]))?),
                    None => None,
                });
            }
        }
        // polynomial times E^(a x + b) Sin[c x + d] (or Cos)
        if factors.len() >= 3 {
            let ie = factors.iter().position(|f| f.has_head("Power") && f.args()[0].is_sym("E"));
            let it = factors.iter().position(|f| f.has_head("Sin") || f.has_head("Cos"));
            if let (Some(ie), Some(it)) = (ie, it) {
                let h = times(vec![factors[ie].clone(), factors[it].clone()]);
                let rest: Vec<Expr> = factors.iter().enumerate().filter(|(j, _)| *j != ie && *j != it).map(|(_, f)| f.clone()).collect();
                let p = self.ev(times(rest))?;
                if self.is_poly(&p) && !self.free(&p) {
                    if let Some(hi) = self.exp_trig(&h)? {
                        let dp = self.d(&p)?;
                        let inner = self.ev(times(vec![dp, hi.clone()]))?;
                        let inner = algebra::expand(self.k, &inner)?;
                        return Ok(match self.integ(&inner)? {
                            Some(v) => Some(self.ev(plus(vec![times(vec![p, hi]), neg(v)]))?),
                            None => None,
                        });
                    }
                }
            }
        }
        // polynomial times Sin, Cos, Sinh, Cosh or an exponential of a linear argument
        if factors.len() >= 2 {
            for i in 0..factors.len() {
                let h = &factors[i];
                let ok = match h.head_name() {
                    Some("Sin") | Some("Cos") | Some("Sinh") | Some("Cosh") => self.linear(&h.args()[0])?.is_some(),
                    Some("Power") => self.free(&h.args()[0]) && self.linear(&h.args()[1])?.is_some(),
                    _ => false,
                };
                if !ok {
                    continue;
                }
                let rest: Vec<Expr> = factors.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, f)| f.clone()).collect();
                let p = self.ev(times(rest))?;
                if !self.is_poly(&p) {
                    continue;
                }
                let hi = match self.table(h)? {
                    Some(v) => v,
                    None => continue,
                };
                // integral of p h = p H - integral of p' H
                let dp = self.d(&p)?;
                let inner = self.ev(times(vec![dp, hi.clone()]))?;
                let inner = algebra::expand(self.k, &inner)?;
                return Ok(match self.integ(&inner)? {
                    Some(v) => Some(self.ev(plus(vec![times(vec![p, hi]), neg(v)]))?),
                    None => None,
                });
            }
        }
        Ok(None)
    }

    /// Products of Sin and Cos of linear arguments (with other factors)
    /// rewritten as sums: Sin[a] Cos[b] = (Sin[a + b] + Sin[a - b])/2 and so on.
    fn product_to_sum(&mut self, e: &Expr) -> R<Option<Expr>> {
        if !e.has_head("Times") && !e.has_head("Power") {
            return Ok(None);
        }
        let factors: Vec<Expr> = if e.has_head("Times") { e.args().to_vec() } else { vec![e.clone()] };
        let mut trig: Vec<(bool, Expr)> = Vec::new(); // (is_sin, argument)
        let mut rest = Vec::new();
        for f in factors {
            let (base, n) = if f.has_head("Power") && f.args()[1].as_i64().is_some_and(|n| n > 0 && n <= 8) {
                (f.args()[0].clone(), f.args()[1].as_i64().unwrap() as usize)
            } else {
                (f.clone(), 1)
            };
            if (base.has_head("Sin") || base.has_head("Cos")) && self.linear(&base.args()[0])?.is_some() {
                for _ in 0..n {
                    trig.push((base.has_head("Sin"), base.args()[0].clone()));
                }
            } else {
                rest.push(f);
            }
        }
        if trig.len() < 2 || trig.len() > 10 {
            return Ok(None);
        }
        // a sum of (coefficient, is_sin, argument) terms, multiplied out factor by factor
        let mut terms: Vec<(Expr, bool, Expr)> = vec![(Expr::int(1), trig[0].0, trig[0].1.clone())];
        for (s2, b) in &trig[1..] {
            let mut next = Vec::new();
            for (cf, s1, a) in &terms {
                let h = times(vec![half(), cf.clone()]);
                let sum = self.ev(plus(vec![a.clone(), b.clone()]))?;
                let dif = self.ev(plus(vec![a.clone(), neg(b.clone())]))?;
                match (s1, s2) {
                    (true, true) => {
                        next.push((h.clone(), false, dif));
                        next.push((neg(h), false, sum));
                    }
                    (false, false) => {
                        next.push((h.clone(), false, dif));
                        next.push((h, false, sum));
                    }
                    (true, false) => {
                        next.push((h.clone(), true, sum));
                        next.push((h, true, dif));
                    }
                    (false, true) => {
                        next.push((h.clone(), true, sum));
                        next.push((neg(h), true, dif));
                    }
                }
            }
            terms = next;
        }
        let sum = plus(terms.into_iter().map(|(cf, sn, a)| times(vec![cf, c(if sn { "Sin" } else { "Cos" }, vec![a])])).collect());
        rest.push(sum);
        let v = self.ev(times(rest))?;
        Ok(Some(algebra::expand(self.k, &v)?))
    }

    /// A rational function of E^(a x): substitute w = E^(a x), dx = dw/(a w).
    fn exp_rational(&mut self, e: &Expr) -> R<Option<Expr>> {
        let x = self.x.clone();
        let mut exps = Vec::new();
        fn collect(e: &Expr, x: &Expr, out: &mut Vec<Expr>) -> bool {
            if e.has_head("Power") && e.args()[0].is_sym("E") && e.args()[1].contains(x) {
                out.push(e.args()[1].clone());
                return true;
            }
            if let Expr::Fn(n) = e {
                let mut ok = true;
                for a in &n.args {
                    ok &= collect(a, x, out);
                }
                return ok;
            }
            true
        }
        collect(e, &x, &mut exps);
        if exps.is_empty() {
            return Ok(None);
        }
        // the slopes must be rational multiples of the first
        let mut slopes = Vec::new();
        for u in &exps {
            match self.linear(u)? {
                Some((a, b)) if num::is_exact_zero(&b) => slopes.push(a),
                _ => return Ok(None),
            }
        }
        let a0 = slopes[0].clone();
        let mut ks = Vec::new();
        for a in &slopes {
            let q = self.ev(times(vec![a.clone(), inv(a0.clone())]))?;
            if !matches!(q, Expr::Int(_) | Expr::Rat(_)) {
                return Ok(None);
            }
            ks.push(q);
        }
        // a common base E^(a x / d) so that every power is an integer power of w
        let den = ks.iter().map(|q| self.ev(c("Denominator", vec![q.clone()]))).collect::<R<Vec<_>>>()?;
        let mut d = 1i64;
        for q in den {
            let v = q.as_i64().unwrap_or(1);
            d = d / gcd(d, v) * v;
        }
        let mut base = self.ev(times(vec![a0, num::rat(num::ib(1), num::ib(d))]))?;
        if crate::builtins::arith::nvalue(self.k, &base)?.is_some_and(|v| v < 0.0) {
            // prefer w = E^x to w = E^(-x)
            base = self.ev(neg(base))?;
            d = -d;
        }
        let w = Expr::Sym(intern(&format!("Integrate$e{}", self.depth)));
        let mut g = e.clone();
        for (u, q) in exps.iter().zip(&ks) {
            let pw = self.ev(times(vec![q.clone(), Expr::int(d)]))?;
            g = crate::ode::system::subst(&g, &pow(Expr::sym("E"), u.clone()), &pow(w.clone(), pw));
        }
        let g = self.ev(times(vec![g, inv(times(vec![base.clone(), w.clone()]))]))?;
        if g.contains(&x) {
            return Ok(None);
        }
        let g = algebra::together(self.k, &g)?;
        let iw = match self.sub(&g, &w)? {
            Some(v) => v,
            None => return Ok(None),
        };
        let bx = self.ev(times(vec![base.clone(), x]))?;
        let iw = crate::ode::system::subst(&iw, &c("Log", vec![w.clone()]), &bx);
        let back = pow(Expr::sym("E"), bx);
        Ok(Some(self.ev(c("ReplaceAll", vec![iw, c("Rule", vec![w, back])]))?))
    }

    /// E^(a x + b) Sin[c x + d] and E^(...) Cos[...]
    fn exp_trig(&mut self, e: &Expr) -> R<Option<Expr>> {
        if !e.has_head("Times") || e.args().len() != 2 {
            return Ok(None);
        }
        let (mut ex, mut tr) = (e.args()[0].clone(), e.args()[1].clone());
        if !ex.has_head("Power") {
            std::mem::swap(&mut ex, &mut tr);
        }
        if !(ex.has_head("Power") && ex.args()[0].is_sym("E")) || !(tr.has_head("Sin") || tr.has_head("Cos")) {
            return Ok(None);
        }
        let (a, _) = match self.linear(&ex.args()[1])? {
            Some(l) => l,
            None => return Ok(None),
        };
        let u = tr.args()[0].clone();
        let (b, _) = match self.linear(&u)? {
            Some(l) => l,
            None => return Ok(None),
        };
        let (s, co) = (c("Sin", vec![u.clone()]), c("Cos", vec![u]));
        let num_ = if tr.has_head("Sin") {
            plus(vec![times(vec![a.clone(), s]), neg(times(vec![b.clone(), co]))])
        } else {
            plus(vec![times(vec![a.clone(), co]), times(vec![b.clone(), s])])
        };
        let den = plus(vec![pow(a, Expr::int(2)), pow(b, Expr::int(2))]);
        Ok(Some(self.ev(times(vec![ex, num_, inv(den)]))?))
    }

    // -----------------------------------------------------------------
    // Powers of trigonometric functions
    // -----------------------------------------------------------------

    /// Split e into Sin[u]^m Cos[u]^n for one linear u.
    fn sin_cos_powers(&mut self, e: &Expr) -> R<Option<(Expr, i64, i64)>> {
        let factors: Vec<Expr> = if e.has_head("Times") { e.args().to_vec() } else { vec![e.clone()] };
        let mut u: Option<Expr> = None;
        let (mut m, mut n) = (0i64, 0i64);
        for f in factors {
            let (base, p) = if f.has_head("Power") && f.args().len() == 2 { (f.args()[0].clone(), f.args()[1].as_i64()) } else { (f.clone(), Some(1)) };
            let p = match p {
                Some(p) if p != 0 => p,
                _ => return Ok(None),
            };
            let (which, p) = match base.head_name() {
                Some("Sin") => (0, p),
                Some("Cos") => (1, p),
                Some("Csc") => (0, -p),
                Some("Sec") => (1, -p),
                _ => return Ok(None),
            };
            let arg = base.args()[0].clone();
            match &u {
                None => u = Some(arg),
                Some(v) if *v == arg => {}
                _ => return Ok(None),
            }
            if which == 0 {
                m += p
            } else {
                n += p
            }
        }
        Ok(u.map(|u| (u, m, n)))
    }

    fn trig_powers(&mut self, e: &Expr) -> R<Option<Expr>> {
        // Tan[u]^n and Sec[u]^n
        if e.has_head("Power") && e.args().len() == 2 {
            if let (Some(n), Some(f)) = (e.args()[1].as_i64(), e.args()[0].head_name()) {
                if n >= 2 && (f == "Tan" || f == "Sec") {
                    let u = e.args()[0].args()[0].clone();
                    if let Some((a, _)) = self.linear(&u)? {
                        let (t, s) = (c("Tan", vec![u.clone()]), c("Sec", vec![u.clone()]));
                        let lower = self.ev(pow(e.args()[0].clone(), Expr::int(n - 2)))?;
                        let rest = match self.integ(&lower)? {
                            Some(v) => v,
                            None => return Ok(None),
                        };
                        let nn = Expr::int(n - 1);
                        let r = if f == "Tan" {
                            // tan^n = tan^(n-1)/((n-1) a) - integral of tan^(n-2)
                            plus(vec![times(vec![pow(t, nn.clone()), inv(times(vec![nn, a]))]), neg(rest)])
                        } else {
                            if n == 2 {
                                return Ok(None);
                            }
                            // sec^n = sec^(n-2) tan/((n-1) a) + (n-2)/(n-1) integral of sec^(n-2)
                            plus(vec![
                                times(vec![pow(s, Expr::int(n - 2)), t, inv(times(vec![nn.clone(), a]))]),
                                times(vec![num::rat(num::ib(n - 2), num::ib(n - 1)), rest]),
                            ])
                        };
                        return Ok(Some(self.ev(r)?));
                    }
                }
            }
        }
        let (u, m, n) = match self.sin_cos_powers(e)? {
            Some(v) => v,
            None => return Ok(None),
        };
        let negative = m < 0 || n < 0;
        if !negative && m + n < 2 && !(m == 1 && n == 1) {
            return Ok(None);
        }
        let (a, _) = match self.linear(&u)? {
            Some(l) => l,
            None => return Ok(None),
        };
        if negative && m % 2 == 0 && n % 2 == 0 {
            // Sec[u]^k and Csc[u]^k alone; other even mixtures are not handled
            if m == 0 && n == -2 {
                return Ok(Some(self.ev(times(vec![inv(a), c("Tan", vec![u])]))?));
            }
            if n == 0 && m == -2 {
                return Ok(Some(self.ev(times(vec![neg(inv(a)), c("Cot", vec![u])]))?));
            }
            if m == 0 && n < -2 {
                return self.integ(&pow(c("Sec", vec![u]), Expr::int(-n)));
            }
            return Ok(None);
        }
        let w = Expr::Sym(intern(&format!("Integrate$w{}", self.depth)));
        let (s, co) = (c("Sin", vec![u.clone()]), c("Cos", vec![u.clone()]));
        if m.rem_euclid(2) == 1 || n.rem_euclid(2) == 1 {
            // odd power: substitute w = Cos[u] (or Sin[u])
            let (poly, back, sign) = if m.rem_euclid(2) == 1 {
                (times(vec![pow(plus(vec![Expr::int(1), neg(pow(w.clone(), Expr::int(2)))]), Expr::int((m - 1) / 2)), pow(w.clone(), Expr::int(n))]), co, -1)
            } else {
                (times(vec![pow(w.clone(), Expr::int(m)), pow(plus(vec![Expr::int(1), neg(pow(w.clone(), Expr::int(2)))]), Expr::int((n - 1) / 2))]), s, 1)
            };
            let poly = self.ev(poly)?;
            let poly = algebra::expand(self.k, &poly)?;
            let iw = match self.sub(&poly, &w)? {
                Some(v) => v,
                None => return Ok(None),
            };
            let r = self.ev(c("ReplaceAll", vec![iw, c("Rule", vec![w, back])]))?;
            return Ok(Some(self.ev(times(vec![Expr::int(sign), inv(a), r]))?));
        }
        // both even: reduction formulas
        let mn = Expr::int(m + n);
        if m >= 2 {
            let lower = self.ev(times(vec![pow(s.clone(), Expr::int(m - 2)), pow(co.clone(), Expr::int(n))]))?;
            let rest = match self.integ(&lower)? {
                Some(v) => v,
                None => return Ok(None),
            };
            let r = plus(vec![
                neg(times(vec![pow(s, Expr::int(m - 1)), pow(co, Expr::int(n + 1)), inv(times(vec![a, mn.clone()]))])),
                times(vec![num::rat(num::ib(m - 1), num::ib(m + n)), rest]),
            ]);
            return Ok(Some(self.ev(r)?));
        }
        let lower = self.ev(pow(co.clone(), Expr::int(n - 2)))?;
        let rest = match self.integ(&lower)? {
            Some(v) => v,
            None => return Ok(None),
        };
        let r = plus(vec![
            times(vec![pow(co, Expr::int(n - 1)), s, inv(times(vec![a, Expr::int(n)]))]),
            times(vec![num::rat(num::ib(n - 1), num::ib(n)), rest]),
        ]);
        Ok(Some(self.ev(r)?))
    }

    // -----------------------------------------------------------------
    // Square roots of quadratics
    // -----------------------------------------------------------------

    fn sqrt_quadratic(&mut self, e: &Expr) -> R<Option<Expr>> {
        if !(e.has_head("Power") && e.args().len() == 2) {
            return Ok(None);
        }
        let (q, p) = (&e.args()[0], &e.args()[1]);
        let half_pow = match p {
            Expr::Rat(r) if r.denominator() == &num::UBig::from(2u8) => r.numerator().clone(),
            _ => return Ok(None),
        };
        let x = self.x.clone();
        let cl = self.ev(c("CoefficientList", vec![q.clone(), x.clone()]))?;
        if !cl.is_list() || cl.args().len() != 3 || cl.args().iter().any(|t| !self.free(t)) {
            return Ok(None);
        }
        let (s0, q1, p2) = (cl.args()[0].clone(), cl.args()[1].clone(), cl.args()[2].clone());
        if !num::is_zero(&q1) {
            // complete the square: x = y - q1/(2 p2)
            let shift = self.ev(times(vec![q1.clone(), inv(times(vec![Expr::int(2), p2.clone()]))]))?;
            let y = Expr::Sym(intern(&format!("Integrate$y{}", self.depth)));
            let s1 = self.ev(plus(vec![s0, neg(times(vec![pow(q1, Expr::int(2)), inv(times(vec![Expr::int(4), p2.clone()]))]))]))?;
            let qy = self.ev(plus(vec![times(vec![p2, pow(y.clone(), Expr::int(2))]), s1]))?;
            let ey = self.ev(pow(qy, p.clone()))?;
            let iy = match self.sub(&ey, &y)? {
                Some(v) => v,
                None => return Ok(None),
            };
            return Ok(Some(self.ev(c("ReplaceAll", vec![iy, c("Rule", vec![y, plus(vec![x, shift])])]))?));
        }
        let pv = arith::nvalue(self.k, &p2)?;
        let sv = arith::nvalue(self.k, &s0)?;
        let (pv, sv) = match (pv, sv) {
            (Some(a), Some(b)) => (a, b),
            _ => return Ok(None),
        };
        // integral of (s + p x^2)^(-1/2)
        let base = if pv < 0.0 && sv > 0.0 {
            times(vec![inv(c("Sqrt", vec![neg(p2.clone())])), c("ArcSin", vec![times(vec![x.clone(), c("Sqrt", vec![times(vec![neg(p2.clone()), inv(s0.clone())])])])])])
        } else if pv > 0.0 && sv > 0.0 {
            times(vec![inv(c("Sqrt", vec![p2.clone()])), c("ArcSinh", vec![times(vec![x.clone(), c("Sqrt", vec![times(vec![p2.clone(), inv(s0.clone())])])])])])
        } else if pv > 0.0 {
            times(vec![inv(c("Sqrt", vec![p2.clone()])), c("Log", vec![plus(vec![times(vec![x.clone(), c("Sqrt", vec![p2.clone()])]), c("Sqrt", vec![q.clone()])])])])
        } else {
            return Ok(None);
        };
        match half_pow.to_string().as_str() {
            "-1" => Ok(Some(self.ev(base)?)),
            "1" => {
                // x/2 Sqrt[q] + s/2 * base
                Ok(Some(self.ev(plus(vec![times(vec![half(), x, c("Sqrt", vec![q.clone()])]), times(vec![half(), s0, base])]))?))
            }
            _ => Ok(None),
        }
    }
}

// ---------------------------------------------------------------------------
// Entry points
// ---------------------------------------------------------------------------

/// Antiderivative of e in x, if one is found.
pub fn antiderivative(k: &mut Kernel, e: &Expr, x: &Expr) -> R<Option<Expr>> {
    let e = k.eval(e)?;
    let mut ig = Integrator { k, x: x.clone(), depth: 0 };
    ig.integ(&e)
}

/// Real poles of a rational integrand strictly inside (a, b) or at the ends.
fn has_pole(k: &mut Kernel, e: &Expr, x: &Expr, a: f64, b: f64) -> R<bool> {
    let t = algebra::together(k, e)?;
    let d = k.eval(&c("Denominator", vec![t]))?;
    if !d.contains(x) {
        return Ok(false);
    }
    let vars = super::poly::vars_of(&[&d], false);
    if vars.len() != 1 || vars[0] != *x {
        return Ok(false);
    }
    let p = match super::poly::to_poly(&d, &vars) {
        Some(p) => p,
        None => return Ok(false),
    };
    let cs: Option<Vec<f64>> = p.coeffs_in(0).iter().map(|q| num::num_f64(&q.const_val())).collect();
    let cs = match cs {
        Some(v) => v,
        None => return Ok(false),
    };
    let (lo, hi) = (a.min(b), a.max(b));
    Ok(super::roots::poly_roots(&cs).iter().any(|z| z.im == 0.0 && z.re >= lo - 1e-12 && z.re <= hi + 1e-12))
}

pub fn integrate_builtin(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() < 2 {
        return Ok(None);
    }
    if a[0].is_list() {
        let mut out = Vec::new();
        for f in a[0].args() {
            let mut args = vec![f.clone()];
            args.extend(a[1..].iter().cloned());
            match integrate_builtin(k, &c("Integrate", args))? {
                Some(v) => out.push(v),
                None => return Ok(None),
            }
        }
        return Ok(Some(Expr::list(out)));
    }
    let mut cur = a[0].clone();
    // multiple integrals: the last variable is integrated first
    for spec in a[1..].iter().rev() {
        if spec.is_list() && spec.args().len() == 3 {
            let (x, lo, hi) = (&spec.args()[0], &spec.args()[1], &spec.args()[2]);
            cur = match definite(k, &cur, x, lo, hi)? {
                Some(v) => v,
                None => return Ok(None),
            };
        } else {
            if spec.is_number() {
                return Ok(None);
            }
            cur = match antiderivative(k, &cur, spec)? {
                Some(v) => algebra::simplify(k, &v)?,
                None => return Ok(None),
            };
        }
    }
    Ok(Some(cur))
}

fn definite(k: &mut Kernel, f: &Expr, x: &Expr, lo: &Expr, hi: &Expr) -> R<Option<Expr>> {
    let (lov, hiv) = (arith::nvalue(k, lo)?, arith::nvalue(k, hi)?);
    if let (Some(a), Some(b)) = (lov, hiv) {
        if a.is_finite() && b.is_finite() && has_pole(k, f, x, a, b)? {
            k.message("Integrate", "idiv", &format!("Integral of {} does not converge on {{{}, {}}}.", crate::format::standard(f), crate::format::standard(lo), crate::format::standard(hi)));
            return Ok(None);
        }
    }
    let big_f = match antiderivative(k, f, x)? {
        Some(v) => v,
        None => return Ok(None),
    };
    let at = |k: &mut Kernel, p: &Expr, dir: &str| -> R<Option<Expr>> {
        let v = k.eval(&c(
            "Limit",
            vec![big_f.clone(), c("Rule", vec![x.clone(), p.clone()]), c("Rule", vec![Expr::sym("Direction"), Expr::string(dir)])],
        ))?;
        Ok(if v.has_head("Limit") || v.is_sym("Indeterminate") { None } else { Some(v) })
    };
    let (fb, fa) = match (at(k, hi, "FromBelow")?, at(k, lo, "FromAbove")?) {
        (Some(p), Some(q)) => (p, q),
        _ => return Ok(None),
    };
    let inf = Expr::sym("Infinity");
    if fb.contains(&inf) || fa.contains(&inf) || fb.contains(&Expr::sym("ComplexInfinity")) {
        k.message("Integrate", "idiv", &format!("Integral of {} does not converge on {{{}, {}}}.", crate::format::standard(f), crate::format::standard(lo), crate::format::standard(hi)));
        return Ok(None);
    }
    let v = k.eval(&plus(vec![fb, neg(fa)]))?;
    Ok(Some(crate::algebra::solve::tidy(k, &v)?))
}

// ---------------------------------------------------------------------------
// NIntegrate: adaptive Gauss-Kronrod (7-15)
// ---------------------------------------------------------------------------

const XGK: [f64; 8] = [
    0.991_455_371_120_812_6,
    0.949_107_912_342_758_5,
    0.864_864_423_359_769_1,
    0.741_531_185_599_394_4,
    0.586_087_235_467_691_1,
    0.405_845_151_377_397_2,
    0.207_784_955_007_898_5,
    0.0,
];
const WGK: [f64; 8] = [
    0.022_935_322_010_529_22,
    0.063_092_092_629_978_55,
    0.104_790_010_322_250_2,
    0.140_653_259_715_525_9,
    0.169_004_726_639_267_9,
    0.190_350_578_064_785_4,
    0.204_432_940_075_298_9,
    0.209_482_141_084_727_8,
];
const WG: [f64; 4] = [0.129_484_966_168_869_7, 0.279_705_391_489_276_7, 0.381_830_050_505_118_9, 0.417_959_183_673_469_4];

pub fn nintegrate_builtin(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() < 2 || !a[1..].iter().all(|r| r.is_list() && r.args().len() == 3) {
        return Ok(None);
    }
    let x = match &a[1].args()[0] {
        Expr::Sym(s) => s.clone(),
        _ => return Ok(None),
    };
    let lo = arith::to_numeric(k, &a[1].args()[1])?;
    let hi = arith::to_numeric(k, &a[1].args()[2])?;
    let lv = if lo.is_sym("Infinity") { f64::INFINITY } else if is_neg_inf(&lo) { f64::NEG_INFINITY } else { match num::num_f64(&lo) { Some(v) => v, None => return Ok(None) } };
    let hv = if hi.is_sym("Infinity") { f64::INFINITY } else if is_neg_inf(&hi) { f64::NEG_INFINITY } else { match num::num_f64(&hi) { Some(v) => v, None => return Ok(None) } };
    // a multiple integral: the inner integrals are done at each point of the
    // outer variable (the first iterator is the outermost, as in Integrate)
    let f = if a.len() > 2 {
        let mut inner = vec![a[0].clone()];
        inner.extend(a[2..].iter().cloned());
        c("NIntegrate", inner)
    } else {
        k.eval(&a[0])?
    };
    let bad = std::cell::Cell::new(false);
    // map infinite ranges to finite ones
    // t -> (x, dx/dt) for the substitution that makes the interval finite
    type Map = Box<dyn Fn(f64) -> (f64, f64)>;
    let (ta, tb, map): (f64, f64, Map) = match (lv.is_finite(), hv.is_finite()) {
        (true, true) => (lv, hv, Box::new(|t| (t, 1.0))),
        (true, false) => (0.0, 1.0, Box::new(move |t: f64| (lv + t / (1.0 - t), 1.0 / ((1.0 - t) * (1.0 - t))))),
        (false, true) => (0.0, 1.0, Box::new(move |t: f64| (hv - t / (1.0 - t), 1.0 / ((1.0 - t) * (1.0 - t))))),
        (false, false) => (-1.0, 1.0, Box::new(|t: f64| (t / (1.0 - t * t), (1.0 + t * t) / ((1.0 - t * t) * (1.0 - t * t))))),
    };
    let sign = if !hv.is_finite() || !lv.is_finite() { if hv > lv { 1.0 } else { -1.0 } } else { 1.0 };
    let evalf = |k: &mut Kernel, t: f64| -> R<f64> {
        let (xv, jac) = map(t);
        let v = k.with_var(&x, Expr::Real(xv), &mut |k| arith::to_numeric(k, &f))?;
        match num::num_f64(&v) {
            Some(y) if y.is_finite() => Ok(y * jac),
            _ => {
                bad.set(true);
                Ok(0.0)
            }
        }
    };
    let gk = |k: &mut Kernel, a: f64, b: f64| -> R<(f64, f64)> {
        let (m, h) = ((a + b) / 2.0, (b - a) / 2.0);
        let mut kr = 0.0;
        let mut g = 0.0;
        for i in 0..8 {
            if i == 7 {
                let v = evalf(k, m)?;
                kr += WGK[7] * v;
                g += WG[3] * v;
            } else {
                let v1 = evalf(k, m - h * XGK[i])?;
                let v2 = evalf(k, m + h * XGK[i])?;
                kr += WGK[i] * (v1 + v2);
                if i % 2 == 1 {
                    g += WG[i / 2] * (v1 + v2);
                }
            }
        }
        Ok((kr * h, ((kr - g) * h).abs()))
    };
    let mut pieces = vec![(ta, tb, gk(k, ta, tb)?)];
    for _ in 0..2000 {
        k.check_abort()?;
        let total: f64 = pieces.iter().map(|p| p.2 .0).sum();
        let err: f64 = pieces.iter().map(|p| p.2 .1).sum();
        if err <= 1e-10 * total.abs().max(1e-10) {
            break;
        }
        let (i, _) = pieces.iter().enumerate().max_by(|a, b| a.1 .2 .1.total_cmp(&b.1 .2 .1)).unwrap();
        let (a0, b0, _) = pieces.remove(i);
        let m = (a0 + b0) / 2.0;
        let l = gk(k, a0, m)?;
        let r = gk(k, m, b0)?;
        pieces.push((a0, m, l));
        pieces.push((m, b0, r));
    }
    if bad.get() {
        k.message("NIntegrate", "inumr", "The integrand has evaluated to non-numerical values in the region.");
        return Ok(None);
    }
    let total: f64 = pieces.iter().map(|p| p.2 .0).sum();
    let err: f64 = pieces.iter().map(|p| p.2 .1).sum();
    if err > 1e-6 * total.abs().max(1e-6) {
        k.message("NIntegrate", "slwcon", "Numerical integration converging too slowly; suspect a singularity or an oscillating integrand.");
    }
    Ok(Some(Expr::Real(sign * total)))
}

fn is_neg_inf(e: &Expr) -> bool {
    e.has_head("Times") && e.args().len() == 2 && e.args()[1].is_sym("Infinity") && num::is_neg(&e.args()[0])
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a.abs().max(1) } else { gcd(b, a % b) }
}
