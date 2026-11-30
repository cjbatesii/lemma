//! Limit: substitution, the leading term of the series expansion, and a
//! structural fallback (limits of the parts, L'Hopital's rule for 0/0 and
//! Infinity/Infinity, exponent tricks for 1^Infinity and friends).

use super::series::{self, Point};
use crate::builtins::arith;
use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::num;

fn c(h: &str, a: Vec<Expr>) -> Expr {
    Expr::call(h, a)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dir {
    Two,
    Above,
    Below,
}

fn inf() -> Expr {
    Expr::sym("Infinity")
}
fn ninf() -> Expr {
    c("Times", vec![Expr::int(-1), inf()])
}
fn is_pinf(e: &Expr) -> bool {
    e.is_sym("Infinity")
}
fn is_ninf(e: &Expr) -> bool {
    e.has_head("Times") && e.args().len() == 2 && e.args()[1].is_sym("Infinity") && num::is_neg(&e.args()[0])
}
fn is_infinite(e: &Expr) -> bool {
    is_pinf(e) || is_ninf(e) || e.is_sym("ComplexInfinity")
}
fn is_bad(e: &Expr) -> bool {
    e.contains(&Expr::sym("ComplexInfinity")) || e.contains(&Expr::sym("Indeterminate")) || e.contains(&inf())
}
fn signed_inf(s: f64) -> Expr {
    if s > 0.0 {
        inf()
    } else {
        ninf()
    }
}

struct L<'a> {
    k: &'a mut Kernel,
    x: Expr,
    at: Point,
    dir: Dir,
}

impl<'a> L<'a> {
    fn sign(&mut self, e: &Expr) -> R<Option<f64>> {
        Ok(arith::nvalue(self.k, e)?.map(|v| v.signum()).filter(|s| *s != 0.0))
    }

    /// Limit through the leading term of the series.
    fn by_series(&mut self, e: &Expr) -> R<Option<Expr>> {
        for n in [2i64, 5, 9] {
            let mut cx = series::Ctx { k: &mut *self.k, x: self.x.clone(), at: self.at.clone(), order: n };
            let s = match cx.series(e)? {
                Some(s) => s,
                None => return Ok(None),
            };
            if s.c.is_empty() {
                if s.o < -1000 {
                    continue; // precision ran out; try more terms
                }
                if s.o > n {
                    return Ok(Some(Expr::int(0)));
                }
                continue;
            }
            let t = cx.t_expr()?;
            let logt = c("Log", vec![t]);
            let (v, c0) = (s.v, s.c[0].clone());
            // t approaches 0 from this side
            let side = match (&self.at, self.dir) {
                (Point::PosInf, _) => 1.0,
                (Point::NegInf, _) => -1.0,
                (_, Dir::Below) => -1.0,
                _ => 1.0,
            };
            if c0.contains(&logt) {
                // c0 is a polynomial in L = Log[t], and L -> -Infinity
                let m = self.k.eval(&c("Exponent", vec![c0.clone(), logt.clone()]))?.as_i64().unwrap_or(0);
                let am = self.k.eval(&c("Coefficient", vec![c0.clone(), logt.clone(), Expr::int(m)]))?;
                if v > 0 {
                    return Ok(Some(Expr::int(0)));
                }
                let sa = match self.sign(&am)? {
                    Some(s) => s,
                    None => return Ok(None),
                };
                let lsign = if m % 2 == 0 { 1.0 } else { -1.0 };
                let tsign = if v < 0 && (-v) % 2 == 1 { side } else { 1.0 };
                return Ok(Some(signed_inf(sa * lsign * tsign)));
            }
            if v > 0 {
                return Ok(Some(Expr::int(0)));
            }
            if v == 0 {
                return Ok(Some(crate::algebra::solve::tidy(self.k, &c0)?));
            }
            // a pole
            let odd = (-v) % 2 == 1;
            let sc = match self.sign(&c0)? {
                Some(s) => s,
                None => return Ok(Some(c("Times", vec![c0, inf()]))),
            };
            if odd && self.dir == Dir::Two && matches!(self.at, Point::Finite(_)) {
                return Ok(Some(Expr::sym("Indeterminate")));
            }
            return Ok(Some(signed_inf(if odd { sc * side } else { sc })));
        }
        Ok(None)
    }

    /// The value at a finite point, when the function is defined there.
    fn by_substitution(&mut self, e: &Expr) -> R<Option<Expr>> {
        if let Point::Finite(x0) = &self.at {
            let v = self.k.eval_quiet(&c("ReplaceAll", vec![e.clone(), c("Rule", vec![self.x.clone(), x0.clone()])]))?;
            if !is_bad(&v) && !v.contains(&self.x) {
                return Ok(Some(v));
            }
        }
        Ok(None)
    }

    fn lim(&mut self, e: &Expr, depth: u32) -> R<Option<Expr>> {
        self.k.check_abort()?;
        if depth > 10 {
            return Ok(None);
        }
        if !e.contains(&self.x) {
            return Ok(Some(e.clone()));
        }
        if *e == self.x {
            return Ok(Some(match &self.at {
                Point::Finite(x0) => x0.clone(),
                Point::PosInf => inf(),
                Point::NegInf => ninf(),
            }));
        }
        if let Some(v) = self.by_substitution(e)? {
            return Ok(Some(v));
        }
        if let Some(v) = self.by_series(e)? {
            return Ok(Some(v));
        }
        self.structural(e, depth)
    }

    fn structural(&mut self, e: &Expr, depth: u32) -> R<Option<Expr>> {
        let a = e.args();
        match e.head_name() {
            Some("Plus") => {
                let mut fin = Vec::new();
                let (mut pos, mut neg) = (false, false);
                for t in a {
                    match self.lim(t, depth + 1)? {
                        Some(v) if is_pinf(&v) => pos = true,
                        Some(v) if is_ninf(&v) => neg = true,
                        Some(v) if !is_bad(&v) => fin.push(v),
                        _ => return self.quotient(e, depth),
                    }
                }
                if pos && neg {
                    return self.quotient(e, depth);
                }
                if pos {
                    return Ok(Some(inf()));
                }
                if neg {
                    return Ok(Some(ninf()));
                }
                Ok(Some(self.k.eval(&c("Plus", fin))?))
            }
            Some("Times") => {
                if a.iter().any(|f| f.has_head("Power") && f.args().len() == 2 && arith::nvalue(self.k, &f.args()[1]).ok().flatten().map_or(false, |p| p < 0.0)) {
                    return self.quotient(e, depth);
                }
                let mut fin = Vec::new();
                let mut sign = 1.0;
                let mut infinite = false;
                let mut zero = false;
                let mut bounded = false;
                let (mut zeros, mut infs) = (Vec::new(), Vec::new());
                for f in a {
                    match self.lim(f, depth + 1)? {
                        Some(v) if is_pinf(&v) => {
                            infinite = true;
                            infs.push(f.clone());
                        }
                        Some(v) if is_ninf(&v) => {
                            infinite = true;
                            sign = -sign;
                            infs.push(f.clone());
                        }
                        Some(v) if !is_bad(&v) => {
                            if num::is_zero(&v) {
                                zero = true;
                                zeros.push(f.clone());
                            } else {
                                fin.push(v)
                            }
                        }
                        // Sin and Cos oscillate but stay bounded
                        _ if is_bounded(f) => bounded = true,
                        _ => return Ok(None),
                    }
                }
                if zero && !infinite {
                    return Ok(Some(Expr::int(0)));
                }
                if bounded {
                    return Ok(None);
                }
                if infinite && zero {
                    // 0 Infinity: (infinite part) / (1 / zero part)
                    let n = self.k.eval(&c("Times", infs))?;
                    let d = self.k.eval(&c("Power", vec![c("Times", zeros), Expr::int(-1)]))?;
                    let r = self.lhopital(&n, &d, depth)?;
                    return Ok(r.map(|v| if fin.is_empty() { v } else { c("Times", vec![c("Times", fin.clone()), v]) }).map(|v| self.k.eval(&v)).transpose()?);
                }
                if infinite {
                    let p = self.k.eval(&c("Times", fin))?;
                    return match self.sign(&p)? {
                        Some(s) => Ok(Some(signed_inf(s * sign))),
                        None => Ok(None),
                    };
                }
                Ok(Some(self.k.eval(&c("Times", fin))?))
            }
            Some("Power") if a.len() == 2 => self.power(&a[0], &a[1], depth),
            Some(f) if a.len() == 1 => {
                let lu = match self.lim(&a[0], depth + 1)? {
                    Some(v) => v,
                    None => return Ok(None),
                };
                if !is_bad(&lu) {
                    let v = self.k.eval_quiet(&c(f, vec![lu]))?;
                    return Ok(if is_bad(&v) && !is_infinite(&v) { None } else { Some(v) });
                }
                let p = is_pinf(&lu);
                if !(p || is_ninf(&lu)) {
                    return Ok(None);
                }
                let s = if p { 1 } else { -1 };
                let half_pi = c("Times", vec![num::rat(num::ib(s), num::ib(2)), Expr::sym("Pi")]);
                Ok(match f {
                    "Log" if p => Some(inf()),
                    "ArcTan" => Some(self.k.eval(&half_pi)?),
                    "Tanh" => Some(Expr::int(s)),
                    "Sinh" => Some(lu),
                    "Cosh" => Some(inf()),
                    "Sin" | "Cos" => Some(Expr::sym("Indeterminate")),
                    _ => None,
                })
            }
            _ => Ok(None),
        }
    }

    fn power(&mut self, b: &Expr, p: &Expr, depth: u32) -> R<Option<Expr>> {
        let lb = self.lim(b, depth + 1)?;
        let lp = self.lim(p, depth + 1)?;
        let (lb, lp) = match (lb, lp) {
            (Some(x), Some(y)) => (x, y),
            _ => return Ok(None),
        };
        let via_exp = |this: &mut L, depth: u32| -> R<Option<Expr>> {
            // b^p = E^(p Log[b])
            let ex = this.k.eval(&c("Times", vec![p.clone(), c("Log", vec![b.clone()])]))?;
            match this.lim(&ex, depth + 1)? {
                Some(v) if is_pinf(&v) => Ok(Some(inf())),
                Some(v) if is_ninf(&v) => Ok(Some(Expr::int(0))),
                Some(v) if !is_bad(&v) => Ok(Some(this.k.eval(&c("Power", vec![Expr::sym("E"), v]))?)),
                _ => Ok(None),
            }
        };
        let bv = arith::nvalue(self.k, &lb)?;
        let pv = arith::nvalue(self.k, &lp)?;
        let b_inf = is_pinf(&lb);
        let p_inf = is_infinite(&lp);
        if !is_bad(&lb) && !is_bad(&lp) {
            let zero_base = bv == Some(0.0);
            if !zero_base {
                return Ok(Some(self.k.eval(&c("Power", vec![lb, lp]))?));
            }
            return match pv {
                Some(q) if q > 0.0 => Ok(Some(Expr::int(0))),
                Some(q) if q == 0.0 => via_exp(self, depth),
                _ => self.quotient(&c("Power", vec![b.clone(), p.clone()]), depth),
            };
        }
        if b_inf && !p_inf {
            return Ok(match pv {
                Some(q) if q > 0.0 => Some(inf()),
                Some(q) if q < 0.0 => Some(Expr::int(0)),
                _ => via_exp(self, depth)?,
            });
        }
        if p_inf && !is_bad(&lb) {
            if let Some(bv) = bv {
                let up = is_pinf(&lp);
                if (bv - 1.0).abs() < 1e-300 {
                    return via_exp(self, depth);
                }
                if bv > 1.0 {
                    return Ok(Some(if up { inf() } else { Expr::int(0) }));
                }
                if bv >= 0.0 {
                    return Ok(Some(if up { Expr::int(0) } else { inf() }));
                }
            }
        }
        via_exp(self, depth)
    }

    /// num/den with L'Hopital's rule for 0/0 and Infinity/Infinity.
    fn quotient(&mut self, e: &Expr, depth: u32) -> R<Option<Expr>> {
        if depth > 8 {
            return Ok(None);
        }
        let t = crate::builtins::algebra::together(self.k, e)?;
        let n = self.k.eval(&c("Numerator", vec![t.clone()]))?;
        let d = self.k.eval(&c("Denominator", vec![t]))?;
        if num::is_exact_one(&d) {
            return Ok(None);
        }
        self.lhopital(&n, &d, depth)
    }

    fn lhopital(&mut self, n: &Expr, d: &Expr, depth: u32) -> R<Option<Expr>> {
        if depth > 8 {
            return Ok(None);
        }
        let (n, d) = (n.clone(), d.clone());
        let ln = match self.lim(&n, depth + 1)? {
            Some(v) => v,
            None => return Ok(None),
        };
        let ld = match self.lim(&d, depth + 1)? {
            Some(v) => v,
            None => return Ok(None),
        };
        let both_zero = num::is_zero(&ln) && num::is_zero(&ld);
        let both_inf = is_infinite(&ln) && is_infinite(&ld);
        if both_zero || both_inf {
            let dn = self.k.eval(&super::calculus::d(&n, &self.x))?;
            let dd = self.k.eval(&super::calculus::d(&d, &self.x))?;
            if has_unknown_derivative(&dn) || has_unknown_derivative(&dd) {
                return Ok(None);
            }
            let q = self.k.eval(&c("Times", vec![dn, c("Power", vec![dd, Expr::int(-1)])]))?;
            return self.lim(&q, depth + 1);
        }
        if is_infinite(&ln) && !is_bad(&ld) {
            let s = match (self.sign(&ld)?, is_ninf(&ln)) {
                (Some(s), neg) => if neg { -s } else { s },
                _ => return Ok(None),
            };
            return Ok(Some(signed_inf(s)));
        }
        if !is_bad(&ln) && is_infinite(&ld) {
            return Ok(Some(Expr::int(0)));
        }
        if !is_bad(&ln) && !is_bad(&ld) && !num::is_zero(&ld) {
            return Ok(Some(self.k.eval(&c("Times", vec![ln, c("Power", vec![ld, Expr::int(-1)])]))?));
        }
        Ok(None)
    }
}

/// Limit[f, x -> x0] and Limit[f, x -> x0, Direction -> d]
pub fn limit_builtin(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() < 2 || !(a[1].has_head("Rule") && a[1].args().len() == 2) {
        return Ok(None);
    }
    let mut dir = Dir::Two;
    for opt in &a[2..] {
        if opt.has_head("Rule") && opt.args().len() == 2 && opt.args()[0].is_sym("Direction") {
            let d = &opt.args()[1];
            dir = match (d.as_str(), d.as_i64()) {
                (Some("FromAbove"), _) | (_, Some(-1)) => Dir::Above,
                (Some("FromBelow"), _) | (_, Some(1)) => Dir::Below,
                _ => Dir::Two,
            };
        }
    }
    let x = a[1].args()[0].clone();
    let at = series::point(k, &a[1].args()[1])?;
    if a[0].is_list() {
        let mut out = Vec::new();
        for f in a[0].args() {
            let mut l = L { k: &mut *k, x: x.clone(), at: at.clone(), dir };
            match l.lim(f, 0)? {
                Some(v) => out.push(v),
                None => return Ok(None),
            }
        }
        return Ok(Some(Expr::list(out)));
    }
    let mut l = L { k, x, at, dir };
    l.lim(&a[0], 0)
}

/// Sin[u], Cos[u] and their powers stay between -1 and 1.
fn is_bounded(f: &Expr) -> bool {
    if f.has_head("Sin") || f.has_head("Cos") {
        return true;
    }
    f.has_head("Power") && f.args().len() == 2 && f.args()[1].as_i64().map_or(false, |n| n > 0) && is_bounded(&f.args()[0])
}

/// Does the expression contain f'[...] for a function D does not know?
pub fn has_unknown_derivative(e: &Expr) -> bool {
    match e {
        Expr::Fn(n) => {
            if n.head.has_head("Derivative") {
                return true;
            }
            has_unknown_derivative(&n.head) || n.args.iter().any(has_unknown_derivative)
        }
        _ => false,
    }
}
