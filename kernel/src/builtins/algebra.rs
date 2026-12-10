//! Algebra, calculus and equation-solving built-ins.

use super::{argc, argr, c};
use crate::algebra::{apart, calculus, poly, ratfun, solve};
use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::num::{self, RBig};

fn none() -> R<Option<Expr>> {
    Ok(None)
}

macro_rules! tri {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(f) => return Some(Err(f)),
        }
    };
}

/// Heads that Expand, Factor, Together and friends thread over.
fn threads(e: &Expr) -> bool {
    matches!(
        e.head_name(),
        Some("List") | Some("Equal") | Some("Unequal") | Some("Less") | Some("Greater") | Some("LessEqual") | Some("GreaterEqual") | Some("Rule") | Some("And") | Some("Or") | Some("Not")
    )
}

fn thread(k: &mut Kernel, e: &Expr, f: &mut dyn FnMut(&mut Kernel, &Expr) -> R<Expr>) -> R<Expr> {
    if threads(e) {
        let mut v = Vec::new();
        for a in e.args() {
            v.push(thread(k, a, f)?);
        }
        return k.eval(&e.with_args(v));
    }
    f(k, e)
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    let a = e.args();
    Some(match name {
        "Expand" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            thread(k, &a[0], &mut expand).map(Some)
        }
        "ExpandAll" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            expand_all(k, &a[0]).map(Some)
        }
        "Together" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            thread(k, &a[0], &mut together).map(Some)
        }
        "Cancel" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            thread(k, &a[0], &mut |k, x| {
                if x.has_head("Plus") {
                    let mut v = Vec::new();
                    for t in x.args() {
                        v.push(together(k, t)?);
                    }
                    k.eval(&c("Plus", v))
                } else {
                    together(k, x)
                }
            })
            .map(Some)
        }
        "Factor" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            thread(k, &a[0], &mut factor).map(Some)
        }
        "FactorList" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            factor_list(k, &a[0])
        }
        "Apart" => {
            if !argr(k, e, 1, 2) {
                return Some(none());
            }
            apart_expr(k, &a[0], a.get(1))
        }
        "Coefficient" => {
            if !argr(k, e, 2, 3) {
                return Some(none());
            }
            let (x, mut n) = base_power(&a[1]);
            if let Some(m) = a.get(2) {
                match m.as_i64() {
                    Some(m) => n *= m,
                    None => return Some(none()),
                }
            }
            let terms = tri!(grouped(k, &a[0], &x));
            let parts: Vec<Expr> = terms.into_iter().filter(|(d, _)| *d == n).map(|(_, c)| c).collect();
            k.eval(&c("Plus", parts)).map(Some)
        }
        "Exponent" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            let terms = tri!(grouped(k, &a[0], &a[1]));
            match terms.iter().map(|(d, _)| *d).max() {
                Some(m) => Ok(Some(Expr::int(m))),
                None => Ok(Some(c("Times", vec![Expr::int(-1), Expr::sym("Infinity")]))),
            }
        }
        "CoefficientList" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            let terms = tri!(grouped(k, &a[0], &a[1]));
            if terms.iter().any(|(d, _)| *d < 0) {
                return Some(none());
            }
            let max = terms.iter().map(|(d, _)| *d).max().unwrap_or(-1);
            let mut out = Vec::new();
            for d in 0..=max {
                let parts: Vec<Expr> = terms.iter().filter(|(x, _)| *x == d).map(|(_, c)| c.clone()).collect();
                out.push(tri!(k.eval(&c("Plus", parts))));
            }
            Ok(Some(Expr::list(out)))
        }
        "TrigReduce" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            thread(k, &a[0], &mut |k, x| {
                let r = trig_reduce(k, x)?;
                together(k, &r)
            })
            .map(Some)
        }
        "Collect" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            let vars: Vec<Expr> = if a[1].is_list() { a[1].args().to_vec() } else { vec![a[1].clone()] };
            collect(k, &a[0], &vars).map(Some)
        }
        "Variables" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            let ex = tri!(k.eval(&c("Expand", vec![a[0].clone()])));
            Ok(Some(Expr::list(poly::vars_of(&[&ex], true))))
        }
        "PolynomialQ" => {
            if !argr(k, e, 1, 2) {
                return Some(none());
            }
            let vars: Vec<Expr> = match a.get(1) {
                Some(v) if v.is_list() => v.args().to_vec(),
                Some(v) => vec![v.clone()],
                None => poly::vars_of(&[&a[0]], true),
            };
            Ok(Some(Expr::boolean(is_poly(&a[0], &vars))))
        }
        "PolynomialGCD" | "PolynomialLCM" => {
            if !argr(k, e, 1, usize::MAX) {
                return Some(none());
            }
            poly_gcd_lcm(k, name == "PolynomialGCD", a)
        }
        "PolynomialQuotient" | "PolynomialRemainder" => {
            if !argc(k, e, 3) {
                return Some(none());
            }
            match tri!(poly_divide(k, &a[0], &a[1], &a[2])) {
                Some((q, r)) => Ok(Some(if name == "PolynomialQuotient" { q } else { r })),
                None => none(),
            }
        }
        "Simplify" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            simplify(k, &a[0]).map(Some)
        }
        "D" => calculus::d_builtin(k, e),
        "Solve" => solve::solve(k, e, "Solve"),
        "NSolve" => solve::nsolve(k, e),
        "FindRoot" => solve::find_root(k, e),
        "Root" => none(),
        "Series" => crate::algebra::series::series_builtin(k, e),
        "Limit" => crate::algebra::limit::limit_builtin(k, e),
        "Integrate" => crate::algebra::integrate::integrate_builtin(k, e),
        "NIntegrate" => crate::algebra::integrate::nintegrate_builtin(k, e),
        "Normal" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            crate::algebra::series::normal(k, &a[0]).map(Some)
        }
        _ => return None,
    })
}

// ---------------------------------------------------------------------------

fn size_guard(k: &mut Kernel, e: &Expr) -> bool {
    // refuse expansions with an absurd number of terms
    fn worst(e: &Expr) -> f64 {
        match e {
            Expr::Fn(n) => {
                let mut w = n.args.iter().map(worst).fold(1.0, f64::max);
                if e.has_head("Power") && n.args.len() == 2 && n.args[0].has_head("Plus") {
                    if let Some(p) = n.args[1].as_i64() {
                        if p > 0 {
                            w = w.max(poly::expansion_size(n.args[0].args().len(), p as u32));
                        }
                    }
                }
                if e.has_head("Times") {
                    let prod: f64 = n.args.iter().map(|a| if a.has_head("Plus") { a.args().len() as f64 } else { worst(a) }).product();
                    w = w.max(prod);
                }
                w
            }
            _ => 1.0,
        }
    }
    if worst(e) > 2.0e6 {
        k.message("Expand", "toobig", "The expanded result would have more than two million terms.");
        return false;
    }
    true
}

pub fn expand(k: &mut Kernel, e: &Expr) -> R<Expr> {
    if e.is_atom() || !size_guard(k, e) {
        return Ok(e.clone());
    }
    let vars = poly::vars_of(&[e], false);
    match poly::to_poly(e, &vars) {
        Some(p) => k.eval(&poly::from_poly(&p, &vars)),
        None => Ok(e.clone()),
    }
}

fn expand_all(k: &mut Kernel, e: &Expr) -> R<Expr> {
    match e {
        Expr::Fn(n) => {
            let mut args = Vec::new();
            for a in &n.args {
                args.push(expand_all(k, a)?);
            }
            let inner = k.eval(&Expr::new(n.head.clone(), args))?;
            // a denominator: (x - 1)^-2 becomes 1/(1 - 2 x + x^2)
            if inner.has_head("Power") && inner.args().len() == 2 {
                if let Some(m) = inner.args()[1].as_i64() {
                    if m < 0 && inner.args()[0].has_head("Plus") {
                        let up = expand(k, &c("Power", vec![inner.args()[0].clone(), Expr::int(-m)]))?;
                        return k.eval(&c("Power", vec![up, Expr::int(-1)]));
                    }
                }
            }
            thread(k, &inner, &mut expand)
        }
        _ => Ok(e.clone()),
    }
}

pub fn together(k: &mut Kernel, e: &Expr) -> R<Expr> {
    if e.is_atom() {
        return Ok(e.clone());
    }
    let vars = poly::vars_of(&[e], true);
    match ratfun::to_ratfun(e, &vars) {
        Ok(r) => k.eval(&ratfun::from_ratfun(&r, &vars)),
        Err(_) => {
            k.message("Power", "infy", "Infinite expression 1/0 encountered.");
            Ok(Expr::sym("ComplexInfinity"))
        }
    }
}

fn factor(k: &mut Kernel, e: &Expr) -> R<Expr> {
    if e.is_atom() {
        return Ok(e.clone());
    }
    let vars = poly::vars_of(&[e], true);
    let r = match ratfun::to_ratfun(e, &vars) {
        Ok(r) => r,
        Err(_) => return Ok(e.clone()),
    };
    // machine numbers anywhere: factoring is not defined, leave e alone
    if !r.num.is_exact() || r.den.iter().any(|(d, _)| !d.is_exact()) {
        return Ok(e.clone());
    }
    let (cn, facs) = poly::factor(&r.num);
    let mut fs: Vec<Expr> = vec![cn];
    for (f, m) in facs {
        fs.push(c("Power", vec![poly::from_poly(&f, &vars), Expr::int(m as i64)]));
    }
    // denominators contribute negative powers
    for (d, m) in &r.den {
        let (cd, dfs) = poly::factor(d);
        fs.push(c("Power", vec![cd, Expr::int(-(*m as i64))]));
        for (f, e) in dfs {
            fs.push(c("Power", vec![poly::from_poly(&f, &vars), Expr::int(-((e * m) as i64))]));
        }
    }
    k.eval(&c("Times", fs))
}

fn factor_list(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let vars = poly::vars_of(&[e], false);
    let p = match poly::to_poly(e, &vars) {
        Some(p) if p.is_exact() => p,
        _ => return Ok(None),
    };
    let (cn, facs) = poly::factor(&p);
    let mut out = vec![Expr::list(vec![cn, Expr::int(1)])];
    for (f, m) in facs {
        let fe = k.eval(&poly::from_poly(&f, &vars))?;
        out.push(Expr::list(vec![fe, Expr::int(m as i64)]));
    }
    Ok(Some(Expr::list(out)))
}

fn apart_expr(k: &mut Kernel, e: &Expr, var: Option<&Expr>) -> R<Option<Expr>> {
    let vars = poly::vars_of(&[e], true);
    let x = match var {
        Some(x) => x.clone(),
        None if vars.len() == 1 => vars[0].clone(),
        None if vars.is_empty() => return Ok(Some(e.clone())),
        None => return Ok(None),
    };
    if !vars.contains(&x) {
        return Ok(Some(e.clone()));
    }
    if vars.len() != 1 {
        k.message("Apart", "params", "Partial fractions with symbolic parameters are planned for a later round.");
        return Ok(None);
    }
    let (_, n, d) = match ratfun::num_den(e) {
        Ok(x) => x,
        Err(_) => return Ok(None),
    };
    if !n.is_exact() || !d.is_exact() {
        return Ok(None);
    }
    let q = |p: &poly::Poly| -> Vec<RBig> { p.coeffs_in(0).iter().map(|c| num::to_rat(&c.const_val()).unwrap()).collect() };
    let (nq, dq) = (q(&n), q(&d));
    if dq.len() <= 1 {
        return Ok(Some(k.eval(&c("Expand", vec![e.clone()]))?));
    }
    let res = apart::apart(&nq, &dq);
    let to_e = |p: &[RBig]| -> Expr {
        let terms: Vec<Expr> = p
            .iter()
            .enumerate()
            .map(|(i, c0)| c("Times", vec![num::mk_rat(c0.clone()), c("Power", vec![x.clone(), Expr::int(i as i64)])]))
            .collect();
        c("Plus", terms)
    };
    let mut terms = vec![to_e(&res.poly_part)];
    for (b, p, m) in &res.terms {
        let pe = k.eval(&to_e(p))?;
        terms.push(c("Times", vec![to_e(b), c("Power", vec![pe, Expr::int(-(*m as i64))])]));
    }
    // each numerator over its factor is already in lowest terms
    let mut out = Vec::new();
    for t in terms {
        out.push(k.eval(&t)?);
    }
    Ok(Some(k.eval(&c("Plus", out))?))
}

/// x^n -> (x, n); anything else -> (e, 1).
fn base_power(e: &Expr) -> (Expr, i64) {
    if e.has_head("Power") && e.args().len() == 2 {
        if let Some(n) = e.args()[1].as_i64() {
            return (e.args()[0].clone(), n);
        }
    }
    (e.clone(), 1)
}

/// Expand e and split each term into (power of x, coefficient).
fn grouped(k: &mut Kernel, e: &Expr, x: &Expr) -> R<Vec<(i64, Expr)>> {
    let ex = k.eval(&c("Expand", vec![e.clone()]))?;
    if num::is_exact_zero(&ex) {
        return Ok(vec![]);
    }
    let terms: Vec<Expr> = if ex.has_head("Plus") { ex.args().to_vec() } else { vec![ex] };
    let mut out = Vec::new();
    for t in terms {
        let factors: Vec<Expr> = if t.has_head("Times") { t.args().to_vec() } else { vec![t] };
        let mut d = 0i64;
        let mut rest = Vec::new();
        for f in factors {
            if f == *x {
                d += 1;
            } else if f.has_head("Power") && f.args()[0] == *x && f.args()[1].as_i64().is_some() {
                d += f.args()[1].as_i64().unwrap();
            } else {
                rest.push(f);
            }
        }
        out.push((d, k.eval(&c("Times", rest))?));
    }
    Ok(out)
}

fn collect(k: &mut Kernel, e: &Expr, vars: &[Expr]) -> R<Expr> {
    if vars.is_empty() {
        return Ok(e.clone());
    }
    let x = &vars[0];
    let terms = grouped(k, e, x)?;
    let mut degs: Vec<i64> = terms.iter().map(|(d, _)| *d).collect();
    degs.sort();
    degs.dedup();
    let mut out = Vec::new();
    for d in degs {
        let parts: Vec<Expr> = terms.iter().filter(|(x, _)| *x == d).map(|(_, c)| c.clone()).collect();
        let coef = k.eval(&c("Plus", parts))?;
        let coef = collect(k, &coef, &vars[1..])?;
        out.push(c("Times", vec![coef, c("Power", vec![x.clone(), Expr::int(d)])]));
    }
    k.eval(&c("Plus", out))
}

fn is_poly(e: &Expr, vars: &[Expr]) -> bool {
    if vars.iter().all(|v| !e.contains(v)) || vars.contains(e) {
        return true;
    }
    if e.has_head("Plus") || e.has_head("Times") {
        return e.args().iter().all(|a| is_poly(a, vars));
    }
    if e.has_head("Power") && e.args().len() == 2 {
        if let Some(n) = e.args()[1].as_i64() {
            return n >= 0 && is_poly(&e.args()[0], vars);
        }
    }
    false
}

fn poly_gcd_lcm(k: &mut Kernel, is_gcd: bool, a: &[Expr]) -> R<Option<Expr>> {
    let refs: Vec<&Expr> = a.iter().collect();
    let vars = poly::vars_of(&refs, false);
    let mut ps = Vec::new();
    for x in a {
        match poly::to_poly(x, &vars) {
            Some(p) if p.is_exact() => ps.push(p),
            _ => return Ok(None),
        }
    }
    let mut acc = ps[0].clone();
    let mut content = acc.content_num();
    for p in &ps[1..] {
        if is_gcd {
            acc = poly::gcd(&acc, p);
        } else {
            let g = poly::gcd(&acc, p);
            acc = acc.mul(p).div_exact(&g).unwrap_or_else(|| acc.mul(p));
        }
        // integer contents combine by gcd (or lcm)
        let pc = p.content_num();
        content = match (&content, &pc) {
            (Expr::Int(x), Expr::Int(y)) => {
                let g = num::ib_gcd(x, y);
                if is_gcd {
                    Expr::Int(g)
                } else if num::ib_is_zero(&g) {
                    Expr::int(0)
                } else {
                    Expr::Int(num::ib_abs(&(x / &g * y)))
                }
            }
            _ => Expr::int(1),
        };
    }
    let (_, prim) = acc.primitive();
    let content = num::abs(&content);
    Ok(Some(k.eval(&c("Expand", vec![c("Times", vec![content, poly::from_poly(&prim, &vars)])]))?))
}

/// Long division of p by q in x, with coefficients simplified by Together.
fn poly_divide(k: &mut Kernel, p: &Expr, q: &Expr, x: &Expr) -> R<Option<(Expr, Expr)>> {
    let cl = |k: &mut Kernel, e: &Expr| -> R<Option<Vec<Expr>>> {
        let v = k.eval(&c("CoefficientList", vec![e.clone(), x.clone()]))?;
        Ok(if v.is_list() { Some(v.args().to_vec()) } else { None })
    };
    let (mut r, d) = match (cl(k, p)?, cl(k, q)?) {
        (Some(a), Some(b)) if !b.is_empty() => (a, b),
        _ => return Ok(None),
    };
    let lb = d.last().unwrap().clone();
    if num::is_zero(&lb) {
        return Ok(None);
    }
    let mut quot = vec![Expr::int(0); r.len().saturating_sub(d.len()) + 1];
    while r.len() >= d.len() && !r.is_empty() {
        let coef = k.eval(&c("Together", vec![c("Times", vec![r.last().unwrap().clone(), c("Power", vec![lb.clone(), Expr::int(-1)])])]))?;
        let s = r.len() - d.len();
        for (i, di) in d.iter().enumerate() {
            let v = c("Plus", vec![r[i + s].clone(), c("Times", vec![Expr::int(-1), coef.clone(), di.clone()])]);
            r[i + s] = k.eval(&c("Together", vec![v]))?;
        }
        quot[s] = coef;
        r.pop();
        while r.last().is_some_and(num::is_exact_zero) {
            r.pop();
        }
    }
    let build = |k: &mut Kernel, cs: &[Expr]| -> R<Expr> {
        let terms: Vec<Expr> = cs.iter().enumerate().map(|(i, c0)| c("Times", vec![c0.clone(), c("Power", vec![x.clone(), Expr::int(i as i64)])])).collect();
        k.eval(&c("Plus", terms))
    };
    Ok(Some((build(k, &quot)?, build(k, &r)?)))
}

// ---------------------------------------------------------------------------
// Simplify
// ---------------------------------------------------------------------------

const TRIG_RULES: &str = "{
  c_. Sin[a_]^2 + c_. Cos[a_]^2 + r___ :> c + r,
  c_?NumberQ + d_?NumberQ Sin[a_]^2 + r___ :> (c Cos[a]^2 + r) /; c == -d,
  c_?NumberQ + d_?NumberQ Cos[a_]^2 + r___ :> (c Sin[a]^2 + r) /; c == -d,
  Sin[a_] Cos[a_]^-1 r___ :> Tan[a] r,
  Cos[a_] Sin[a_]^-1 r___ :> Cot[a] r,
  c_. Sin[a_] Cos[a_] r___ :> c/2 Sin[2 a] r
}";

fn complexity(e: &Expr) -> (usize, usize) {
    (solve::leaf_count(e), crate::format::standard(e).len())
}

pub fn simplify(k: &mut Kernel, e: &Expr) -> R<Expr> {
    if threads(e) {
        return thread(k, e, &mut |k, x| simplify(k, x));
    }
    if e.is_atom() {
        return Ok(e.clone());
    }
    // simplify inside other functions first
    let e1 = match e {
        Expr::Fn(n) if !matches!(n.head.sym_name(), Some("Plus") | Some("Times") | Some("Power")) => {
            let mut args = Vec::new();
            for a in &n.args {
                args.push(simplify(k, a)?);
            }
            k.eval(&Expr::new(n.head.clone(), args))?
        }
        _ => e.clone(),
    };
    let rules = crate::parse::parse_one(TRIG_RULES).map(|r| k.eval(&r));
    let rules = match rules {
        Ok(r) => Some(r?),
        Err(_) => None,
    };
    let mut cands = vec![e1.clone()];
    let t = together(k, &e1)?;
    cands.push(t.clone());
    cands.push(factor(k, &t)?);
    cands.push(thread(k, &e1, &mut expand)?);
    if let Some(r) = &rules {
        let base = cands.clone();
        for cnd in base {
            let v = k.eval(&c("ReplaceRepeated", vec![cnd, r.clone()]))?;
            let tv = together(k, &v)?;
            cands.push(v);
            cands.push(tv);
        }
    }
    let mut best = cands[0].clone();
    let mut score = complexity(&best);
    for cnd in cands {
        let s = complexity(&cnd);
        if s < score {
            best = cnd;
            score = s;
        }
    }
    Ok(best)
}


/// TrigReduce: products and powers of Sin and Cos written as sums of Sin and
/// Cos of combined arguments, Sin[a] Cos[b] = (Sin[a + b] + Sin[a - b])/2 etc.
pub fn trig_reduce(k: &mut Kernel, e: &Expr) -> R<Expr> {
    if !e.contains_sym("Sin") && !e.contains_sym("Cos") {
        return Ok(e.clone());
    }
    let ex = expand(k, e)?;
    let terms: Vec<Expr> = if ex.has_head("Plus") { ex.args().to_vec() } else { vec![ex.clone()] };
    let mut out = Vec::new();
    for t in terms {
        out.push(reduce_term(k, &t)?);
    }
    let r = k.eval(&c("Plus", out))?;
    expand(k, &r)
}

fn reduce_term(k: &mut Kernel, t: &Expr) -> R<Expr> {
    let factors: Vec<Expr> = if t.has_head("Times") { t.args().to_vec() } else { vec![t.clone()] };
    let mut trig: Vec<(bool, Expr)> = Vec::new();
    let mut rest = Vec::new();
    for f in factors {
        let (base, n) = match (f.has_head("Power"), f.args().get(1).and_then(|p| p.as_i64())) {
            (true, Some(n)) if n > 0 && n <= 16 => (f.args()[0].clone(), n as usize),
            _ => (f.clone(), 1),
        };
        if (base.has_head("Sin") || base.has_head("Cos")) && base.args().len() == 1 {
            for _ in 0..n {
                trig.push((base.has_head("Sin"), base.args()[0].clone()));
            }
        } else {
            rest.push(f);
        }
    }
    if trig.len() < 2 {
        return Ok(t.clone());
    }
    let half = num::rat(num::ib(1), num::ib(2));
    let neg = |e: Expr| c("Times", vec![Expr::int(-1), e]);
    // a sum of (coefficient, is_sin, argument), multiplied out one factor at a time
    let mut terms: Vec<(Expr, bool, Expr)> = vec![(Expr::int(1), trig[0].0, trig[0].1.clone())];
    for (s2, b) in &trig[1..] {
        let mut next: Vec<(Expr, bool, Expr)> = Vec::new();
        for (cf, s1, a) in &terms {
            let h = k.eval(&c("Times", vec![half.clone(), cf.clone()]))?;
            let sum = k.eval(&c("Plus", vec![a.clone(), b.clone()]))?;
            let mut dif = k.eval(&c("Plus", vec![a.clone(), neg(b.clone())]))?;
            let mut sflip = false;
            if dif.has_head("Plus") && crate::format::is_negative_term(&dif.args()[0]) {
                // Sin[-x + y] = -Sin[x - y]
                dif = k.eval(&neg(dif))?;
                sflip = true;
            }
            let mh = k.eval(&neg(h.clone()))?;
            let (hs, mhs) = if sflip { (mh.clone(), h.clone()) } else { (h.clone(), mh.clone()) };
            match (s1, s2) {
                (true, true) => {
                    next.push((h, false, dif));
                    next.push((mh, false, sum));
                }
                (false, false) => {
                    next.push((h.clone(), false, dif));
                    next.push((h, false, sum));
                }
                (true, false) => {
                    next.push((h.clone(), true, sum));
                    next.push((hs, true, dif));
                }
                (false, true) => {
                    next.push((h, true, sum));
                    next.push((mhs, true, dif));
                }
            }
        }
        // merge equal terms so repeated factors stay small
        let mut merged: Vec<(Expr, bool, Expr)> = Vec::new();
        for (cf, s, a) in next {
            match merged.iter_mut().find(|m| m.1 == s && m.2 == a) {
                Some(m) => m.0 = k.eval(&c("Plus", vec![m.0.clone(), cf]))?,
                None => merged.push((cf, s, a)),
            }
        }
        terms = merged;
    }
    let sum = c("Plus", terms.into_iter().map(|(cf, sn, a)| c("Times", vec![cf, c(if sn { "Sin" } else { "Cos" }, vec![a])])).collect());
    rest.push(sum);
    k.eval(&c("Times", rest))
}
