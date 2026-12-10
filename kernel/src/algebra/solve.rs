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
        // v only occurs inside something like Log[v]: solve for that, then invert
        None if vars.iter().any(|w| w.contains(v)) => {
            let inner: Vec<&Expr> = vars.iter().filter(|w| w.contains(v)).collect();
            if inner.len() != 1 {
                if inner.iter().all(|w| w.has_head("Log") && w.args().len() == 1) {
                    return log_roots(k, e, &inner.into_iter().cloned().collect::<Vec<_>>(), v);
                }
                return Ok(Err(Unsolvable));
            }
            return inverse_roots(k, e, inner[0], v);
        }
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
                let rad = k.eval(&c("Times", vec![Expr::int(-1), cs[0].clone(), c("Power", vec![cs[n].clone(), Expr::int(-1)])]))?;
                let rad = tidy(k, &rad)?;
                let r = c("Power", vec![rad, num::rat(num::ib(1), num::ib(n as i64))]);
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

/// a1 Log[u1] + a2 Log[u2] + ... + rest = 0 with numbers ai and rest free of
/// v: u1^a1 u2^a2 ... = E^(-rest).
fn log_roots(k: &mut Kernel, e: &Expr, logs: &[Expr], v: &Expr) -> R<Result<Vec<Expr>, Unsolvable>> {
    let syms: Vec<Expr> = (0..logs.len()).map(|i| Expr::sym(&format!("Solve$L{}", i))).collect();
    let mut g = e.clone();
    for (l, s) in logs.iter().zip(&syms) {
        g = crate::ode::system::subst(&g, l, s);
    }
    let g = k.eval(&g)?;
    let mut coefs = Vec::new();
    let mut scale = 1i64;
    for s in &syms {
        let a = k.eval(&c("D", vec![g.clone(), s.clone()]))?;
        if !matches!(a, Expr::Int(_) | Expr::Rat(_)) {
            return Ok(Err(Unsolvable));
        }
        // integer exponents keep the equation polynomial
        let d = k.eval(&c("Denominator", vec![a.clone()]))?.as_i64().unwrap_or(1);
        scale = scale / gcd_i(scale, d) * d;
        coefs.push(a);
    }
    let mut prod = Vec::new();
    for (l, a) in logs.iter().zip(&coefs) {
        let a = k.eval(&c("Times", vec![a.clone(), Expr::int(scale)]))?;
        prod.push(c("Power", vec![l.args()[0].clone(), a]));
    }
    let zero = Expr::list(syms.iter().map(|s| c("Rule", vec![s.clone(), Expr::int(0)])).collect());
    let rest = k.eval(&c("ReplaceAll", vec![g, zero]))?;
    let rest = k.eval(&c("Times", vec![rest, Expr::int(scale)]))?;
    if rest.contains(v) || syms.iter().any(|s| rest.contains(s)) {
        return Ok(Err(Unsolvable));
    }
    let q = k.eval(&c("Plus", vec![c("Times", prod), c("Times", vec![Expr::int(-1), c("Power", vec![Expr::sym("E"), c("Times", vec![Expr::int(-1), rest])])])]))?;
    let q = k.eval(&c("Together", vec![q]))?;
    let q = k.eval(&c("Numerator", vec![q]))?;
    if vars_contain_nonpoly(&q, v) {
        return Ok(Err(Unsolvable));
    }
    k.message("Solve", "ifun", "Inverse functions are being used by Solve, so some solutions may not be found; use Reduce for complete solution information.");
    univariate_roots(k, &q, v)
}

fn gcd_i(a: i64, b: i64) -> i64 {
    if b == 0 { a.abs().max(1) } else { gcd_i(b, a % b) }
}

fn vars_contain_nonpoly(e: &Expr, v: &Expr) -> bool {
    poly::vars_of(&[e], true).iter().any(|w| w != v && w.contains(v))
}

/// The function inverse that undoes head: Sin -> ArcSin and so on.
fn inverse_of(h: &str) -> Option<&'static str> {
    Some(match h {
        "Sin" => "ArcSin",
        "Cos" => "ArcCos",
        "Tan" => "ArcTan",
        "Cot" => "ArcCot",
        "Sec" => "ArcSec",
        "Csc" => "ArcCsc",
        "Sinh" => "ArcSinh",
        "Cosh" => "ArcCosh",
        "Tanh" => "ArcTanh",
        "Coth" => "ArcCoth",
        "ArcSin" => "Sin",
        "ArcCos" => "Cos",
        "ArcTan" => "Tan",
        "ArcSinh" => "Sinh",
        "ArcCosh" => "Cosh",
        "ArcTanh" => "Tanh",
        _ => return None,
    })
}

/// Roots in v of e = 0 where v occurs only inside the single subexpression
/// w: find the values of w, then invert w == value for v.
fn inverse_roots(k: &mut Kernel, e: &Expr, w: &Expr, v: &Expr) -> R<Result<Vec<Expr>, Unsolvable>> {
    let vals = match univariate_roots(k, e, w)? {
        Ok(r) => r,
        Err(u) => return Ok(Err(u)),
    };
    let wa = w.args();
    let mut out = Vec::new();
    let mut check = false;
    for r in vals {
        // the inner expression and the value it must take
        let (inner, target) = match w.head().sym_name() {
            Some("Log") if wa.len() == 1 => (wa[0].clone(), c("Power", vec![Expr::sym("E"), r])),
            Some("Power") if wa.len() == 2 && !wa[1].contains(v) => {
                check = true;
                let root = c("Power", vec![r, c("Power", vec![wa[1].clone(), Expr::int(-1)])]);
                if let Expr::Rat(_) = &wa[1] {
                    // u^(2/3) = r has u = r^(3/2) and u = -r^(3/2)
                    let num_ = k.eval(&c("Numerator", vec![wa[1].clone()]))?;
                    if num_.as_i64().is_some_and(|n| n % 2 == 0) {
                        let q = k.eval(&c("Plus", vec![wa[0].clone(), c("Times", vec![Expr::int(1), root.clone()])]))?;
                        match univariate_roots(k, &q, v)? {
                            Ok(rs) => out.extend(rs),
                            Err(u) => return Ok(Err(u)),
                        }
                    }
                }
                (wa[0].clone(), root)
            }
            Some("Power") if wa.len() == 2 && !wa[0].contains(v) => {
                if num::is_zero(&r) {
                    continue; // b^u is never zero
                }
                let l = if wa[0].is_sym("E") { c("Log", vec![r]) } else { c("Times", vec![c("Log", vec![r]), c("Power", vec![c("Log", vec![wa[0].clone()]), Expr::int(-1)])]) };
                (wa[1].clone(), l)
            }
            Some(h) if wa.len() == 1 && inverse_of(h).is_some() => {
                check = h.starts_with("Arc");
                (wa[0].clone(), c(inverse_of(h).unwrap(), vec![r]))
            }
            _ => return Ok(Err(Unsolvable)),
        };
        let q = k.eval(&c("Plus", vec![inner, c("Times", vec![Expr::int(-1), target])]))?;
        match univariate_roots(k, &q, v)? {
            Ok(rs) => out.extend(rs),
            Err(u) => return Ok(Err(u)),
        }
    }
    if !w.has_head("Power") || !w.args()[0].contains(v) {
        k.message("Solve", "ifun", "Inverse functions are being used by Solve, so some solutions may not be found; use Reduce for complete solution information.");
    }
    if check {
        // powers like Sqrt and inverse functions can give spurious roots
        let mut kept = Vec::new();
        for r in out {
            let back = k.eval_quiet(&substitute_expr(e, v, &r))?;
            let size = if arith::numeric_q(k, &back) { arith::nvalue(k, &c("Abs", vec![back]))? } else { None };
            if !matches!(size, Some(x) if x > 1e-9) {
                kept.push(r);
            }
        }
        return Ok(Ok(kept));
    }
    Ok(Ok(out))
}

fn substitute_expr(e: &Expr, v: &Expr, val: &Expr) -> Expr {
    c("ReplaceAll", vec![e.clone(), c("Rule", vec![v.clone(), val.clone()])])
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
                let better = best.as_ref().is_none_or(|x| numeric && !x.4);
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
    // systems: FindRoot[{eqns}, {{x, x0}, {y, y0}}] or FindRoot[{eqns}, {x, x0}, {y, y0}]
    let starts: Vec<Expr> = if a.len() == 2 && a[1].is_list() && !a[1].args().is_empty() && a[1].args().iter().all(|s| s.is_list()) {
        a[1].args().to_vec()
    } else if a.len() > 2 && a[1..].iter().all(|s| s.is_list()) {
        a[1..].to_vec()
    } else {
        Vec::new()
    };
    if !starts.is_empty() && (starts.len() > 1 || a[0].is_list()) {
        return find_root_system(k, &a[0], &starts);
    }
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

/// Value of `g` with each variable set to its number.
fn numeric_with(k: &mut Kernel, g: &Expr, names: &[std::rc::Rc<str>], vals: &[f64]) -> R<Option<f64>> {
    if names.is_empty() {
        let v = arith::to_numeric(k, g)?;
        return Ok(num::num_f64(&v).filter(|x| x.is_finite()));
    }
    let (n0, rest) = (names[0].clone(), &names[1..]);
    k.with_var(&n0, Expr::Real(vals[0]), &mut |k| numeric_with(k, g, rest, &vals[1..]))
}

/// Newton's method for n equations in n unknowns, with the exact Jacobian and
/// step halving when a full step does not reduce the residual.
fn find_root_system(k: &mut Kernel, eqns: &Expr, starts: &[Expr]) -> R<Option<Expr>> {
    let eqs: Vec<Expr> = if eqns.is_list() { eqns.args().to_vec() } else { vec![eqns.clone()] };
    let mut vars = Vec::new();
    let mut names = Vec::new();
    let mut x = Vec::new();
    for s in starts {
        if s.args().len() != 2 {
            return Ok(None);
        }
        let v = s.args()[0].clone();
        match &v {
            Expr::Sym(n) => names.push(n.clone()),
            _ => return Ok(None),
        }
        let x0 = arith::to_numeric(k, &s.args()[1])?;
        match num::num_f64(&x0) {
            Some(x0) => x.push(x0),
            None => return Ok(None),
        }
        vars.push(v);
    }
    let n = vars.len();
    if eqs.len() != n {
        k.message("FindRoot", "nveq", "The number of equations does not match the number of variables.");
        return Ok(None);
    }
    let fs: Vec<Expr> = eqs
        .iter()
        .map(|q| if q.has_head("Equal") && q.args().len() == 2 { c("Plus", vec![q.args()[0].clone(), c("Times", vec![Expr::int(-1), q.args()[1].clone()])]) } else { q.clone() })
        .collect();
    let mut jac = Vec::new();
    for f in &fs {
        let mut row = Vec::new();
        for v in &vars {
            row.push(k.eval(&super::calculus::d(f, v))?);
        }
        jac.push(row);
    }
    let resid = |k: &mut Kernel, x: &[f64]| -> R<Option<Vec<f64>>> {
        let mut out = Vec::new();
        for f in &fs {
            match numeric_with(k, f, &names, x)? {
                Some(v) => out.push(v),
                None => return Ok(None),
            }
        }
        Ok(Some(out))
    };
    let norm = |v: &[f64]| v.iter().map(|t| t * t).sum::<f64>().sqrt();
    let mut fx = match resid(k, &x)? {
        Some(v) => v,
        None => {
            k.message("FindRoot", "nlnum", "The function value is not a number at the starting point.");
            return Ok(None);
        }
    };
    for _ in 0..200 {
        k.check_abort()?;
        if norm(&fx) == 0.0 {
            break;
        }
        // the Jacobian at x, then solve J dx = -f by elimination with pivoting
        let mut m = vec![vec![0.0; n + 1]; n];
        for i in 0..n {
            for j in 0..n {
                m[i][j] = match numeric_with(k, &jac[i][j], &names, &x)? {
                    Some(v) => v,
                    None => {
                        k.message("FindRoot", "nlnum", "The Jacobian is not a matrix of numbers at the current point.");
                        return Ok(None);
                    }
                };
            }
            m[i][n] = -fx[i];
        }
        let mut singular = false;
        for col in 0..n {
            let p = (col..n).max_by(|&r, &s| m[r][col].abs().total_cmp(&m[s][col].abs())).unwrap();
            if m[p][col].abs() < 1e-300 {
                singular = true;
                break;
            }
            m.swap(col, p);
            for r in 0..n {
                if r != col {
                    let f = m[r][col] / m[col][col];
                    for c2 in col..=n {
                        m[r][c2] -= f * m[col][c2];
                    }
                }
            }
        }
        if singular {
            k.message("FindRoot", "jsing", "Encountered a singular Jacobian; Newton's method cannot continue.");
            break;
        }
        let dx: Vec<f64> = (0..n).map(|i| m[i][n] / m[i][i]).collect();
        let mut t = 1.0;
        let mut moved = false;
        while t > 1e-10 {
            let xn: Vec<f64> = x.iter().zip(&dx).map(|(a, b)| a + t * b).collect();
            if let Some(fnew) = resid(k, &xn)? {
                if norm(&fnew) < norm(&fx) || t == 1.0 && norm(&fnew) == 0.0 {
                    x = xn;
                    fx = fnew;
                    moved = true;
                    break;
                }
            }
            t /= 2.0;
        }
        let small = dx.iter().zip(&x).all(|(d, xi)| (t * d).abs() <= 1e-15 * xi.abs().max(1.0));
        if !moved || small {
            break;
        }
    }
    if norm(&fx) > 1e-8 * (1.0 + x.iter().map(|v| v.abs()).fold(0.0, f64::max)) {
        k.message("FindRoot", "cvmit", "Failed to converge to the requested accuracy; the result may not be a root.");
    }
    Ok(Some(Expr::list(vars.into_iter().zip(x).map(|(v, xv)| c("Rule", vec![v, Expr::Real(xv)])).collect())))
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
/// n = s^2 m with m squarefree: (s, m), for a machine-size integer n.
fn square_part(n: &Expr) -> (Expr, Expr) {
    let v = match n.as_i64() {
        Some(v) if v != 0 && v.abs() < (1 << 40) => v,
        _ => return (Expr::int(1), n.clone()),
    };
    let (mut m, mut s) = (v.abs(), 1i64);
    let mut p = 2i64;
    while p * p <= m {
        while m % (p * p) == 0 {
            m /= p * p;
            s *= p;
        }
        p += 1;
    }
    (Expr::int(s), Expr::int(if v < 0 { -m } else { m }))
}

fn square_root(k: &mut Kernel, disc: &Expr) -> R<Expr> {
    let d = k.eval(disc)?;
    if d.is_number() || !d.contains_sym_any() {
        return Ok(c("Sqrt", vec![d]));
    }
    let d = tidy(k, &d)?;
    let fl = k.eval(&c("FactorList", vec![d.clone()]))?;
    if fl.is_list() && fl.args().len() > 1 {
        // square factors come out of the root, the rest stays inside
        let mut out = Vec::new();
        let mut inside = Vec::new();
        for item in fl.args() {
            let (f, e) = (&item.args()[0], item.args()[1].as_i64().unwrap_or(1));
            if f.is_number() {
                inside.push(k.eval(&c("Power", vec![f.clone(), Expr::int(e)]))?);
            } else {
                if e >= 2 {
                    out.push(c("Power", vec![f.clone(), Expr::int(e / 2)]));
                }
                if e % 2 == 1 {
                    inside.push(f.clone());
                }
            }
        }
        // the square part of a numeric factor comes out too: Sqrt[-4 u] = 2 Sqrt[-u]
        for f in &inside {
            if let Expr::Int(_) = f {
                let (sq, _) = square_part(f);
                if !num::is_exact_one(&sq) {
                    out.push(sq);
                }
            }
        }
        if out.is_empty() {
            // nothing came out of the root: keep it as it was
            return Ok(c("Sqrt", vec![d]));
        }
        // what stays inside is d divided by the square of what came out
        let outside = k.eval(&c("Times", out.clone()))?;
        let rest = k.eval(&c("Times", vec![d.clone(), c("Power", vec![outside, Expr::int(-2)])]))?;
        let rest = tidy(k, &rest)?;
        out.push(c("Sqrt", vec![rest]));
        return Ok(c("Times", out));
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
