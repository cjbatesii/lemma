//! Truncated power series (Taylor, Laurent, and with Log[x] terms in the
//! coefficients), Series and Normal.
//!
//! A series is sum c[k] t^(v + k) + O(t^o) where t = x - x0, or t = 1/x
//! when x0 is infinite. Arithmetic keeps track of how many terms are known,
//! so cancellation (as in Sin[x]/x) costs precision instead of giving wrong
//! terms; Series retries with more working terms when that happens.

use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::num;

fn c(h: &str, a: Vec<Expr>) -> Expr {
    Expr::call(h, a)
}

#[derive(Clone, Debug)]
pub struct Ser {
    pub v: i64,
    pub c: Vec<Expr>,
    pub o: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Point {
    Finite(Expr),
    PosInf,
    NegInf,
}

pub struct Ctx<'a> {
    pub k: &'a mut Kernel,
    pub x: Expr,
    pub at: Point,
    /// absolute working order: terms below t^order are computed
    pub order: i64,
}

impl Ser {
    fn zero(o: i64) -> Ser {
        Ser { v: o, c: vec![], o }
    }
    fn coef(&self, e: i64) -> Expr {
        if e < self.v || e >= self.o {
            return Expr::int(0);
        }
        self.c.get((e - self.v) as usize).cloned().unwrap_or_else(|| Expr::int(0))
    }
}

impl<'a> Ctx<'a> {
    /// The expression t stands for: x - x0, or 1/x.
    pub fn t_expr(&mut self) -> R<Expr> {
        match &self.at {
            Point::Finite(x0) => self.k.eval(&c("Plus", vec![self.x.clone(), c("Times", vec![Expr::int(-1), x0.clone()])])),
            _ => Ok(c("Power", vec![self.x.clone(), Expr::int(-1)])),
        }
    }

    fn simp(&mut self, e: Expr) -> R<Expr> {
        let v = self.k.eval(&e)?;
        if v.is_numeric_atom() || v.is_atom() {
            return Ok(v);
        }
        crate::builtins::algebra::together(self.k, &v)
    }

    fn is_zero(&mut self, e: &Expr) -> R<bool> {
        if e.is_numeric_atom() {
            return Ok(num::is_zero(e));
        }
        let t = crate::builtins::algebra::together(self.k, e)?;
        Ok(num::is_zero(&t))
    }

    /// Drop leading zero coefficients.
    fn trim(&mut self, mut s: Ser) -> R<Ser> {
        while !s.c.is_empty() && self.is_zero(&s.c[0])? {
            s.c.remove(0);
            s.v += 1;
        }
        if s.c.is_empty() {
            s.v = s.o;
        }
        Ok(s)
    }

    fn constant(&mut self, e: Expr) -> R<Ser> {
        let o = self.order.max(1);
        let s = Ser { v: 0, c: vec![e], o };
        self.trim(s)
    }

    /// A series known to be zero only to its precision: forces a retry
    /// with more terms.
    fn unknown(&self) -> Ser {
        Ser::zero(-1_000_000)
    }

    fn add(&mut self, a: &Ser, b: &Ser) -> R<Ser> {
        let o = a.o.min(b.o);
        let v = a.v.min(b.v).min(o);
        let mut cs = Vec::new();
        for e in v..o {
            cs.push(self.simp(c("Plus", vec![a.coef(e), b.coef(e)]))?);
        }
        self.trim(Ser { v, c: cs, o })
    }

    fn scale(&mut self, a: &Ser, f: &Expr) -> R<Ser> {
        let mut cs = Vec::new();
        for x in &a.c {
            cs.push(self.simp(c("Times", vec![x.clone(), f.clone()]))?);
        }
        self.trim(Ser { v: a.v, c: cs, o: a.o })
    }

    fn mul(&mut self, a: &Ser, b: &Ser) -> R<Ser> {
        let v = a.v + b.v;
        let o = (a.o + b.v).min(b.o + a.v).min(self.order);
        let mut cs = Vec::new();
        for e in v..o {
            let mut terms = Vec::new();
            for (i, ai) in a.c.iter().enumerate() {
                let j = e - v - i as i64;
                if j < 0 {
                    break;
                }
                if let Some(bj) = b.c.get(j as usize) {
                    terms.push(c("Times", vec![ai.clone(), bj.clone()]));
                }
            }
            cs.push(self.simp(c("Plus", terms))?);
        }
        self.trim(Ser { v, c: cs, o })
    }

    /// Split a trimmed series as c0 t^v (1 + u) with u of valuation >= 1.
    fn split(&mut self, a: &Ser) -> R<Option<(Expr, i64, Ser)>> {
        if a.c.is_empty() {
            return Ok(None);
        }
        let c0 = a.c[0].clone();
        let inv = c("Power", vec![c0.clone(), Expr::int(-1)]);
        let mut cs = vec![Expr::int(0)];
        for x in &a.c[1..] {
            cs.push(self.simp(c("Times", vec![x.clone(), inv.clone()]))?);
        }
        let u = Ser { v: 0, c: cs, o: a.o - a.v };
        let u = self.trim(u)?;
        Ok(Some((c0, a.v, u)))
    }

    /// sum g[k] u^k for k = 0, 1, ...; u has valuation >= 1.
    fn compose(&mut self, g: &dyn Fn(i64) -> Expr, u: &Ser) -> R<Ser> {
        let o = u.o.min(self.order);
        if o < -100_000 {
            return Ok(self.unknown());
        }
        let acc = Ser { v: 0, c: vec![g(0)], o: o.max(0) };
        let mut acc = self.trim(acc)?;
        let mut p = Ser { v: 0, c: vec![Expr::int(1)], o };
        let mut k = 1;
        while k < o.max(1) && !u.c.is_empty() {
            p = self.mul(&p, u)?;
            if p.c.is_empty() || p.v >= o {
                break;
            }
            let gk = g(k);
            if !num::is_exact_zero(&gk) {
                let term = self.scale(&p, &gk)?;
                acc = self.add(&acc, &term)?;
            }
            k += 1;
            self.k.check_abort()?;
        }
        Ok(acc)
    }

    fn inv(&mut self, a: &Ser) -> R<Option<Ser>> {
        let (c0, v, u) = match self.split(a)? {
            Some(x) => x,
            None => return Ok(Some(self.unknown())),
        };
        let geo = self.compose(&|k| Expr::int(if k % 2 == 0 { 1 } else { -1 }), &u)?;
        let mut r = self.scale(&geo, &c("Power", vec![c0, Expr::int(-1)]))?;
        r.v -= v;
        r.o -= v;
        Ok(Some(r))
    }

    fn powi(&mut self, a: &Ser, k: i64) -> R<Option<Ser>> {
        let base = if k < 0 {
            match self.inv(a)? {
                Some(s) => s,
                None => return Ok(None),
            }
        } else {
            a.clone()
        };
        let mut n = k.unsigned_abs();
        let mut r = Ser { v: 0, c: vec![Expr::int(1)], o: self.order.max(1) };
        let mut b = base;
        while n > 0 {
            if n & 1 == 1 {
                r = self.mul(&r, &b)?;
            }
            n >>= 1;
            if n > 0 {
                b = self.mul(&b, &b)?;
            }
        }
        Ok(Some(r))
    }

    fn pow_rat(&mut self, a: &Ser, p: &Expr) -> R<Option<Ser>> {
        let (c0, v, u) = match self.split(a)? {
            Some(x) => x,
            None => return Ok(Some(self.unknown())),
        };
        // the result is c0^p t^(p v) (1 + u)^p; p v must be an integer
        let pv = self.k.eval(&c("Times", vec![p.clone(), Expr::int(v)]))?;
        let pv = match pv.as_i64() {
            Some(n) => n,
            None => return Ok(None),
        };
        let pc = p.clone();
        // binomial coefficients Binomial[p, k], computed as exact rationals
        let mut bins = vec![Expr::int(1)];
        for k in 1..u.o.max(1) + 1 {
            let prev = bins[k as usize - 1].clone();
            let f = c("Times", vec![prev, c("Plus", vec![pc.clone(), Expr::int(1 - k)]), num::rat(num::ib(1), num::ib(k))]);
            bins.push(self.k.eval(&f)?);
        }
        let g = move |k: i64| bins.get(k as usize).cloned().unwrap_or_else(|| Expr::int(0));
        let s = self.compose(&g, &u)?;
        let mut r = self.scale(&s, &c("Power", vec![c0, p.clone()]))?;
        r.v += pv;
        r.o += pv;
        Ok(Some(r))
    }

    /// Value at t = 0 and the rest (valuation >= 1); None for a pole.
    fn at_zero(&mut self, a: &Ser) -> R<Option<(Expr, Ser)>> {
        if a.v < 0 {
            return Ok(None);
        }
        let a0 = a.coef(0);
        let rest = self.add(a, &Ser { v: 0, c: vec![c("Times", vec![Expr::int(-1), a0.clone()])], o: a.o })?;
        Ok(Some((a0, rest)))
    }

    fn exp(&mut self, a: &Ser) -> R<Option<Ser>> {
        let (a0, u) = match self.at_zero(a)? {
            Some(x) => x,
            None => return Ok(None),
        };
        let facts: Vec<Expr> = (0..=self.order.max(1) + 2).map(|k| num::rat(num::ib(1), factorial(k))).collect();
        let s = self.compose(&|k| facts.get(k as usize).cloned().unwrap_or_else(|| Expr::int(0)), &u)?;
        Ok(Some(self.scale(&s, &c("Power", vec![Expr::sym("E"), a0]))?))
    }

    fn log(&mut self, a: &Ser) -> R<Option<Ser>> {
        let (c0, v, u) = match self.split(a)? {
            Some(x) => x,
            None => return Ok(Some(self.unknown())),
        };
        let s = self.compose(&|k| if k == 0 { Expr::int(0) } else { num::rat(num::ib(if k % 2 == 1 { 1 } else { -1 }), num::ib(k)) }, &u)?;
        let mut head = vec![c("Log", vec![c0])];
        if v != 0 {
            let t = self.t_expr()?;
            head.push(c("Times", vec![Expr::int(v), c("Log", vec![t])]));
        }
        let h = self.simp(c("Plus", head))?;
        let hs = Ser { v: 0, c: vec![h], o: s.o };
        Ok(Some(self.add(&hs, &s)?))
    }

    fn sin_cos(&mut self, a: &Ser, sin: bool) -> R<Option<Ser>> {
        let (a0, u) = match self.at_zero(a)? {
            Some(x) => x,
            None => return Ok(None),
        };
        let facts: Vec<Expr> = (0..=self.order.max(1) + 2).map(|k| num::rat(num::ib(1), factorial(k))).collect();
        let f2 = facts.clone();
        // sin(u) and cos(u)
        let su = self.compose(&|k| if k % 2 == 1 { sgn((k - 1) / 2, &facts[k as usize]) } else { Expr::int(0) }, &u)?;
        let cu = self.compose(&|k| if k % 2 == 0 { sgn(k / 2, &f2[k as usize]) } else { Expr::int(0) }, &u)?;
        let (s0, c0) = (c("Sin", vec![a0.clone()]), c("Cos", vec![a0]));
        let (p, q) = if sin {
            (self.scale(&cu, &s0)?, self.scale(&su, &c0)?)
        } else {
            (self.scale(&cu, &c0)?, self.scale(&su, &c("Times", vec![Expr::int(-1), s0]))?)
        };
        Ok(Some(self.add(&p, &q)?))
    }

    /// Taylor expansion of a one-argument function through its derivatives.
    fn taylor(&mut self, f: &Expr, a: &Ser) -> R<Option<Ser>> {
        let (a0, u) = match self.at_zero(a)? {
            Some(x) => x,
            None => return Ok(None),
        };
        let y = Expr::sym("Series$y");
        let mut d = Expr::new(f.clone(), vec![y.clone()]);
        let mut coefs = Vec::new();
        let n = u.o.max(1) as usize;
        for k in 0..n {
            if k > 0 {
                d = self.k.eval(&super::calculus::d(&d, &y))?;
            }
            let at = self.k.eval(&c("ReplaceAll", vec![d.clone(), c("Rule", vec![y.clone(), a0.clone()])]))?;
            if at.contains(&Expr::sym("ComplexInfinity")) || at.contains(&Expr::sym("Indeterminate")) || super::limit::has_unknown_derivative(&at) {
                return Ok(None);
            }
            coefs.push(self.k.eval(&c("Times", vec![at, num::rat(num::ib(1), factorial(k as i64))]))?);
        }
        let g = move |k: i64| coefs.get(k as usize).cloned().unwrap_or_else(|| Expr::int(0));
        Ok(Some(self.compose(&g, &u)?))
    }

    pub fn series(&mut self, e: &Expr) -> R<Option<Ser>> {
        self.k.check_abort()?;
        if !e.contains(&self.x) {
            return Ok(Some(self.constant(e.clone())?));
        }
        if *e == self.x {
            let o = self.order.max(2);
            return Ok(Some(match self.at.clone() {
                Point::Finite(x0) => {
                    let s = Ser { v: 0, c: vec![x0, Expr::int(1)], o };
                    self.trim(s)?
                }
                _ => Ser { v: -1, c: vec![Expr::int(1)], o },
            }));
        }
        let n = match e {
            Expr::Fn(n) => n.clone(),
            _ => return Ok(None),
        };
        let a = &n.args;
        match n.head.sym_name() {
            Some("Plus") => {
                let mut acc: Option<Ser> = None;
                for t in a {
                    let s = match self.series(t)? {
                        Some(s) => s,
                        None => return Ok(None),
                    };
                    acc = Some(match acc {
                        None => s,
                        Some(p) => self.add(&p, &s)?,
                    });
                }
                Ok(acc)
            }
            Some("Times") => {
                let mut acc: Option<Ser> = None;
                for t in a {
                    let s = match self.series(t)? {
                        Some(s) => s,
                        None => return Ok(None),
                    };
                    acc = Some(match acc {
                        None => s,
                        Some(p) => self.mul(&p, &s)?,
                    });
                }
                Ok(acc)
            }
            Some("Power") if a.len() == 2 => {
                let (b, p) = (&a[0], &a[1]);
                if !p.contains(&self.x) {
                    if let Some(k) = p.as_i64() {
                        let s = match self.series(b)? {
                            Some(s) => s,
                            None => return Ok(None),
                        };
                        return self.powi(&s, k);
                    }
                    if matches!(p, Expr::Rat(_)) {
                        let s = match self.series(b)? {
                            Some(s) => s,
                            None => return Ok(None),
                        };
                        return self.pow_rat(&s, p);
                    }
                }
                // b^p = E^(p Log[b])
                let arg = if b.is_sym("E") { p.clone() } else { c("Times", vec![p.clone(), c("Log", vec![b.clone()])]) };
                let s = match self.series(&arg)? {
                    Some(s) => s,
                    None => return Ok(None),
                };
                self.exp(&s)
            }
            Some(f) if a.len() == 1 => {
                let s = match self.series(&a[0])? {
                    Some(s) => s,
                    None => return Ok(None),
                };
                match f {
                    "Log" => self.log(&s),
                    "Sin" => self.sin_cos(&s, true),
                    "Cos" => self.sin_cos(&s, false),
                    "Exp" => self.exp(&s),
                    _ => self.taylor(&n.head, &s),
                }
            }
            _ => Ok(None),
        }
    }
}

fn sgn(k: i64, f: &Expr) -> Expr {
    if k % 2 == 0 {
        f.clone()
    } else {
        num::neg(f)
    }
}

pub fn factorial(k: i64) -> num::IBig {
    (1..=k.max(1)).fold(num::ib(1), |a, i| a * num::ib(i))
}

/// The expansion point from a Series/Limit specification.
pub fn point(k: &mut Kernel, x0: &Expr) -> R<Point> {
    let v = k.eval(x0)?;
    Ok(if v.is_sym("Infinity") {
        Point::PosInf
    } else if v.has_head("Times") && v.args().len() == 2 && v.args()[1].is_sym("Infinity") && num::is_neg(&v.args()[0]) {
        Point::NegInf
    } else {
        Point::Finite(v)
    })
}

/// Series of e about the point, with terms up to t^n.
pub fn expand(k: &mut Kernel, e: &Expr, x: &Expr, at: Point, n: i64) -> R<Option<Ser>> {
    let mut extra = 2;
    for _ in 0..6 {
        let mut cx = Ctx { k: &mut *k, x: x.clone(), at: at.clone(), order: n + 1 + extra };
        let s = match cx.series(e)? {
            Some(s) => s,
            None => return Ok(None),
        };
        if s.o > n {
            let keep = (n + 1 - s.v).max(0) as usize;
            let mut cs = s.c.clone();
            cs.truncate(keep);
            return Ok(Some(Ser { v: s.v.min(n + 1), c: cs, o: n + 1 }));
        }
        extra = (extra * 2 + 2).min(40);
    }
    Ok(None)
}

/// Series[f, {x, x0, n}]
pub fn series_builtin(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() != 2 || !a[1].is_list() || a[1].args().len() != 3 {
        return Ok(None);
    }
    let (x, x0, n) = (&a[1].args()[0], &a[1].args()[1], &a[1].args()[2]);
    let n = match k.eval(n)?.as_i64() {
        Some(n) => n,
        None => return Ok(None),
    };
    let at = point(k, x0)?;
    let s = match expand(k, &a[0], x, at.clone(), n)? {
        Some(s) => s,
        None => {
            k.message("Series", "esss", "Essential singularity or unsupported function; no series found.");
            return Ok(None);
        }
    };
    let x0e = match at {
        Point::Finite(v) => v,
        Point::PosInf => Expr::sym("Infinity"),
        Point::NegInf => c("Times", vec![Expr::int(-1), Expr::sym("Infinity")]),
    };
    let mut cs = Vec::new();
    for x in s.c {
        cs.push(crate::algebra::solve::tidy(k, &x)?);
    }
    Ok(Some(c("SeriesData", vec![x.clone(), x0e, Expr::list(cs), Expr::int(s.v), Expr::int(s.o), Expr::int(1)])))
}

/// The terms of a SeriesData object as an ordinary expression.
pub fn normal(k: &mut Kernel, e: &Expr) -> R<Expr> {
    let a = e.args();
    if !e.has_head("SeriesData") || a.len() != 6 {
        return Ok(e.clone());
    }
    let (x, x0, cs) = (&a[0], &a[1], a[2].args());
    let nmin = a[3].as_i64().unwrap_or(0);
    let base = if x0.contains(&Expr::sym("Infinity")) {
        c("Power", vec![x.clone(), Expr::int(-1)])
    } else {
        c("Plus", vec![x.clone(), c("Times", vec![Expr::int(-1), x0.clone()])])
    };
    let terms: Vec<Expr> = cs.iter().enumerate().map(|(i, ci)| c("Times", vec![ci.clone(), c("Power", vec![base.clone(), Expr::int(nmin + i as i64)])])).collect();
    k.eval(&c("Plus", terms))
}

/// Plus, Times or Power with a SeriesData among the arguments: the result is
/// the series of the combined terms, to the order the operands justify.
pub fn arith(k: &mut Kernel, name: &str, a: &[Expr]) -> R<Option<Expr>> {
    let first = match a.iter().find(|x| x.has_head("SeriesData")) {
        Some(s) => s.clone(),
        None => return Ok(None),
    };
    let (x, x0) = (first.args()[0].clone(), first.args()[1].clone());
    let at = point(k, &x0)?;
    // (leading power, order) of each operand; None for an exact non-series
    let mut vo: Vec<(i64, Option<i64>)> = Vec::new();
    let mut plain = Vec::new();
    for t in a {
        if t.has_head("SeriesData") {
            let s = t.args();
            if s.len() != 6 || s[0] != x || s[1] != x0 || s[5].as_i64() != Some(1) {
                return Ok(None);
            }
            let (nmin, nmax) = match (s[3].as_i64(), s[4].as_i64()) {
                (Some(p), Some(q)) => (p, q),
                _ => return Ok(None),
            };
            // the leading power is the first nonzero coefficient
            let lead = s[2].args().iter().position(|c| !num::is_exact_zero(c)).map(|i| nmin + i as i64).unwrap_or(nmax);
            vo.push((lead, Some(nmax)));
            plain.push(normal(k, t)?);
        } else {
            let v = if t.contains(&x) && name != "Power" {
                match expand(k, t, &x, at.clone(), 12)? {
                    Some(s) => s.v + s.c.iter().position(|c| !num::is_exact_zero(c)).unwrap_or(0) as i64,
                    None => return Ok(None),
                }
            } else {
                0
            };
            vo.push((v, None));
            plain.push(t.clone());
        }
    }
    let order = match name {
        "Plus" => vo.iter().filter_map(|p| p.1).min(),
        "Times" => {
            let total: i64 = vo.iter().map(|p| p.0).sum();
            vo.iter().filter_map(|p| p.1.map(|o| o + total - p.0)).min()
        }
        _ => {
            // Power[s, n]: o + (n - 1) v
            if a.len() != 2 || !a[0].has_head("SeriesData") || a[1].contains(&x) {
                return Ok(None);
            }
            let n = match num::to_rat(&a[1]) {
                Some(n) => n,
                None => return Ok(None),
            };
            let (v, o) = (vo[0].0, vo[0].1.unwrap());
            let r = num::RBig::from(o) + (n - num::RBig::from(1)) * num::RBig::from(v);
            if r.denominator() != &dashu::integer::UBig::from(1u8) {
                return Ok(None);
            }
            num::ib_to_i64(r.numerator())
        }
    };
    let order = match order {
        Some(o) => o,
        None => return Ok(None),
    };
    let combined = c(name, plain);
    let s = match expand(k, &combined, &x, at.clone(), order - 1)? {
        Some(s) => s,
        None => return Ok(None),
    };
    let mut cs = Vec::new();
    for t in s.c {
        cs.push(crate::algebra::solve::tidy(k, &t)?);
    }
    Ok(Some(c("SeriesData", vec![x, x0, Expr::list(cs), Expr::int(s.v), Expr::int(s.o), Expr::int(1)])))
}
