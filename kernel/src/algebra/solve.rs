//! Solve, NSolve, FindRoot and numerical values of Root objects.
//!
//! Single equations are solved by factoring the numerator and using the
//! linear and quadratic formulas, n-th roots for binomials, and Root
//! objects for higher-degree irreducible factors. Systems are solved by
//! elimination: an equation linear in some variable is solved for it and
//! substituted into the rest; otherwise an equation in a single unknown is
//! solved and each root is substituted.

use super::poly::{self, Poly};
use super::ratfun;
use super::roots;
use crate::builtins::arith;
use crate::eval::{Kernel, R};
use crate::expr::{order, Expr};
use crate::format;
use crate::num;
use crate::pattern::subst_with;

fn c(h: &str, a: Vec<Expr>) -> Expr {
    Expr::call(h, a)
}

pub struct Unsolvable;

type Sol = Vec<(Expr, Expr)>;

/// Numerator of an expression after combining over a common denominator.
fn numerator(k: &mut Kernel, e: &Expr) -> R<Option<(Vec<Expr>, Poly)>> {
    let vars = poly::vars_of(&[e], true);
    match ratfun::to_ratfun(e, &vars) {
        Ok(r) => {
            let _ = k;
            Ok(Some((vars, r.num)))
        }
        Err(_) => Ok(None),
    }
}

/// The smallest of e, Expand[e], Together[e] by leaf count.
pub fn tidy(k: &mut Kernel, e: &Expr) -> R<Expr> {
    let mut best = e.clone();
    let mut best_n = leaf_count(e);
    for h in ["Expand", "Together"] {
        let v = k.eval(&c(h, vec![e.clone()]))?;
        let n = leaf_count(&v);
        if n < best_n {
            best = v;
            best_n = n;
        }
    }
    Ok(best)
}

pub fn leaf_count(e: &Expr) -> usize {
    match e {
        Expr::Fn(n) => leaf_count(&n.head) + n.args.iter().map(leaf_count).sum::<usize>(),
        Expr::Rat(_) => 3,
        _ => 1,
    }
}

/// e as a polynomial in v with expression coefficients, if possible.
fn coeffs_in_var(k: &mut Kernel, vars: &[Expr], p: &Poly, v: &Expr) -> R<Option<Vec<Expr>>> {
    let iv = match vars.iter().position(|x| x == v) {
        Some(i) => i,
        None => return Ok(Some(vec![k.eval(&poly::from_poly(p, vars))?])),
    };
    // v must not also hide inside another variable, such as Sin[x]
    if vars.iter().enumerate().any(|(i, w)| i != iv && w.contains(v)) {
        return Ok(None);
    }
    let mut out = Vec::new();
    for cp in p.coeffs_in(iv) {
        out.push(k.eval(&poly::from_poly(&cp, vars))?);
    }
    Ok(Some(out))
}

/// Roots in v of a single expression (= 0), with multiplicity.
fn univariate_roots(k: &mut Kernel, e: &Expr, v: &Expr) -> R<Result<Vec<Expr>, Unsolvable>> {
    let (vars, p) = match numerator(k, e)? {
        Some(x) => x,
        None => return Ok(Err(Unsolvable)),
    };
    let iv = match vars.iter().position(|x| x == v) {
        Some(i) => i,
        // v only occurs inside something like Sin[v]: not a polynomial equation
        None if vars.iter().any(|w| w.contains(v)) => return Ok(Err(Unsolvable)),
        None => return Ok(Ok(vec![])),
    };
    if vars.iter().enumerate().any(|(i, w)| i != iv && w.contains(v)) {
        return Ok(Err(Unsolvable));
    }
    if !p.is_exact() {
        // machine numbers: numerical roots when v is the only unknown
        if vars.len() != 1 {
            return Ok(Err(Unsolvable));
        }
        let cs: Vec<f64> = p.coeffs_in(0).iter().map(|q| num::num_f64(&q.const_val()).unwrap_or(0.0)).collect();
        return Ok(Ok(roots::poly_roots(&cs).into_iter().map(roots::to_expr).collect()));
    }
    let (_, facs) = poly::factor(&p);
    let mut out = Vec::new();
    for (f, m) in facs {
        if !f.uses(iv) {
            continue;
        }
        let cs = match coeffs_in_var(k, &vars, &f, v)? {
            Some(c) => c,
            None => return Ok(Err(Unsolvable)),
        };
        let deg = cs.len() - 1;
        let rs: Vec<Expr> = match deg {
            1 => vec![c("Times", vec![Expr::int(-1), cs[0].clone(), c("Power", vec![cs[1].clone(), Expr::int(-1)])])],
            2 => {
                let (a, b, cc) = (&cs[2], &cs[1], &cs[0]);
                let disc = c("Plus", vec![c("Power", vec![b.clone(), Expr::int(2)]), c("Times", vec![Expr::int(-4), a.clone(), cc.clone()])]);
                let sq = square_root(k, &disc)?;
                let den = c("Power", vec![c("Times", vec![Expr::int(2), a.clone()]), Expr::int(-1)]);
                let mb = c("Times", vec![Expr::int(-1), b.clone()]);
                vec![
                    c("Times", vec![c("Plus", vec![mb.clone(), c("Times", vec![Expr::int(-1), sq.clone()])]), den.clone()]),
                    c("Times", vec![c("Plus", vec![mb, sq]), den]),
                ]
            }
            n if cs[1..n].iter().all(num::is_exact_zero) => {
                // a x^n + b: the n-th roots of -b/a
                let r = c(
                    "Power",
                    vec![c("Times", vec![Expr::int(-1), cs[0].clone(), c("Power", vec![cs[n].clone(), Expr::int(-1)])]), num::rat(num::ib(1), num::ib(n as i64))],
                );
                (0..n)
                    .map(|j| c("Times", vec![r.clone(), c("Power", vec![Expr::int(-1), num::rat(num::ib(2 * j as i64), num::ib(n as i64))])]))
                    .collect()
            }
            n => {
                // Root objects: Root[poly(#1) &, j]
                let fe = k.eval(&poly::from_poly(&f, &vars))?;
                let slot = c("Slot", vec![Expr::int(1)]);
                let body = subst_with(&fe, &|s| if Expr::sym(s) == *v { Some(slot.clone()) } else { None });
                let func = c("Function", vec![body]);
                (1..=n).map(|j| c("Root", vec![func.clone(), Expr::int(j as i64)])).collect()
            }
        };
        for r in rs {
            let r = k.eval(&r)?;
            let r = tidy(k, &r)?;
            for _ in 0..m {
                out.push(r.clone());
            }
        }
    }
    // real numeric roots first, in increasing order
    let mut keyed = Vec::new();
    for r in out {
        let key = arith::nvalue(k, &r)?;
        keyed.push((key, r));
    }
    let (mut reals, others): (Vec<_>, Vec<_>) = keyed.into_iter().partition(|(kv, _)| kv.is_some());
    reals.sort_by(|a, b| a.0.unwrap().partial_cmp(&b.0.unwrap()).unwrap_or(std::cmp::Ordering::Equal));
    Ok(Ok(reals.into_iter().chain(others).map(|(_, r)| r).collect()))
}

/// If e is linear in v: (coefficient of v, rest).
fn linear_in(k: &mut Kernel, e: &Expr, v: &Expr) -> R<Option<(Expr, Expr)>> {
    let (vars, p) = match numerator(k, e)? {
        Some(x) => x,
        None => return Ok(None),
    };
    let iv = match vars.iter().position(|x| x == v) {
        Some(i) => i,
        None => return Ok(None),
    };
    if p.deg(iv) != 1 {
        return Ok(None);
    }
    match coeffs_in_var(k, &vars, &p, v)? {
        Some(cs) if cs.len() == 2 && !cs[1].contains(v) && !cs[0].contains(v) => Ok(Some((cs[1].clone(), cs[0].clone()))),
        _ => Ok(None),
    }
}

fn substitute(k: &mut Kernel, e: &Expr, v: &Expr, val: &Expr) -> R<Expr> {
    k.eval(&c("ReplaceAll", vec![e.clone(), c("Rule", vec![v.clone(), val.clone()])]))
}

fn rec(k: &mut Kernel, eqs: Vec<Expr>, vars: Vec<Expr>) -> R<Result<Vec<Sol>, Unsolvable>> {
    k.check_abort()?;
    let mut live = Vec::new();
    for e in eqs {
        let e = k.eval(&c("Together", vec![e]))?;
        if num::is_zero(&e) {
            continue;
        }
        if !vars.iter().any(|v| e.contains(v)) {
            // a nonzero quantity that cannot be zero for the unknowns
            return Ok(Ok(vec![]));
        }
        live.push(e);
    }
    if live.is_empty() {
        return Ok(Ok(vec![vec![]]));
    }
    // 1. an equation linear in one unknown (prefer a numeric coefficient)
    let mut best: Option<(usize, Expr, Expr, Expr, bool)> = None;
    'outer: for (i, e) in live.iter().enumerate() {
        for v in &vars {
            if let Some((a, b)) = linear_in(k, e, v)? {
                let numeric = a.is_number();
                let better = best.as_ref().map_or(true, |x| numeric && !x.4);
                if better {
                    best = Some((i, v.clone(), a, b, numeric));
                }
                if numeric {
                    break 'outer;
                }
            }
        }
    }
    if let Some((i, v, a, b, _)) = best {
        let val = k.eval(&c("Times", vec![Expr::int(-1), b, c("Power", vec![a, Expr::int(-1)])]))?;
        let val = k.eval(&c("Together", vec![val]))?;
        let mut rest = Vec::new();
        for (j, e) in live.iter().enumerate() {
            if j != i {
                rest.push(substitute(k, e, &v, &val)?);
            }
        }
        let others: Vec<Expr> = vars.iter().filter(|x| **x != v).cloned().collect();
        let subs = match rec(k, rest, others)? {
            Ok(s) => s,
            Err(u) => return Ok(Err(u)),
        };
        let mut out = Vec::new();
        for s in subs {
            let rules = Expr::list(s.iter().map(|(x, y)| c("Rule", vec![x.clone(), y.clone()])).collect());
            let vv = k.eval(&c("ReplaceAll", vec![val.clone(), rules]))?;
            let vv = tidy(k, &vv)?;
            let mut s2 = vec![(v.clone(), vv)];
            s2.extend(s);
            out.push(s2);
        }
        return Ok(Ok(out));
    }
    // 2. an equation in a single unknown
    for (i, e) in live.iter().enumerate() {
        let present: Vec<&Expr> = vars.iter().filter(|v| e.contains(v)).collect();
        if present.len() != 1 {
            continue;
        }
        let v = present[0].clone();
        let rs = match univariate_roots(k, e, &v)? {
            Ok(r) => r,
            Err(u) => return Ok(Err(u)),
        };
        let others: Vec<Expr> = vars.iter().filter(|x| **x != v).cloned().collect();
        let mut out = Vec::new();
        for r in rs {
            let mut rest = Vec::new();
            for (j, e2) in live.iter().enumerate() {
                if j != i {
                    rest.push(substitute(k, e2, &v, &r)?);
                }
            }
            let subs = match rec(k, rest, others.clone())? {
                Ok(s) => s,
                Err(u) => return Ok(Err(u)),
            };
            for s in subs {
                let mut s2 = vec![(v.clone(), r.clone())];
                s2.extend(s);
                out.push(s2);
            }
        }
        return Ok(Ok(out));
    }
    Ok(Err(Unsolvable))
}

/// Split Solve's first argument into expressions that should be zero.
fn equations(k: &mut Kernel, who: &str, e: &Expr) -> Option<Result<Vec<Expr>, ()>> {
    let items: Vec<Expr> = if e.is_list() || e.has_head("And") { e.args().to_vec() } else { vec![e.clone()] };
    let mut out = Vec::new();
    for x in items {
        if x.is_true() {
            continue;
        }
        if x.is_false() {
            return Some(Err(()));
        }
        if x.has_head("Equal") && x.args().len() >= 2 {
            let a = x.args();
            for w in a.windows(2) {
                out.push(c("Plus", vec![w[0].clone(), c("Times", vec![Expr::int(-1), w[1].clone()])]));
            }
        } else {
            k.message(who, "naqs", &format!("{} is not a quantified system of equations and inequalities.", format::standard(&x)));
            return None;
        }
    }
    Some(Ok(out))
}

fn unknowns(es: &[Expr]) -> Vec<Expr> {
    let mut vs: Vec<Expr> = Vec::new();
    for e in es {
        for v in poly::vars_of(&[e], true) {
            if matches!(v, Expr::Sym(_)) && arith::constant_value(&v).is_none() && !v.is_sym("I") && !vs.contains(&v) {
                vs.push(v);
            }
        }
    }
    vs.sort_by(order);
    vs
}

/// Solve[eqns, vars] -> list of rule lists.
pub fn solve(k: &mut Kernel, e: &Expr, who: &str) -> R<Option<Expr>> {
    let a = e.args();
    if a.is_empty() || a.len() > 2 {
        return Ok(None);
    }
    let eqs = match equations(k, who, &a[0]) {
        None => return Ok(None),
        Some(Err(())) => return Ok(Some(Expr::list(vec![]))),
        Some(Ok(x)) => {
            let mut v = Vec::new();
            for q in x {
                v.push(k.eval(&q)?);
            }
            v
        }
    };
    let vars: Vec<Expr> = match a.get(1) {
        Some(v) if v.is_list() => v.args().to_vec(),
        Some(v) => vec![v.clone()],
        None => unknowns(&eqs),
    };
    if let Some(bad) = vars.iter().find(|v| v.is_number()) {
        k.message(who, "ivar", &format!("{} is not a valid variable.", format::standard(bad)));
        return Ok(None);
    }
    let sols = match rec(k, eqs.clone(), vars.clone())? {
        Ok(s) => s,
        Err(Unsolvable) => {
            k.message(who, "nsmet", "This system cannot be solved with the methods available to Solve.");
            return Ok(None);
        }
    };
    let mut out = Vec::new();
    let mut partial = false;
    for s in sols {
        // drop solutions that make an equation undefined (a zero denominator)
        let rules = Expr::list(s.iter().map(|(x, y)| c("Rule", vec![x.clone(), y.clone()])).collect());
        let mut ok = true;
        for q in &eqs {
            let v = k.eval(&c("ReplaceAll", vec![q.clone(), rules.clone()]))?;
            if v.contains(&Expr::sym("ComplexInfinity")) || v.contains(&Expr::sym("Indeterminate")) {
                ok = false;
            }
        }
        if !ok {
            continue;
        }
        if !s.is_empty() && s.len() < vars.len() {
            partial = true;
        }
        let mut ordered: Vec<Expr> = Vec::new();
        for v in &vars {
            if let Some((_, y)) = s.iter().find(|(x, _)| x == v) {
                ordered.push(c("Rule", vec![v.clone(), y.clone()]));
            }
        }
        out.push(Expr::list(ordered));
    }
    if partial {
        k.message(who, "svars", "Equations may not give solutions for all \"solve\" variables.");
    }
    Ok(Some(Expr::list(out)))
}

/// NSolve: numerical roots for one polynomial equation, otherwise N[Solve[...]].
pub fn nsolve(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() == 2 && !a[1].is_list() && a[0].has_head("Equal") && a[0].args().len() == 2 {
        let q = k.eval(&c("Plus", vec![a[0].args()[0].clone(), c("Times", vec![Expr::int(-1), a[0].args()[1].clone()])]))?;
        if let Some((vars, p)) = numerator(k, &q)? {
            if vars.len() == 1 && vars[0] == a[1] {
                let cs: Vec<f64> = p.coeffs_in(0).iter().map(|x| num::num_f64(&x.const_val()).unwrap_or(0.0)).collect();
                let rs = roots::poly_roots(&cs);
                let out = rs.into_iter().map(|z| Expr::list(vec![c("Rule", vec![a[1].clone(), roots::to_expr(z)])])).collect();
                return Ok(Some(Expr::list(out)));
            }
        }
    }
    match solve(k, e, "NSolve")? {
        Some(s) => Ok(Some(arith::to_numeric(k, &s)?)),
        None => Ok(None),
    }
}

/// FindRoot[f, {x, x0}] by Newton's method.
pub fn find_root(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() != 2 || !a[1].is_list() || a[1].args().len() != 2 {
        return Ok(None);
    }
    let x = a[1].args()[0].clone();
    let xs = match &x {
        Expr::Sym(s) => s.clone(),
        _ => return Ok(None),
    };
    let f = if a[0].has_head("Equal") && a[0].args().len() == 2 {
        c("Plus", vec![a[0].args()[0].clone(), c("Times", vec![Expr::int(-1), a[0].args()[1].clone()])])
    } else {
        a[0].clone()
    };
    let df = k.eval(&super::calculus::d(&f, &x))?;
    let x0 = arith::to_numeric(k, &a[1].args()[1])?;
    let mut xv = match num::num_f64(&x0) {
        Some(v) => v,
        None => return Ok(None),
    };
    let numeric_at = |k: &mut Kernel, g: &Expr, at: f64| -> R<Option<f64>> {
        let v = k.with_var(&xs, Expr::Real(at), &mut |k| arith::to_numeric(k, g))?;
        Ok(num::num_f64(&v))
    };
    for _ in 0..100 {
        k.check_abort()?;
        let (fv, dv) = match (numeric_at(k, &f, xv)?, numeric_at(k, &df, xv)?) {
            (Some(p), Some(q)) => (p, q),
            _ => {
                k.message("FindRoot", "nlnum", "The function value is not a number at the current point.");
                return Ok(None);
            }
        };
        if fv == 0.0 {
            break;
        }
        if dv == 0.0 || !dv.is_finite() {
            k.message("FindRoot", "jsing", "Encountered a singular derivative; Newton's method cannot continue.");
            break;
        }
        let step = fv / dv;
        xv -= step;
        if step.abs() <= 1e-15 * xv.abs().max(1.0) {
            break;
        }
    }
    Ok(Some(Expr::list(vec![c("Rule", vec![x, Expr::Real(xv)])])))
}

/// Numerical value of Root[f, j].
pub fn root_value(k: &mut Kernel, f: &Expr, j: i64) -> R<Option<Expr>> {
    if !f.has_head("Function") {
        return Ok(None);
    }
    let t = Expr::sym("Root$t");
    let body = k.apply_function(f, std::slice::from_ref(&t))?;
    let body = k.eval(&body)?;
    let vars = vec![t];
    let p = match poly::to_poly(&k.eval(&c("Expand", vec![body]))?, &vars) {
        Some(p) => p,
        None => return Ok(None),
    };
    let cs: Vec<f64> = match p.coeffs_in(0).iter().map(|q| num::num_f64(&q.const_val())).collect::<Option<Vec<_>>>() {
        Some(v) => v,
        None => return Ok(None),
    };
    let rs = roots::poly_roots(&cs);
    Ok(rs.get((j - 1).max(0) as usize).filter(|_| j >= 1).map(|z| roots::to_expr(*z)))
}

/// Sqrt of a discriminant, taking square factors out (generically, as
/// Solve does): Sqrt[-4 t^2] -> 2 I t.
fn square_root(k: &mut Kernel, disc: &Expr) -> R<Expr> {
    let d = k.eval(disc)?;
    if d.is_number() || !d.contains_sym_any() {
        return Ok(c("Sqrt", vec![d]));
    }
    let fl = k.eval(&c("FactorList", vec![d.clone()]))?;
    if fl.is_list() && fl.args().len() > 1 {
        let mut root = Vec::new();
        let mut ok = true;
        for item in fl.args() {
            let (f, e) = (&item.args()[0], item.args()[1].as_i64().unwrap_or(1));
            if f.is_number() {
                root.push(c("Power", vec![c("Sqrt", vec![f.clone()]), Expr::int(e)]));
            } else if e % 2 == 0 {
                root.push(c("Power", vec![f.clone(), Expr::int(e / 2)]));
            } else {
                ok = false;
                break;
            }
        }
        if ok {
            return Ok(c("Times", root));
        }
    }
    Ok(c("Sqrt", vec![d]))
}

trait AnySym {
    fn contains_sym_any(&self) -> bool;
}

impl AnySym for Expr {
    fn contains_sym_any(&self) -> bool {
        match self {
            Expr::Sym(_) => crate::builtins::arith::constant_value(self).is_none(),
            Expr::Fn(n) => n.args.iter().any(|a| a.contains_sym_any()),
            _ => false,
        }
    }
}
