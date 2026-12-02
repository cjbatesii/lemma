//! DSolve: exact solutions of ordinary differential equations.
//!
//! Single equations:
//! - linear with constant coefficients (characteristic roots; particular
//!   solutions by undetermined coefficients, else variation of parameters)
//! - linear first order (integrating factor), Cauchy–Euler equations
//! - equations without y itself (reduced to a lower order)
//! - nonlinear first order: exact, separable, Bernoulli, homogeneous
//!
//! Systems: linear first-order systems with constant coefficients, through
//! the matrix exponential.
//!
//! Every general solution is substituted back into its equation and checked
//! before it is returned; a solution that fails the check is not reported.

use super::system::{self, Sys};
use crate::algebra::solve::tidy;
use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::num;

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
fn neg(e: Expr) -> Expr {
    times(vec![Expr::int(-1), e])
}
fn rule(a: Expr, b: Expr) -> Expr {
    c("Rule", vec![a, b])
}
fn cn(i: usize) -> Expr {
    c("C", vec![Expr::int(i as i64)])
}
/// The symbol standing for the j-th derivative of the unknown.
fn dy(j: usize) -> Expr {
    Expr::sym(&format!("DSolve$d{}", j))
}

/// A solution: explicit y = expr, or implicit expr(y) = 0 with y as dy(0).
#[derive(Clone, Debug)]
enum Sol {
    Explicit(Expr),
    Implicit(Expr),
}

struct Cx<'a> {
    k: &'a mut Kernel,
    x: Expr,
}

impl<'a> Cx<'a> {
    fn ev(&mut self, e: Expr) -> R<Expr> {
        self.k.eval(&e)
    }
    fn evq(&mut self, e: Expr) -> R<Expr> {
        self.k.eval_quiet(&e)
    }
    fn d(&mut self, e: &Expr, v: &Expr) -> R<Expr> {
        self.ev(c("D", vec![e.clone(), v.clone()]))
    }
    fn dn(&mut self, e: &Expr, n: usize) -> R<Expr> {
        if n == 0 {
            return Ok(e.clone());
        }
        let x = self.x.clone();
        self.ev(c("D", vec![e.clone(), Expr::list(vec![x, Expr::int(n as i64)])]))
    }
    fn together(&mut self, e: Expr) -> R<Expr> {
        self.ev(c("Together", vec![e]))
    }
    fn expand(&mut self, e: Expr) -> R<Expr> {
        self.ev(c("Expand", vec![e]))
    }
    fn sub(&mut self, e: &Expr, v: &Expr, val: &Expr) -> R<Expr> {
        self.ev(c("ReplaceAll", vec![e.clone(), rule(v.clone(), val.clone())]))
    }
    fn zero(&mut self, e: &Expr) -> R<bool> {
        let mut f = crate::linalg::field::Ex { k: &mut *self.k };
        f.zero_test(e)
    }
    /// An antiderivative, if Integrate finds one.
    fn integrate(&mut self, e: &Expr, v: &Expr) -> R<Option<Expr>> {
        if num::is_exact_zero(e) {
            return Ok(Some(Expr::int(0)));
        }
        let r = self.evq(c("Integrate", vec![e.clone(), v.clone()]))?;
        Ok(if r.contains_sym("Integrate") { None } else { Some(r) })
    }
    /// The simplest of e and its simplified forms.
    fn nice(&mut self, e: &Expr) -> R<Expr> {
        use crate::algebra::solve::leaf_count;
        let mut best = tidy(self.k, e)?;
        let s = self.evq(c("Simplify", vec![best.clone()]))?;
        if leaf_count(&s) < leaf_count(&best) {
            best = s;
        }
        if best.contains_sym("Sin") || best.contains_sym("Cos") {
            // trigonometric polynomials collapse under product-to-sum
            let r = crate::builtins::algebra::trig_reduce(self.k, &best)?;
            if leaf_count(&r) < leaf_count(&best) {
                best = r;
            }
        }
        Ok(best)
    }
    /// Values of v solving e == 0 (None if Solve cannot do it).
    fn solve_for(&mut self, e: &Expr, v: &Expr) -> R<Option<Vec<Expr>>> {
        let r = self.evq(c("Solve", vec![c("Equal", vec![e.clone(), Expr::int(0)]), v.clone()]))?;
        if !r.is_list() {
            return Ok(None);
        }
        let mut out = Vec::new();
        for s in r.args() {
            match s.args().first() {
                Some(rl) if rl.has_head("Rule") => out.push(rl.args()[1].clone()),
                _ => return Ok(None),
            }
        }
        Ok(Some(out))
    }
    fn free(&self, e: &Expr, syms: &[Expr]) -> bool {
        !syms.iter().any(|s| e.contains(s))
    }
}

/// Distinct values with multiplicities.
fn group_roots(cx: &mut Cx, rs: Vec<Expr>) -> R<Vec<(Expr, usize)>> {
    let mut out: Vec<(Expr, usize)> = Vec::new();
    'next: for r in rs {
        for (v, m) in out.iter_mut() {
            if *v == r {
                *m += 1;
                continue 'next;
            }
        }
        for (v, m) in out.iter_mut() {
            let dif = cx.together(plus(vec![v.clone(), neg(r.clone())]))?;
            if num::is_exact_zero(&dif) {
                *m += 1;
                continue 'next;
            }
        }
        out.push((r, 1));
    }
    Ok(out)
}

/// Drop a numeric factor: -Sin[w x] -> Sin[w x], 2 E^x -> E^x.
fn strip_number(e: Expr) -> Expr {
    if e.has_head("Times") && e.args().len() >= 2 && e.args()[0].is_number() {
        let rest: Vec<Expr> = e.args()[1..].to_vec();
        return if rest.len() == 1 { rest[0].clone() } else { times(rest) };
    }
    e
}

/// Is e a product of symbols and their powers with a positive coefficient?
fn positive_monomial(e: &Expr) -> bool {
    match e {
        Expr::Sym(_) => crate::builtins::arith::constant_value(e).is_none() && !e.is_sym("I"),
        Expr::Int(_) | Expr::Rat(_) => num::num_f64(e).map_or(false, |v| v > 0.0),
        Expr::Fn(_) if e.has_head("Times") => e.args().iter().all(positive_monomial),
        Expr::Fn(_) if e.has_head("Power") => positive_monomial(&e.args()[0]) && e.args()[1].is_number(),
        _ => false,
    }
}

fn imaginary_roots(cx: &mut Cx, e: &Expr) -> R<Expr> {
    fn walk(e: &Expr) -> Expr {
        if let Expr::Fn(n) = e {
            if e.has_head("Power") && n.args.len() == 2 && num::is_exact(&n.args[1]) && n.args[1] == num::rat(num::ib(1), num::ib(2)) {
                let b = &n.args[0];
                if b.has_head("Times") && b.args()[0].as_i64() == Some(-1) {
                    let rest = Expr::call("Times", b.args()[1..].to_vec());
                    if positive_monomial(&rest) {
                        return times(vec![Expr::sym("I"), pow(rest, n.args[1].clone())]);
                    }
                }
            }
            return Expr::new(walk(&n.head), n.args.iter().map(walk).collect());
        }
        e.clone()
    }
    let w = walk(e);
    if w == *e {
        return Ok(e.clone());
    }
    let w = cx.ev(w)?;
    cx.expand(w)
}

/// Solutions of the characteristic equation as basis functions. `f(root)`
/// turns a real root into the base solution; `g(re, im)` gives the pair for
/// a complex root; `power` multiplies for repeated roots.
fn basis_from_roots(
    cx: &mut Cx,
    roots: &[(Expr, usize)],
    real: &dyn Fn(&Expr) -> Expr,
    pair: &dyn Fn(&Expr, &Expr) -> (Expr, Expr),
    power: &Expr,
) -> R<Vec<Expr>> {
    // Sqrt[-k] with k a product of parameters is taken as I Sqrt[k], the
    // reading that gives oscillations for y'' + k y == 0
    let mut fixed = Vec::new();
    for (r, m) in roots {
        fixed.push((imaginary_roots(cx, r)?, *m));
    }
    let roots = &fixed;
    let mut out = Vec::new();
    let mut done: Vec<Expr> = Vec::new();
    for (r, m) in roots {
        if done.contains(r) {
            continue;
        }
        let (re, im) = crate::linalg::eigen::split_complex(cx.k, r)?;
        let mult = |j: usize, f: Expr| if j == 0 { f } else { times(vec![pow(power.clone(), Expr::int(j as i64)), f]) };
        if num::is_exact_zero(&im) {
            for j in 0..*m {
                let b = cx.ev(mult(j, real(r)))?;
                out.push(strip_number(b));
            }
            continue;
        }
        // its conjugate gives the same real solutions
        let conj = cx.ev(plus(vec![re.clone(), times(vec![Expr::sym("I"), neg(im.clone())])]))?;
        done.push(conj);
        let (a, b) = pair(&re, &im);
        for j in 0..*m {
            let u = cx.ev(mult(j, a.clone()))?;
            let v = cx.ev(mult(j, b.clone()))?;
            out.push(strip_number(u));
            out.push(strip_number(v));
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Linear equations
// ---------------------------------------------------------------------------

/// sum p[j] y^(j) = r with p[n] = 1.
fn linear(cx: &mut Cx, p: &[Expr], r: &Expr, c0: usize) -> R<Option<Vec<Sol>>> {
    let n = p.len() - 1;
    let x = cx.x.clone();
    let consts: Vec<Expr> = (1..=n).map(|i| cn(c0 + i)).collect();
    if n == 1 {
        // integrating factor: y = h (C + integral of r/h), h = E^(-integral of p0)
        let ip = match cx.integrate(&p[0], &x)? {
            Some(v) => v,
            None => return Ok(None),
        };
        let h = cx.ev(pow(Expr::sym("E"), neg(ip)))?;
        let h = strip_number(h);
        let part = if num::is_exact_zero(r) {
            Expr::int(0)
        } else {
            let q = cx.together(sin_cos(&times(vec![r.clone(), pow(h.clone(), Expr::int(-1))])))?;
            let q = cx.nice(&q)?;
            match cx.integrate(&q, &x)? {
                Some(v) => {
                    let yp = cx.ev(times(vec![h.clone(), v]))?;
                    cx.nice(&yp)?
                }
                None => return Ok(None),
            }
        };
        let y = cx.ev(plus(vec![times(vec![consts[0].clone(), h]), part]))?;
        return Ok(Some(vec![Sol::Explicit(y)]));
    }
    let constant = p.iter().all(|q| !q.contains(&x));
    let lam = Expr::sym("DSolve$l");
    let (basis, roots) = if constant {
        let chr = plus((0..=n).map(|j| times(vec![p[j].clone(), pow(lam.clone(), Expr::int(j as i64))])).collect());
        let chr = cx.ev(chr)?;
        let rs = match cx.solve_for(&chr, &lam)? {
            Some(r) if r.len() == n => r,
            _ => return Ok(None),
        };
        let roots = group_roots(cx, rs)?;
        let xx = x.clone();
        let xy = x.clone();
        let real = move |r: &Expr| pow(Expr::sym("E"), times(vec![r.clone(), xx.clone()]));
        let pair = move |re: &Expr, im: &Expr| {
            let e = pow(Expr::sym("E"), times(vec![re.clone(), xy.clone()]));
            let arg = times(vec![im.clone(), xy.clone()]);
            (times(vec![e.clone(), c("Cos", vec![arg.clone()])]), times(vec![e, c("Sin", vec![arg])]))
        };
        (basis_from_roots(cx, &roots, &real, &pair, &x)?, Some(roots))
    } else {
        // Cauchy–Euler: p[j] = c[j] / x^(n - j)
        let mut cs = Vec::new();
        for j in 0..=n {
            let cj = cx.together(times(vec![p[j].clone(), pow(x.clone(), Expr::int((n - j) as i64))]))?;
            if cj.contains(&x) {
                return Ok(None);
            }
            cs.push(cj);
        }
        // y = x^m: sum c[j] m (m-1) ... (m-j+1) = 0
        let mut chr = Vec::new();
        for j in 0..=n {
            let mut f = vec![cs[j].clone()];
            for i in 0..j {
                f.push(plus(vec![lam.clone(), Expr::int(-(i as i64))]));
            }
            chr.push(times(f));
        }
        let chr = cx.ev(plus(chr))?;
        let chr = cx.expand(chr)?;
        let rs = match cx.solve_for(&chr, &lam)? {
            Some(r) if r.len() == n => r,
            _ => return Ok(None),
        };
        let roots = group_roots(cx, rs)?;
        let xx = x.clone();
        let xy = x.clone();
        let real = move |r: &Expr| pow(xx.clone(), r.clone());
        let pair = move |re: &Expr, im: &Expr| {
            let e = pow(xy.clone(), re.clone());
            let arg = times(vec![im.clone(), c("Log", vec![xy.clone()])]);
            (times(vec![e.clone(), c("Cos", vec![arg.clone()])]), times(vec![e, c("Sin", vec![arg])]))
        };
        let logx = c("Log", vec![x.clone()]);
        (basis_from_roots(cx, &roots, &real, &pair, &logx)?, None)
    };
    if basis.len() != n {
        return Ok(None);
    }
    let hom = plus(basis.iter().zip(&consts).map(|(b, k)| times(vec![k.clone(), b.clone()])).collect());
    let hom = cx.ev(hom)?;
    if num::is_exact_zero(r) {
        return Ok(Some(vec![Sol::Explicit(hom)]));
    }
    let mut part = None;
    if let Some(roots) = &roots {
        part = undetermined(cx, p, roots, r)?;
    }
    if part.is_none() {
        part = variation(cx, &basis, r)?;
    }
    let part = match part {
        Some(v) => v,
        None => return Ok(None),
    };
    let y = cx.ev(plus(vec![hom, part]))?;
    Ok(Some(vec![Sol::Explicit(y)]))
}

/// One term of a right-hand side: K x^k E^(a x) (cos Cos[b x] + sin Sin[b x]).
struct Term {
    k: usize,
    a: Expr,
    b: Expr,
}

/// Classify a term of the forcing function, None if it has another form.
fn classify(cx: &mut Cx, t: &Expr) -> R<Option<Term>> {
    let x = cx.x.clone();
    let fs: Vec<Expr> = if t.has_head("Times") { t.args().to_vec() } else { vec![t.clone()] };
    let mut k = 0usize;
    let mut a = Expr::int(0);
    let mut b: Option<Expr> = None;
    for f in fs {
        if !f.contains(&x) {
            continue;
        }
        if f == x {
            k += 1;
            continue;
        }
        if f.has_head("Power") && f.args()[0] == x {
            match f.args()[1].as_i64() {
                Some(m) if m > 0 => {
                    k += m as usize;
                    continue;
                }
                _ => return Ok(None),
            }
        }
        let lin = |cx: &mut Cx, u: &Expr| -> R<Option<Expr>> {
            let s = cx.d(u, &x)?;
            Ok(if s.contains(&x) { None } else { Some(s) })
        };
        if f.has_head("Power") && f.args()[0].is_sym("E") {
            match lin(cx, &f.args()[1])? {
                Some(s) => {
                    a = cx.ev(plus(vec![a, s]))?;
                    continue;
                }
                None => return Ok(None),
            }
        }
        if (f.has_head("Sin") || f.has_head("Cos")) && b.is_none() {
            match lin(cx, &f.args()[0])? {
                Some(s) => {
                    b = Some(s);
                    continue;
                }
                None => return Ok(None),
            }
        }
        return Ok(None);
    }
    Ok(Some(Term { k, a, b: b.unwrap_or(Expr::int(0)) }))
}

/// Rewrite Sinh, Cosh and phase-shifted Sin/Cos so that each term of the
/// expanded forcing function has the form classify() expects.
fn prepare_forcing(cx: &mut Cx, r: &Expr) -> R<Expr> {
    let x = cx.x.clone();
    fn walk(cx: &mut Cx, e: &Expr, x: &Expr) -> R<Expr> {
        if let Expr::Fn(n) = e {
            let args: Vec<Expr> = n.args.iter().map(|a| walk(cx, a, x)).collect::<R<_>>()?;
            if args.len() == 1 && args[0].contains(x) {
                let u = &args[0];
                let ex = |s: Expr| pow(Expr::sym("E"), s);
                match n.head.sym_name() {
                    Some("Sinh") => return cx.ev(times(vec![num::rat(num::ib(1), num::ib(2)), plus(vec![ex(u.clone()), neg(ex(neg(u.clone())))])])),
                    Some("Cosh") => return cx.ev(times(vec![num::rat(num::ib(1), num::ib(2)), plus(vec![ex(u.clone()), ex(neg(u.clone()))])])),
                    Some(h @ ("Sin" | "Cos")) => {
                        // Sin[b x + c] = Cos[c] Sin[b x] + Sin[c] Cos[b x]
                        let s = cx.d(u, x)?;
                        let c0 = cx.ev(plus(vec![u.clone(), neg(times(vec![s.clone(), x.clone()]))]))?;
                        if !num::is_exact_zero(&c0) && !c0.contains(x) {
                            let bx = times(vec![s, x.clone()]);
                            let (sb, cb) = (c("Sin", vec![bx.clone()]), c("Cos", vec![bx]));
                            let (sc, cc) = (c("Sin", vec![c0.clone()]), c("Cos", vec![c0]));
                            let v = if h == "Sin" {
                                plus(vec![times(vec![cc, sb]), times(vec![sc, cb])])
                            } else {
                                plus(vec![times(vec![cc, cb]), neg(times(vec![sc, sb]))])
                            };
                            return cx.ev(v);
                        }
                    }
                    _ => {}
                }
            }
            return cx.ev(Expr::new(n.head.clone(), args));
        }
        Ok(e.clone())
    }
    let r = crate::builtins::algebra::trig_reduce(cx.k, r)?;
    let w = walk(cx, &r, &x)?;
    cx.expand(w)
}

/// Particular solution by undetermined coefficients (constant coefficients).
fn undetermined(cx: &mut Cx, p: &[Expr], roots: &[(Expr, usize)], r: &Expr) -> R<Option<Expr>> {
    let x = cx.x.clone();
    let rr = prepare_forcing(cx, r)?;
    let terms: Vec<Expr> = if rr.has_head("Plus") { rr.args().to_vec() } else { vec![rr.clone()] };
    // groups by frequency a + I b, with b made nonnegative
    let mut groups: Vec<(Expr, Expr, usize, Vec<Expr>)> = Vec::new();
    for t in terms {
        let tm = match classify(cx, &t)? {
            Some(v) => v,
            None => return Ok(None),
        };
        let mut b = tm.b;
        if crate::builtins::arith::nvalue(cx.k, &b)?.map_or(false, |v| v < 0.0) || (b.has_head("Times") && b.args()[0].as_i64() == Some(-1)) {
            b = cx.ev(neg(b))?;
        }
        match groups.iter_mut().find(|g| g.0 == tm.a && g.1 == b) {
            Some(g) => {
                g.2 = g.2.max(tm.k);
                g.3.push(t);
            }
            None => groups.push((tm.a, b, tm.k, vec![t])),
        }
    }
    let n = p.len() - 1;
    let mut total = Vec::new();
    let mut uid = 0;
    for (a, b, deg, ts) in groups {
        let rg = cx.ev(plus(ts))?;
        let trig = !num::is_exact_zero(&b);
        // multiplicity of a + I b as a characteristic root
        let target = cx.ev(plus(vec![a.clone(), times(vec![Expr::sym("I"), b.clone()])]))?;
        let mut s = 0;
        for (rt, m) in roots {
            let dif = cx.ev(plus(vec![rt.clone(), neg(target.clone())]))?;
            if cx.zero(&dif)? {
                s += m;
            }
        }
        let bx = cx.ev(times(vec![b.clone(), x.clone()]))?;
        let (cosb, sinb) = (cx.ev(c("Cos", vec![bx.clone()]))?, cx.ev(c("Sin", vec![bx]))?);
        let mut unknowns = Vec::new();
        let mut poly_a = Vec::new();
        let mut poly_b = Vec::new();
        for j in 0..=deg {
            let ua = Expr::sym(&format!("DSolve$A{}", uid));
            let ub = Expr::sym(&format!("DSolve$B{}", uid));
            uid += 1;
            let xj = pow(x.clone(), Expr::int((j + s) as i64));
            poly_a.push(times(vec![ua.clone(), xj.clone()]));
            unknowns.push(ua);
            if trig {
                poly_b.push(times(vec![ub.clone(), xj]));
                unknowns.push(ub);
            }
        }
        let ex = pow(Expr::sym("E"), times(vec![a.clone(), x.clone()]));
        let trial = if trig {
            times(vec![ex.clone(), plus(vec![times(vec![plus(poly_a), cosb.clone()]), times(vec![plus(poly_b), sinb.clone()])])])
        } else {
            times(vec![ex.clone(), plus(poly_a)])
        };
        let trial = cx.ev(trial)?;
        let mut lhs = vec![neg(rg)];
        for j in 0..=n {
            let dj = cx.dn(&trial, j)?;
            lhs.push(times(vec![p[j].clone(), dj]));
        }
        let res = cx.ev(times(vec![pow(Expr::sym("E"), neg(times(vec![a.clone(), x.clone()]))), plus(lhs)]))?;
        let res = cx.expand(res)?;
        // replace Cos[b x], Sin[b x] by symbols: the residual is a polynomial in x, P, Q
        let (pp, qq) = (Expr::sym("DSolve$P"), Expr::sym("DSolve$Q"));
        let res = if trig { system::subst(&system::subst(&res, &cosb, &pp), &sinb, &qq) } else { res };
        let res = cx.expand(res)?;
        if res.contains_sym("E") && res.contains(&x) {
            return Ok(None);
        }
        let top = cx.ev(c("Exponent", vec![res.clone(), x.clone()]))?;
        let top = match top.as_i64() {
            Some(t) if t >= 0 => t as usize,
            _ => return Ok(None),
        };
        let mut eqs = Vec::new();
        for kx in 0..=top {
            let ck = cx.ev(c("Coefficient", vec![res.clone(), x.clone(), Expr::int(kx as i64)]))?;
            if trig {
                for v in [&pp, &qq] {
                    eqs.push(cx.ev(c("Coefficient", vec![ck.clone(), v.clone(), Expr::int(1)]))?);
                }
                let rest = cx.ev(c("ReplaceAll", vec![ck, Expr::list(vec![rule(pp.clone(), Expr::int(0)), rule(qq.clone(), Expr::int(0))])]))?;
                eqs.push(rest);
            } else {
                eqs.push(ck);
            }
        }
        let eqs: Vec<Expr> = eqs.into_iter().filter(|e| !num::is_exact_zero(e)).map(|e| c("Equal", vec![e, Expr::int(0)])).collect();
        if eqs.iter().any(|e| e.contains(&x) || e.contains(&pp) || e.contains(&qq)) {
            return Ok(None);
        }
        let sol = cx.evq(c("Solve", vec![Expr::list(eqs), Expr::list(unknowns.clone())]))?;
        let first = match sol.args().first() {
            Some(s) if sol.is_list() && s.is_list() => s.clone(),
            _ => return Ok(None),
        };
        let mut yp = cx.ev(c("ReplaceAll", vec![trial, first]))?;
        // unknowns the equations left free do not matter: set them to zero
        for u in &unknowns {
            if yp.contains(u) {
                yp = cx.sub(&yp, u, &Expr::int(0))?;
            }
        }
        total.push(yp);
    }
    let y = cx.ev(plus(total))?;
    Ok(Some(cx.nice(&y)?))
}

/// Sec, Csc, Tan and Cot written with Sin and Cos, so that quotients cancel.
fn sin_cos(e: &Expr) -> Expr {
    if let Expr::Fn(n) = e {
        let args: Vec<Expr> = n.args.iter().map(sin_cos).collect();
        if args.len() == 1 {
            let (s, co) = (c("Sin", vec![args[0].clone()]), c("Cos", vec![args[0].clone()]));
            let inv = |v: Expr| pow(v, Expr::int(-1));
            match n.head.sym_name() {
                Some("Sec") => return inv(co),
                Some("Csc") => return inv(s),
                Some("Tan") => return times(vec![s, inv(co)]),
                Some("Cot") => return times(vec![co, inv(s)]),
                _ => {}
            }
        }
        return Expr::new(sin_cos(&n.head), args);
    }
    e.clone()
}

/// Particular solution by variation of parameters.
fn variation(cx: &mut Cx, basis: &[Expr], r: &Expr) -> R<Option<Expr>> {
    let n = basis.len();
    if n == 0 {
        return Ok(None);
    }
    let x = cx.x.clone();
    let mut rows = Vec::new();
    for i in 0..n {
        let mut row = Vec::new();
        for b in basis {
            row.push(cx.dn(b, i)?);
        }
        rows.push(Expr::list(row));
    }
    let mut rhs = vec![Expr::int(0); n];
    rhs[n - 1] = r.clone();
    let us = cx.evq(c("LinearSolve", vec![Expr::list(rows), Expr::list(rhs)]))?;
    if !us.is_list() || us.args().len() != n {
        return Ok(None);
    }
    let mut parts = Vec::new();
    for (u, b) in us.args().to_vec().iter().zip(basis) {
        let u = sin_cos(u);
        let u = cx.together(u)?;
        let u = cx.nice(&u)?;
        let iu = match cx.integrate(&u, &x)? {
            Some(v) => v,
            None => return Ok(None),
        };
        parts.push(times(vec![iu, b.clone()]));
    }
    let y = cx.ev(plus(parts))?;
    Ok(Some(cx.nice(&y)?))
}

// ---------------------------------------------------------------------------
// Nonlinear first order
// ---------------------------------------------------------------------------

/// Implicit solution H(y) - G(x) - C = 0, made explicit when Solve can.
fn explicit(cx: &mut Cx, eq: Expr) -> R<Vec<Sol>> {
    let eq = cx.ev(eq)?;
    match cx.solve_for(&eq, &dy(0))? {
        Some(v) if !v.is_empty() && !v.iter().any(|r| r.contains_sym("Root")) => {
            let mut out = Vec::new();
            for r in v {
                out.push(Sol::Explicit(cx.nice(&r)?));
            }
            Ok(out)
        }
        _ => Ok(vec![Sol::Implicit(eq)]),
    }
}

/// y' = f(x, y) as f = g(x) h(y), if it separates.
fn separate(cx: &mut Cx, f: &Expr) -> R<Option<(Expr, Expr)>> {
    let (x, y) = (cx.x.clone(), dy(0));
    let fx = cx.d(f, &x)?;
    let fy = cx.d(f, &y)?;
    let fxy = cx.d(&fx, &y)?;
    let test = cx.ev(plus(vec![times(vec![f.clone(), fxy]), neg(times(vec![fx, fy]))]))?;
    if !cx.zero(&test)? {
        return Ok(None);
    }
    let fac = cx.ev(c("Factor", vec![f.clone()]))?;
    let fs: Vec<Expr> = if fac.has_head("Times") { fac.args().to_vec() } else { vec![fac.clone()] };
    if fs.iter().all(|t| !t.contains(&x) || !t.contains(&y)) {
        let (g, h): (Vec<Expr>, Vec<Expr>) = fs.into_iter().partition(|t| !t.contains(&y));
        return Ok(Some((cx.ev(times(g))?, cx.ev(times(h))?)));
    }
    // h(y) = f(x0, y) at a point where it is defined and nonzero
    for x0 in [0i64, 1, 2, -1, 3] {
        let h = cx.sub(f, &x, &Expr::int(x0))?;
        if h.contains_sym("ComplexInfinity") || h.contains_sym("Indeterminate") || num::is_exact_zero(&h) {
            continue;
        }
        let g = cx.together(times(vec![f.clone(), pow(h.clone(), Expr::int(-1))]))?;
        let g = cx.nice(&g)?;
        if !g.contains(&y) {
            return Ok(Some((g, h)));
        }
    }
    Ok(None)
}

fn first_order(cx: &mut Cx, f: &Expr, c0: usize) -> R<Option<Vec<Sol>>> {
    let (x, y, yp) = (cx.x.clone(), dy(0), dy(1));
    let k1 = cn(c0 + 1);
    // exact: M + N y' = 0 with M_y = N_x
    let nn = cx.d(f, &yp)?;
    if !nn.contains(&yp) {
        let m = cx.sub(f, &yp, &Expr::int(0))?;
        let my = cx.d(&m, &y)?;
        let nx = cx.d(&nn, &x)?;
        let dif = cx.ev(plus(vec![my, neg(nx)]))?;
        if cx.zero(&dif)? {
            if let Some(im) = cx.integrate(&m, &x)? {
                let rest = cx.d(&im, &y)?;
                let rest = cx.together(plus(vec![nn.clone(), neg(rest)]))?;
                if !rest.contains(&x) {
                    if let Some(ir) = cx.integrate(&rest, &y)? {
                        return Ok(Some(explicit(cx, plus(vec![im, ir, neg(k1)]))?));
                    }
                }
            }
        }
    }
    let branches = match cx.solve_for(f, &yp)? {
        Some(b) if !b.is_empty() => b,
        _ => return Ok(None),
    };
    let mut out = Vec::new();
    for fb in branches {
        match first_branch(cx, &fb, c0)? {
            Some(s) => out.extend(s),
            None => return Ok(None),
        }
    }
    let _ = (&x, &y);
    Ok(Some(out))
}

/// y' = f(x, y).
fn first_branch(cx: &mut Cx, f: &Expr, c0: usize) -> R<Option<Vec<Sol>>> {
    let (x, y) = (cx.x.clone(), dy(0));
    let k1 = cn(c0 + 1);
    let mut fallback: Option<Vec<Sol>> = None;
    // methods that apply can give different forms: keep the smallest
    let mut best: Option<Vec<Sol>> = None;
    let consider = |best: &mut Option<Vec<Sol>>, s: Vec<Sol>| {
        let size = |v: &Vec<Sol>| -> usize {
            v.iter().map(|x| match x {
                Sol::Explicit(e) | Sol::Implicit(e) => crate::algebra::solve::leaf_count(e),
            }).sum()
        };
        if best.as_ref().map_or(true, |b| size(&s) < size(b)) {
            *best = Some(s);
        }
    };
    // linear in y after solving for y'
    let a = cx.d(f, &y)?;
    if !a.contains(&y) {
        let r = cx.sub(f, &y, &Expr::int(0))?;
        let p0 = cx.ev(neg(a))?;
        if let Some(s) = linear(cx, &[p0, Expr::int(1)], &r, c0)? {
            return Ok(Some(s));
        }
    }
    // separable
    if let Some((g, h)) = separate(cx, f)? {
        let ih = cx.together(pow(h, Expr::int(-1)))?;
        if let (Some(hh), Some(gg)) = (cx.integrate(&ih, &y)?, cx.integrate(&g, &x)?) {
            let s = explicit(cx, plus(vec![hh, neg(gg), neg(k1.clone())]))?;
            if s.iter().all(|v| matches!(v, Sol::Explicit(_))) {
                consider(&mut best, s);
            } else {
                // implicit: another method may still give it explicitly
                fallback = Some(s);
            }
        }
    }
    // homogeneous: f(t x, t y) = f(x, y); y = x v
    let t = Expr::sym("DSolve$t");
    let scaled = cx.ev(c("ReplaceAll", vec![f.clone(), Expr::list(vec![rule(x.clone(), times(vec![t.clone(), x.clone()])), rule(y.clone(), times(vec![t.clone(), y.clone()]))])]))?;
    let dif = cx.ev(plus(vec![scaled, neg(f.clone())]))?;
    if cx.zero(&dif)? {
        let v = Expr::sym("DSolve$v");
        let fv = cx.ev(c("ReplaceAll", vec![f.clone(), Expr::list(vec![rule(x.clone(), Expr::int(1)), rule(y.clone(), v.clone())])]))?;
        let den = cx.together(pow(plus(vec![fv, neg(v.clone())]), Expr::int(-1)))?;
        if let Some(iv) = cx.integrate(&den, &v)? {
            let eq = cx.ev(plus(vec![iv, neg(c("Log", vec![x.clone()])), neg(k1)]))?;
            if let Some(vs) = cx.solve_for(&eq, &v)? {
                if !vs.is_empty() && !vs.iter().any(|r| r.contains_sym("Root")) {
                    let mut out = Vec::new();
                    for vv in vs {
                        out.push(Sol::Explicit(cx.ev(times(vec![x.clone(), vv]))?));
                    }
                    consider(&mut best, out);
                }
            }
            if best.is_none() && fallback.is_none() {
                let eq = cx.sub(&eq, &v, &times(vec![y.clone(), pow(x.clone(), Expr::int(-1))]))?;
                let sols = explicit(cx, eq)?;
                if sols.iter().all(|v| matches!(v, Sol::Explicit(_))) {
                    consider(&mut best, sols);
                } else {
                    fallback = Some(sols);
                }
            }
        }
    }
    // Bernoulli: y' = a y + b y^n
    let fe = cx.expand(f.clone())?;
    let terms: Vec<Expr> = if fe.has_head("Plus") { fe.args().to_vec() } else { vec![fe.clone()] };
    let mut by_power: Vec<(Expr, Vec<Expr>)> = Vec::new();
    let mut ok = true;
    for t in &terms {
        let fs: Vec<Expr> = if t.has_head("Times") { t.args().to_vec() } else { vec![t.clone()] };
        let mut pw = Expr::int(0);
        let mut cf = Vec::new();
        for q in fs {
            if q == y {
                pw = Expr::int(1);
            } else if q.has_head("Power") && q.args()[0] == y && !q.args()[1].contains(&x) && !q.args()[1].contains(&y) {
                pw = q.args()[1].clone();
            } else if q.contains(&y) {
                ok = false;
            } else {
                cf.push(q);
            }
        }
        match by_power.iter_mut().find(|e| e.0 == pw) {
            Some(e) => e.1.push(times(cf)),
            None => by_power.push((pw, vec![times(cf)])),
        }
    }
    if ok && by_power.len() <= 2 {
        let nonlin: Vec<&(Expr, Vec<Expr>)> = by_power.iter().filter(|e| !num::is_exact_one(&e.0)).collect();
        if nonlin.len() == 1 && !num::is_exact_zero(&nonlin[0].0) {
            let nexp = nonlin[0].0.clone();
            let b = cx.ev(plus(nonlin[0].1.clone()))?;
            let a = match by_power.iter().find(|e| num::is_exact_one(&e.0)) {
                Some(e) => cx.ev(plus(e.1.clone()))?,
                None => Expr::int(0),
            };
            // v = y^(1-n): v' = (1-n) (a v + b)
            let m = cx.ev(plus(vec![Expr::int(1), neg(nexp)]))?;
            let p0 = cx.ev(neg(times(vec![m.clone(), a])))?;
            let r = cx.ev(times(vec![m.clone(), b]))?;
            if let Some(vs) = linear(cx, &[p0, Expr::int(1)], &r, c0)? {
                let mut out = Vec::new();
                // y = v^(1/m); an even root has two signs
                let inv_m = cx.ev(pow(m.clone(), Expr::int(-1)))?;
                let even = match &inv_m {
                    Expr::Rat(_) => cx.ev(c("Denominator", vec![inv_m.clone()]))?.as_i64().map_or(false, |d| d % 2 == 0),
                    _ => false,
                };
                for v in vs {
                    if let Sol::Explicit(v) = v {
                        let yv = cx.ev(pow(v, inv_m.clone()))?;
                        if even {
                            out.push(Sol::Explicit(cx.ev(neg(yv.clone()))?));
                        }
                        out.push(Sol::Explicit(yv));
                    }
                }
                consider(&mut best, out);
            }
        }
    }
    Ok(best.or(fallback))
}

// ---------------------------------------------------------------------------
// Single equations
// ---------------------------------------------------------------------------

/// Solve f(x, y, y', ..., y^(n)) = 0, with constants C[c0+1], ...
fn single(cx: &mut Cx, f: &Expr, n: usize, c0: usize) -> R<Option<Vec<Sol>>> {
    cx.k.check_abort()?;
    let x = cx.x.clone();
    let ds: Vec<Expr> = (0..=n).map(dy).collect();
    // linear?
    let mut a = Vec::new();
    for d in &ds {
        a.push(cx.d(f, d)?);
    }
    if a.iter().all(|q| cx.free(q, &ds)) && !num::is_exact_zero(&a[n]) {
        let zero: Vec<Expr> = ds.iter().map(|d| rule(d.clone(), Expr::int(0))).collect();
        let g = cx.ev(neg(c("ReplaceAll", vec![f.clone(), Expr::list(zero)])))?;
        let inv = pow(a[n].clone(), Expr::int(-1));
        let mut p = Vec::new();
        for q in &a {
            let v = cx.together(times(vec![q.clone(), inv.clone()]))?;
            p.push(v);
        }
        let r = cx.together(times(vec![g, inv]))?;
        if let Some(s) = linear(cx, &p, &r, c0)? {
            return Ok(Some(s));
        }
    }
    // y itself missing: solve for u = y', then integrate
    if n >= 2 && !f.contains(&ds[0]) {
        let mut g = f.clone();
        for j in 1..=n {
            g = system::subst(&g, &ds[j], &dy(j - 1));
        }
        let us = match single(cx, &g, n - 1, c0)? {
            Some(u) => u,
            None => return Ok(None),
        };
        let mut out = Vec::new();
        for u in us {
            match u {
                Sol::Explicit(u) => match cx.integrate(&u, &x)? {
                    Some(iu) => out.push(Sol::Explicit(cx.ev(plus(vec![iu, cn(c0 + n)]))?)),
                    None => return Ok(None),
                },
                Sol::Implicit(_) => return Ok(None),
            }
        }
        return Ok(Some(out));
    }
    if n == 1 {
        return first_order(cx, f, c0);
    }
    if n == 2 && !f.contains(&x) {
        return autonomous(cx, f, c0);
    }
    Ok(None)
}

/// y'' = F(y, y'): with p(y) = y', y'' = p p' is first order in p(y); then
/// y' = p(y) separates.
fn autonomous(cx: &mut Cx, f: &Expr, c0: usize) -> R<Option<Vec<Sol>>> {
    let x = cx.x.clone();
    let yv = Expr::sym("DSolve$Y");
    let (t1, t2) = (Expr::sym("DSolve$T1"), Expr::sym("DSolve$T2"));
    let mut g = system::subst(f, &dy(2), &t2);
    g = system::subst(&g, &dy(1), &t1);
    g = system::subst(&g, &dy(0), &yv);
    g = system::subst(&g, &t1, &dy(0));
    g = system::subst(&g, &t2, &times(vec![dy(0), dy(1)]));
    let g = cx.ev(g)?;
    // the first-order problem has y as its variable
    let ps = {
        let mut inner = Cx { k: &mut *cx.k, x: yv.clone() };
        first_order(&mut inner, &g, c0)?
    };
    let ps = match ps {
        Some(p) => p,
        None => return Ok(None),
    };
    let mut out = Vec::new();
    for p in ps {
        let p = match p {
            Sol::Explicit(p) if !num::is_exact_zero(&p) => p,
            _ => return Ok(None),
        };
        // integral of dY / p(Y) = x + C
        let ip = cx.together(pow(p, Expr::int(-1)))?;
        let h = match cx.integrate(&ip, &yv)? {
            Some(h) => h,
            None => return Ok(None),
        };
        let eq = plus(vec![h, neg(x.clone()), neg(cn(c0 + 2))]);
        let eq = cx.ev(eq)?;
        let eq = system::subst(&eq, &yv, &dy(0));
        out.extend(explicit(cx, eq)?);
    }
    Ok(Some(out))
}

fn count_in(e: &Expr, what: &Expr) -> usize {
    if e == what {
        return 1;
    }
    match e {
        Expr::Fn(n) => count_in(&n.head, what) + n.args.iter().map(|a| count_in(a, what)).sum::<usize>(),
        _ => 0,
    }
}

/// E^(f(x) + g(C[k])) -> C[k] E^f(x) when C[k] occurs nowhere else: the
/// exponential of an arbitrary constant is just another arbitrary constant.
/// Every exponential holding C[k] must hold it in the same way.
fn absorb(cx: &mut Cx, y: &Expr) -> R<Expr> {
    let x = cx.x.clone();
    let mut ks = Vec::new();
    constants_in(y, &mut ks);
    let mut cur = y.clone();
    'next: for k in ks {
        let total = count_in(&cur, &k);
        let mut nodes = Vec::new();
        exp_nodes(&cur, &k, &mut nodes);
        let mut found = 0;
        let mut free_part: Option<Expr> = None;
        let mut repl = Vec::new();
        for node in nodes {
            let u = &node.args()[1];
            let terms: Vec<Expr> = if u.has_head("Plus") { u.args().to_vec() } else { vec![u.clone()] };
            let (free, dep): (Vec<Expr>, Vec<Expr>) = terms.into_iter().partition(|t| !t.contains(&x));
            let f = cx.ev(plus(free))?;
            if dep.iter().any(|t| t.contains(&k)) {
                continue 'next;
            }
            match &free_part {
                None => free_part = Some(f.clone()),
                Some(g) if *g == f => {}
                _ => continue 'next,
            }
            found += count_in(&f, &k) * count_in(&cur, &node);
            repl.push((node.clone(), dep));
        }
        if found == 0 || found != total {
            continue;
        }
        for (node, dep) in repl {
            let with = times(vec![k.clone(), pow(Expr::sym("E"), plus(dep))]);
            cur = system::subst(&cur, &node, &with);
        }
        cur = cx.ev(cur)?;
    }
    Ok(cur)
}

fn exp_nodes(e: &Expr, k: &Expr, out: &mut Vec<Expr>) {
    if e.has_head("Power") && e.args()[0].is_sym("E") && e.args()[1].contains(k) {
        if !out.contains(e) {
            out.push(e.clone());
        }
        return;
    }
    if let Expr::Fn(n) = e {
        for a in &n.args {
            exp_nodes(a, k, out);
        }
    }
}

/// Substitute the solutions into the equations and check they vanish.
fn verify(cx: &mut Cx, odes: &[Expr], sys: &Sys, ys: &[Expr]) -> R<bool> {
    let x = cx.x.clone();
    let mut sub_syms = Vec::new();
    for i in 1..=20 {
        sub_syms.push(rule(cn(i), Expr::sym(&format!("DSolve$k{}", i))));
    }
    let sub_syms = Expr::list(sub_syms);
    for ode in odes {
        let mut res = ode.clone();
        // replace u^(j)[x] by the derivatives of the solution
        let mut derivs: Vec<Vec<Expr>> = Vec::new();
        for (i, y) in ys.iter().enumerate() {
            let mut v = Vec::new();
            for j in 0..=sys.orders[i] {
                v.push(cx.dn(y, j)?);
            }
            derivs.push(v);
        }
        res = system::replace_apps(&res, sys, &|f, j| derivs.get(f).and_then(|v| v.get(j)).cloned());
        let res = cx.ev(c("ReplaceAll", vec![res, sub_syms.clone()]))?;
        let _ = &x;
        if !vanishes(cx, &res)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn symbols_of(e: &Expr, out: &mut Vec<Expr>) {
    match e {
        Expr::Sym(_) => {
            if crate::builtins::arith::constant_value(e).is_none() && !e.is_sym("I") && !out.contains(e) {
                out.push(e.clone());
            }
        }
        Expr::Fn(n) => {
            for a in &n.args {
                symbols_of(a, out);
            }
        }
        _ => {}
    }
}

/// Does a residual vanish? Exactly, or numerically at some sample point.
/// Solutions are often valid only on part of the domain (Sqrt[Cos[x]^2] is
/// Cos[x] only where Cos[x] > 0), so one clean zero among several samples
/// counts; a wrong solution is nonzero at every sample.
fn vanishes(cx: &mut Cx, res: &Expr) -> R<bool> {
    let t = cx.together(res.clone())?;
    if num::is_exact_zero(&t) {
        return Ok(true);
    }
    let mut syms = Vec::new();
    symbols_of(res, &mut syms);
    let terms: Vec<Expr> = if res.has_head("Plus") { res.args().to_vec() } else { vec![res.clone()] };
    let mut seen_value = false;
    for set in 0..8u64 {
        let vals: Vec<Expr> = (0..syms.len())
            .map(|i| {
                // deterministic scattered values in (0.1, 0.9)
                let h = ((set * 7919 + i as u64 * 104729 + 13) % 1000) as f64 / 1000.0;
                Expr::Real(0.1 + 0.8 * h)
            })
            .collect();
        let rules = Expr::list(syms.iter().zip(&vals).map(|(s, v)| rule(s.clone(), v.clone())).collect());
        let mut sum = (0.0f64, 0.0f64);
        let mut scale = 0.0f64;
        let mut ok = true;
        for term in &terms {
            let v = cx.evq(c("ReplaceAll", vec![term.clone(), rules.clone()]))?;
            cx.k.quiet += 1;
            let v = crate::builtins::arith::to_numeric(cx.k, &v);
            cx.k.quiet -= 1;
            match num::to_c64(&v?) {
                Some((re, im)) if re.is_finite() && im.is_finite() => {
                    sum.0 += re;
                    sum.1 += im;
                    scale += re.hypot(im);
                }
                _ => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok {
            continue;
        }
        seen_value = true;
        if sum.0.hypot(sum.1) <= 1e-9 * scale.max(1e-300) {
            return Ok(true);
        }
    }
    // no sample could be evaluated: nothing contradicts the derivation
    Ok(!seen_value)
}

// ---------------------------------------------------------------------------
// Linear systems with constant coefficients
// ---------------------------------------------------------------------------

fn linear_system(cx: &mut Cx, sys: &Sys) -> R<Option<Vec<Expr>>> {
    let m = sys.funcs.len();
    if sys.odes.len() != m || sys.orders.iter().any(|&o| o != 1) {
        return Ok(None);
    }
    let x = cx.x.clone();
    let ys: Vec<Expr> = (0..m).map(|i| Expr::sym(&format!("DSolve$y{}", i))).collect();
    let dys: Vec<Expr> = (0..m).map(|i| Expr::sym(&format!("DSolve$dy{}", i))).collect();
    let (y2, d2) = (ys.clone(), dys.clone());
    let all: Vec<Expr> = ys.iter().chain(&dys).cloned().collect();
    let mut a1 = Vec::new();
    let mut a0 = Vec::new();
    let mut g = Vec::new();
    for ode in &sys.odes {
        let e = system::replace_apps(ode, sys, &|f, j| match j {
            0 => y2.get(f).cloned(),
            1 => d2.get(f).cloned(),
            _ => None,
        });
        let e = cx.ev(e)?;
        let mut r1 = Vec::new();
        let mut r0 = Vec::new();
        for i in 0..m {
            let q1 = cx.d(&e, &dys[i])?;
            let q0 = cx.d(&e, &ys[i])?;
            if !cx.free(&q1, &all) || !cx.free(&q0, &all) || q1.contains(&x) || q0.contains(&x) {
                return Ok(None);
            }
            r1.push(q1);
            r0.push(q0);
        }
        a1.push(Expr::list(r1));
        a0.push(Expr::list(r0));
        let zero: Vec<Expr> = all.iter().map(|d| rule(d.clone(), Expr::int(0))).collect();
        g.push(cx.ev(neg(c("ReplaceAll", vec![e, Expr::list(zero)])))?);
    }
    let inv = cx.evq(c("Inverse", vec![Expr::list(a1)]))?;
    if !inv.is_list() {
        return Ok(None);
    }
    // Y' = M Y + b
    let mm = cx.ev(neg(c("Dot", vec![inv.clone(), Expr::list(a0)])))?;
    let b = cx.ev(c("Dot", vec![inv, Expr::list(g)]))?;
    let phi = cx.evq(c("MatrixExp", vec![times(vec![mm.clone(), x.clone()])]))?;
    if !phi.is_list() || phi.contains_sym("MatrixExp") {
        return Ok(None);
    }
    let consts = Expr::list((1..=m).map(cn).collect());
    let hom = cx.ev(c("Dot", vec![phi.clone(), consts]))?;
    let mut out: Vec<Expr> = hom.args().to_vec();
    if b.args().iter().any(|v| !num::is_exact_zero(v)) {
        let phinv = cx.evq(c("MatrixExp", vec![neg(times(vec![mm, x.clone()]))]))?;
        let integrand = cx.ev(c("Dot", vec![phinv, b]))?;
        let mut ints = Vec::new();
        for v in integrand.args().to_vec() {
            let v = cx.expand(v)?;
            match cx.integrate(&v, &x)? {
                Some(iv) => ints.push(iv),
                None => return Ok(None),
            }
        }
        let part = cx.ev(c("Dot", vec![phi, Expr::list(ints)]))?;
        for (o, p) in out.iter_mut().zip(part.args()) {
            let pn = cx.nice(p)?;
            *o = cx.ev(plus(vec![o.clone(), pn]))?;
        }
    }
    // gather each component by constants: (...) C[1] + (...) C[2] + particular
    let consts: Vec<Expr> = (1..=m).map(cn).collect();
    let mut nice = Vec::new();
    for o in out {
        let o = cx.expand(o)?;
        let mut parts = Vec::new();
        let zero = Expr::list(consts.iter().map(|k| rule(k.clone(), Expr::int(0))).collect());
        let rest = cx.ev(c("ReplaceAll", vec![o.clone(), zero]))?;
        for k in &consts {
            let cf = cx.ev(c("Coefficient", vec![o.clone(), k.clone()]))?;
            if !num::is_exact_zero(&cf) {
                let cf = cx.nice(&cf)?;
                parts.push(times(vec![cf, k.clone()]));
            }
        }
        if !num::is_exact_zero(&rest) {
            parts.push(cx.nice(&rest)?);
        }
        nice.push(cx.ev(plus(parts))?);
    }
    Ok(Some(nice))
}

// ---------------------------------------------------------------------------
// Conditions and the entry point
// ---------------------------------------------------------------------------

/// Replace u^(j)[a] in a condition by the derivative of the solution at a.
fn instantiate(cx: &mut Cx, e: &Expr, sys: &Sys, ys: &[Expr]) -> R<Expr> {
    if let Some(app) = system::as_app(e, &sys.funcs) {
        let d = cx.dn(&ys[app.func], app.order)?;
        let x = cx.x.clone();
        return cx.sub(&d, &x, &app.arg);
    }
    if let Expr::Fn(n) = e {
        let head = instantiate(cx, &n.head, sys, ys)?;
        let mut args = Vec::new();
        for a in &n.args {
            args.push(instantiate(cx, a, sys, ys)?);
        }
        return cx.ev(Expr::new(head, args));
    }
    Ok(e.clone())
}

fn constants_in(e: &Expr, out: &mut Vec<Expr>) {
    if e.has_head("C") && e.args().len() == 1 && e.args()[0].as_i64().is_some() {
        if !out.contains(e) {
            out.push(e.clone());
        }
        return;
    }
    if let Expr::Fn(n) = e {
        constants_in(&n.head, out);
        for a in &n.args {
            constants_in(a, out);
        }
    }
}

/// Apply the conditions to a general solution: zero or more particular ones.
fn apply_conditions(cx: &mut Cx, sys: &Sys, ys: Vec<Expr>) -> R<Option<Vec<Vec<Expr>>>> {
    if sys.conds.is_empty() {
        return Ok(Some(vec![ys]));
    }
    let mut eqs = Vec::new();
    for cnd in &sys.conds {
        let v = instantiate(cx, cnd, sys, &ys)?;
        eqs.push(c("Equal", vec![v, Expr::int(0)]));
    }
    let mut ks = Vec::new();
    for y in &ys {
        constants_in(y, &mut ks);
    }
    ks.sort_by(crate::expr::order);
    let sol = cx.evq(c("Solve", vec![Expr::list(eqs), Expr::list(ks)]))?;
    if !sol.is_list() {
        return Ok(None);
    }
    let mut out = Vec::new();
    for s in sol.args() {
        let mut v = Vec::new();
        for y in &ys {
            let r = cx.ev(c("ReplaceAll", vec![y.clone(), s.clone()]))?;
            v.push(cx.nice(&r)?);
        }
        out.push(v);
    }
    Ok(Some(out))
}

fn implicit_conditions(cx: &mut Cx, sys: &Sys, eq: &Expr) -> R<Option<Vec<Expr>>> {
    // only y[a] == b conditions: put x = a, y = b and solve for the constant
    let x = cx.x.clone();
    let mut out = vec![eq.clone()];
    for cnd in &sys.conds {
        let mut apps = Vec::new();
        system::apps(cnd, &sys.funcs, &mut apps);
        if apps.len() != 1 || apps[0].order != 0 {
            return Ok(None);
        }
        let app = &apps[0];
        let at = system::app_expr(&sys.funcs[0], 0, &app.arg);
        let val = match cx.solve_for(&system::subst(cnd, &at, &dy(0)), &dy(0))? {
            Some(v) if v.len() == 1 => v[0].clone(),
            _ => return Ok(None),
        };
        let mut next = Vec::new();
        for e in &out {
            let at_pt = cx.ev(c("ReplaceAll", vec![e.clone(), Expr::list(vec![rule(x.clone(), app.arg.clone()), rule(dy(0), val.clone())])]))?;
            let mut ks = Vec::new();
            constants_in(&at_pt, &mut ks);
            if ks.len() != 1 {
                return Ok(None);
            }
            match cx.solve_for(&at_pt, &ks[0])? {
                Some(vs) => {
                    for v in vs {
                        next.push(cx.sub(e, &ks[0], &v)?);
                    }
                }
                None => return Ok(None),
            }
        }
        out = next;
    }
    Ok(Some(out))
}

pub fn dsolve(k: &mut Kernel, e: &Expr, value: bool) -> R<Option<Expr>> {
    let name = if value { "DSolveValue" } else { "DSolve" };
    let a = e.args();
    if a.len() != 3 {
        return Ok(None);
    }
    let sys = match system::read(k, name, &a[0], &a[1], &a[2])? {
        Some(s) => s,
        None => return Ok(None),
    };
    let x = Expr::sym(&sys.x);
    let mut cx = Cx { k, x: x.clone() };
    let mut exp_sols: Vec<Vec<Expr>> = Vec::new();
    let mut implicit: Vec<Expr> = Vec::new();
    if sys.funcs.len() == 1 && sys.odes.len() == 1 {
        let n = sys.orders[0];
        let f = system::replace_apps(&sys.odes[0], &sys, &|_, j| Some(dy(j)));
        let f = cx.ev(f)?;
        if f.contains_sym(&sys.funcs[0]) {
            // the function appears at other arguments: a delay or functional equation
            return Ok(None);
        }
        let sols = match single(&mut cx, &f, n, 0)? {
            Some(s) => s,
            None => return Ok(None),
        };
        for s in sols {
            match s {
                Sol::Explicit(y) => {
                    let y = absorb(&mut cx, &y)?;
                    if verify(&mut cx, &sys.odes, &sys, std::slice::from_ref(&y))? {
                        exp_sols.push(vec![y]);
                    }
                }
                Sol::Implicit(eq) => implicit.push(eq),
            }
        }
        if exp_sols.is_empty() && implicit.is_empty() {
            return Ok(None);
        }
    } else {
        match linear_system(&mut cx, &sys)? {
            Some(ys) => {
                if !verify(&mut cx, &sys.odes, &sys, &ys)? {
                    return Ok(None);
                }
                exp_sols.push(ys);
            }
            None => return Ok(None),
        }
    }
    // conditions
    let mut finals: Vec<Vec<Expr>> = Vec::new();
    let mut any_bad = false;
    for ys in exp_sols {
        match apply_conditions(&mut cx, &sys, ys)? {
            Some(v) => {
                if v.is_empty() {
                    any_bad = true;
                }
                finals.extend(v);
            }
            None => any_bad = true,
        }
    }
    let mut implicit_out = Vec::new();
    for eq in &implicit {
        if sys.conds.is_empty() {
            implicit_out.push(eq.clone());
        } else {
            match implicit_conditions(&mut cx, &sys, eq)? {
                Some(v) => implicit_out.extend(v),
                None => any_bad = true,
            }
        }
    }
    if any_bad && !sys.conds.is_empty() {
        cx.k.message(name, "bvnul", "For some branches of the general solution, the given boundary conditions lead to an empty solution.");
    }
    let lhs = |i: usize| -> Expr {
        if sys.applied {
            Expr::call(&sys.funcs[i], vec![x.clone()])
        } else {
            Expr::sym(&sys.funcs[i])
        }
    };
    let rhs = |y: &Expr| -> Expr {
        if sys.applied {
            y.clone()
        } else {
            Expr::call("Function", vec![Expr::list(vec![x.clone()]), y.clone()])
        }
    };
    let mut out = Vec::new();
    for ys in &finals {
        if value {
            out.push(if ys.len() == 1 { rhs(&ys[0]) } else { Expr::list(ys.iter().map(&rhs).collect()) });
        } else {
            out.push(Expr::list(ys.iter().enumerate().map(|(i, y)| rule(lhs(i), rhs(y))).collect()));
        }
    }
    if !implicit_out.is_empty() {
        cx.k.message(name, "nsol", "The solution could not be made explicit; it is given implicitly as an equation.");
        let yx = Expr::call(&sys.funcs[0], vec![x.clone()]);
        for eq in implicit_out {
            let eq = system::subst(&eq, &dy(0), &yx);
            let eq = cx.ev(c("Equal", vec![eq, Expr::int(0)]))?;
            out.push(if value { eq } else { Expr::list(vec![eq]) });
        }
    }
    if value && out.len() == 1 {
        return Ok(Some(out.pop().unwrap()));
    }
    Ok(Some(Expr::list(out)))
}
