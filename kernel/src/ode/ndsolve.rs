//! NDSolve: numerical solution of ordinary differential equations.
//!
//! The equations are solved for the highest derivatives and written as a
//! first-order system; initial value problems are integrated from the point
//! of the initial conditions in both directions; boundary value problems are
//! solved by shooting (Newton's method on the missing initial values).

use super::interp;
use super::rk::{self, Stop};
use super::system::{self, Sys};
use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::graphics::compile::Fun;

fn c(h: &str, a: Vec<Expr>) -> Expr {
    Expr::call(h, a)
}

fn state_name(f: usize, j: usize) -> String {
    format!("NDSolve$s{}x{}", f, j)
}

fn top_name(f: usize) -> String {
    format!("NDSolve$d{}", f)
}

/// The first-order system: state = (u, u', ..., u^(k-1)) for each u.
struct First {
    /// (function, derivative order) of each state component
    comps: Vec<(usize, usize)>,
    /// highest derivative of each function, as a function of (x, state)
    tops: Vec<Fun>,
}

fn first_order(k: &mut Kernel, sys: &Sys) -> R<Option<First>> {
    let mut comps = Vec::new();
    for (f, &ord) in sys.orders.iter().enumerate() {
        if ord == 0 {
            k.message("NDSolve", "ndnum", &format!("The function {} does not appear differentiated; only differential equations are supported.", sys.funcs[f]));
            return Ok(None);
        }
        for j in 0..ord {
            comps.push((f, j));
        }
    }
    if sys.odes.len() != sys.funcs.len() {
        k.message("NDSolve", "ndode", &format!("There are {} differential equations for {} unknown functions.", sys.odes.len(), sys.funcs.len()));
        return Ok(None);
    }
    let rename = |f: usize, j: usize| -> Option<Expr> {
        if j < sys.orders[f] {
            Some(Expr::sym(&state_name(f, j)))
        } else if j == sys.orders[f] {
            Some(Expr::sym(&top_name(f)))
        } else {
            None
        }
    };
    let eqs: Vec<Expr> = sys.odes.iter().map(|e| c("Equal", vec![system::replace_apps(e, sys, &rename), Expr::int(0)])).collect();
    let tops: Vec<Expr> = (0..sys.funcs.len()).map(|f| Expr::sym(&top_name(f))).collect();
    let sol = k.eval_quiet(&c("Solve", vec![Expr::list(eqs), Expr::list(tops.clone())]))?;
    let rules = match sol.args().first() {
        Some(r) if sol.is_list() && r.is_list() => r.clone(),
        _ => {
            k.message("NDSolve", "ntdv", "Cannot solve to find an explicit formula for the derivatives.");
            return Ok(None);
        }
    };
    let mut vars: Vec<String> = vec![sys.x.clone()];
    vars.extend(comps.iter().map(|&(f, j)| state_name(f, j)));
    let vr: Vec<&str> = vars.iter().map(|s| s.as_str()).collect();
    let mut funs = Vec::new();
    for t in &tops {
        let rhs = rules.args().iter().find(|r| r.args()[0] == *t).map(|r| r.args()[1].clone());
        let rhs = match rhs {
            Some(r) => r,
            None => {
                k.message("NDSolve", "ntdv", "Cannot solve to find an explicit formula for the derivatives.");
                return Ok(None);
            }
        };
        funs.push(Fun::new(k, &rhs, &vr)?);
    }
    Ok(Some(First { comps, tops: funs }))
}

impl First {
    fn rhs(&self, k: &mut Kernel, x: f64, y: &[f64], out: &mut [f64]) -> R<()> {
        let mut v = Vec::with_capacity(y.len() + 1);
        v.push(x);
        v.extend_from_slice(y);
        for (i, &(f, j)) in self.comps.iter().enumerate() {
            // u^(j)' is the next component, or the solved top derivative
            out[i] = match self.comps.get(i + 1) {
                Some(&(g, _)) if g == f => y[i + 1],
                _ => self.tops[f].eval(k, &v)?,
            };
            let _ = j;
        }
        Ok(())
    }
}

/// A condition u^(j)[p] == value.
struct Cond {
    comp: usize,
    point: f64,
    value: f64,
}

fn read_conds(k: &mut Kernel, sys: &Sys, first: &First) -> R<Option<Vec<Cond>>> {
    let mut out = Vec::new();
    for c0 in &sys.conds {
        let mut found = Vec::new();
        system::apps(c0, &sys.funcs, &mut found);
        if found.len() != 1 {
            k.message("NDSolve", "ndcond", &format!("The condition {} == 0 should give one value of one function.", crate::format::standard(c0)));
            return Ok(None);
        }
        let a = &found[0];
        let comp = match first.comps.iter().position(|&(f, j)| f == a.func && j == a.order) {
            Some(i) => i,
            None => {
                k.message("NDSolve", "ndcond", &format!("The condition on {} is of too high an order.", sys.funcs[a.func]));
                return Ok(None);
            }
        };
        let point = match crate::builtins::arith::nvalue(k, &a.arg)? {
            Some(p) if p.is_finite() => p,
            _ => {
                k.message("NDSolve", "ndcond", &format!("The point {} in a condition is not a number.", crate::format::standard(&a.arg)));
                return Ok(None);
            }
        };
        // the condition is linear in the one value: solve for it
        let s = Expr::sym("NDSolve$v");
        let app = system::app_expr(&sys.funcs[a.func], a.order, &a.arg);
        let e = system::subst(c0, &app, &s);
        let sol = k.eval_quiet(&c("Solve", vec![c("Equal", vec![e, Expr::int(0)]), s.clone()]))?;
        let v = sol.args().first().and_then(|r| r.args().first()).map(|r| r.args()[1].clone());
        let value = match v {
            Some(v) => crate::builtins::arith::nvalue(k, &v)?,
            None => None,
        };
        match value {
            Some(v) if v.is_finite() => out.push(Cond { comp, point, value: v }),
            _ => {
                k.message("NDSolve", "ndcond", &format!("Cannot read the value in the condition {} == 0.", crate::format::standard(c0)));
                return Ok(None);
            }
        }
    }
    Ok(Some(out))
}

struct Solution {
    t: Vec<f64>,
    y: Vec<Vec<f64>>,
    f: Vec<Vec<f64>>,
    stop: Option<(String, f64)>,
}

/// Integrate from x0 across [a, b] (both directions as needed).
fn solve_ivp(k: &mut Kernel, first: &First, x0: f64, y0: &[f64], a: f64, b: f64, opts: &Opts) -> R<Solution> {
    let mut rhs = |k: &mut Kernel, x: f64, y: &[f64], out: &mut [f64]| first.rhs(k, x, y, out);
    let mut stop = None;
    let mut back = None;
    if a < x0 {
        let (p, s) = rk::integrate(k, &mut rhs, x0, y0, a, opts.rtol, opts.atol, opts.max_steps)?;
        note(&mut stop, s);
        back = Some(p);
    }
    let (fwd, s) = if b > x0 {
        rk::integrate(k, &mut rhs, x0, y0, b, opts.rtol, opts.atol, opts.max_steps)?
    } else {
        rk::integrate(k, &mut rhs, x0, y0, x0, opts.rtol, opts.atol, opts.max_steps)?
    };
    note(&mut stop, s);
    let mut t = Vec::new();
    let mut y = Vec::new();
    let mut f = Vec::new();
    if let Some(p) = back {
        for i in (1..p.t.len()).rev() {
            t.push(p.t[i]);
            y.push(p.y[i].clone());
            f.push(p.f[i].clone());
        }
    }
    t.extend(fwd.t);
    y.extend(fwd.y);
    f.extend(fwd.f);
    Ok(Solution { t, y, f, stop })
}

fn note(stop: &mut Option<(String, f64)>, s: Stop) {
    match s {
        Stop::Done => {}
        Stop::MaxSteps(x) => *stop = Some(("mxst".into(), x)),
        Stop::Tiny(x) => *stop = Some(("ndsz".into(), x)),
    }
}

struct Opts {
    rtol: f64,
    atol: f64,
    max_steps: usize,
}

fn opts(k: &mut Kernel, args: &[Expr]) -> R<Opts> {
    let o = crate::graphics::build::options(args);
    let mut r = Opts { rtol: 1e-8, atol: 1e-10, max_steps: 20000 };
    if let Some(v) = crate::graphics::build::opt(&o, "MaxSteps") {
        if v.is_sym("Infinity") {
            r.max_steps = usize::MAX;
        } else if let Some(n) = k.eval(v)?.as_i64() {
            r.max_steps = n.max(10) as usize;
        }
    }
    if let Some(v) = crate::graphics::build::opt(&o, "PrecisionGoal") {
        if let Some(p) = crate::builtins::arith::nvalue(k, v)? {
            r.rtol = 10f64.powf(-p.clamp(2.0, 13.0));
        }
    }
    if let Some(v) = crate::graphics::build::opt(&o, "AccuracyGoal") {
        if let Some(p) = crate::builtins::arith::nvalue(k, v)? {
            r.atol = 10f64.powf(-p.clamp(2.0, 15.0));
        }
    }
    Ok(r)
}

/// NDSolve[eqns, u, {x, a, b}] → {{u -> InterpolatingFunction[...]}}
pub fn ndsolve(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() < 3 {
        return Ok(None);
    }
    let range = &a[2];
    if !range.is_list() || range.args().len() != 3 {
        k.message("NDSolve", "ndlim", &format!("Range specification {} is not of the form {{x, xmin, xmax}}.", crate::format::standard(range)));
        return Ok(None);
    }
    let (lo, hi) = match (crate::builtins::arith::nvalue(k, &range.args()[1])?, crate::builtins::arith::nvalue(k, &range.args()[2])?) {
        (Some(p), Some(q)) if p.is_finite() && q.is_finite() && p != q => (p.min(q), p.max(q)),
        _ => {
            k.message("NDSolve", "ndlim", &format!("Range specification {} is not of the form {{x, xmin, xmax}}.", crate::format::standard(range)));
            return Ok(None);
        }
    };
    let sys = match system::read(k, "NDSolve", &a[0], &a[1], range)? {
        Some(s) => s,
        None => return Ok(None),
    };
    let first = match first_order(k, &sys)? {
        Some(f) => f,
        None => return Ok(None),
    };
    let conds = match read_conds(k, &sys, &first)? {
        Some(c) => c,
        None => return Ok(None),
    };
    let opts = opts(k, &a[3..])?;
    let m = first.comps.len();
    if conds.len() != m {
        k.message("NDSolve", "ndnco", &format!("The number of constraints ({}) (initial conditions) is not equal to the total differential order of the system ({}).", conds.len(), m));
        return Ok(None);
    }
    // the point with the most conditions starts the integration
    let mut points: Vec<f64> = conds.iter().map(|c| c.point).collect();
    points.sort_by(|a, b| a.partial_cmp(b).unwrap());
    points.dedup();
    let x0 = *points.iter().max_by_key(|p| conds.iter().filter(|c| c.point == **p).count()).unwrap();
    let mut y0 = vec![0.0; m];
    let mut known = vec![false; m];
    for c0 in conds.iter().filter(|c| c.point == x0) {
        if known[c0.comp] {
            k.message("NDSolve", "ndcond", "Two conditions give the same value.");
            return Ok(None);
        }
        y0[c0.comp] = c0.value;
        known[c0.comp] = true;
    }
    let others: Vec<&Cond> = conds.iter().filter(|c| c.point != x0).collect();
    let (a_int, b_int) = (lo.min(x0), hi.max(x0));
    let sol = if others.is_empty() {
        solve_ivp(k, &first, x0, &y0, a_int, b_int, &opts)?
    } else {
        // shooting: choose the unknown initial values so the other conditions hold
        let unknown: Vec<usize> = (0..m).filter(|i| !known[*i]).collect();
        let span_lo = others.iter().map(|c| c.point).fold(x0, f64::min);
        let span_hi = others.iter().map(|c| c.point).fold(x0, f64::max);
        let residual = |k: &mut Kernel, u: &[f64]| -> R<Option<Vec<f64>>> {
            let mut y = y0.clone();
            for (i, &j) in unknown.iter().enumerate() {
                y[j] = u[i];
            }
            let s = solve_ivp(k, &first, x0, &y, span_lo, span_hi, &opts)?;
            if s.stop.is_some() {
                return Ok(None);
            }
            let d = interp_all(&s);
            Ok(Some(others.iter().map(|c| d[c.comp].eval(c.point, 0) - c.value).collect()))
        };
        let mut u = vec![0.0; unknown.len()];
        let mut ok = false;
        for _ in 0..60 {
            let r = match residual(k, &u)? {
                Some(r) => r,
                None => break,
            };
            let norm = r.iter().map(|x| x * x).sum::<f64>().sqrt();
            if norm < 1e-9 * (1.0 + others.iter().map(|c| c.value.abs()).fold(0.0, f64::max)) {
                ok = true;
                break;
            }
            // Jacobian by differences
            let n = u.len();
            let mut jac = vec![vec![0.0; n]; n];
            for j in 0..n {
                let h = 1e-6 * (1.0 + u[j].abs());
                let mut up = u.clone();
                up[j] += h;
                let rp = match residual(k, &up)? {
                    Some(r) => r,
                    None => return Ok(None),
                };
                for i in 0..n {
                    jac[i][j] = (rp[i] - r[i]) / h;
                }
            }
            let jc: Vec<Vec<crate::linalg::field::C>> = jac.iter().map(|row| row.iter().map(|&v| crate::linalg::field::C::new(v, 0.0)).collect()).collect();
            let rc: Vec<crate::linalg::field::C> = r.iter().map(|&v| crate::linalg::field::C::new(-v, 0.0)).collect();
            match crate::linalg::numeric::lu_solve(&jc, &rc) {
                Some(du) => {
                    for j in 0..n {
                        u[j] += du[j].re;
                    }
                }
                None => break,
            }
        }
        if !ok {
            k.message("NDSolve", "bvnr", "The boundary value problem could not be solved by shooting: Newton's method did not converge.");
            return Ok(None);
        }
        for (i, &j) in unknown.iter().enumerate() {
            y0[j] = u[i];
        }
        solve_ivp(k, &first, x0, &y0, a_int, b_int, &opts)?
    };
    if let Some((tag, at)) = &sol.stop {
        let xs = crate::format::standard(&Expr::Real(*at));
        if tag == "mxst" {
            k.message("NDSolve", "mxst", &format!("Maximum number of {} steps reached at the point {} == {}.", opts.max_steps, sys.x, xs));
        } else {
            k.message("NDSolve", "ndsz", &format!("At {} == {}, step size is effectively zero; singularity or stiff system suspected.", sys.x, xs));
        }
    }
    // one InterpolatingFunction per unknown function
    let lo_t = *sol.t.first().unwrap();
    let hi_t = *sol.t.last().unwrap();
    // second derivatives of the state along the solution, by central
    // differences of the right-hand side in the direction of the flow
    let n_state = first.comps.len();
    let mut accel: Vec<Vec<f64>> = Vec::with_capacity(sol.t.len());
    for (i, &t) in sol.t.iter().enumerate() {
        let (y, f0) = (&sol.y[i], &sol.f[i]);
        let eps = 1e-5 * t.abs().max(1.0);
        let yp: Vec<f64> = (0..n_state).map(|j| y[j] + eps * f0[j]).collect();
        let ym: Vec<f64> = (0..n_state).map(|j| y[j] - eps * f0[j]).collect();
        let (mut fp, mut fm) = (vec![0.0; n_state], vec![0.0; n_state]);
        first.rhs(k, t + eps, &yp, &mut fp)?;
        first.rhs(k, t - eps, &ym, &mut fm)?;
        accel.push((0..n_state).map(|j| (fp[j] - fm[j]) / (2.0 * eps)).collect());
    }
    let mut rules = Vec::new();
    for (f, name) in sys.funcs.iter().enumerate() {
        let i0 = first.comps.iter().position(|&(g, j)| g == f && j == 0).unwrap();
        let vals: Vec<f64> = sol.y.iter().map(|y| y[i0]).collect();
        let ders: Vec<f64> = sol.f.iter().map(|d| d[i0]).collect();
        // y'' is the derivative of the y' state when there is one
        let mut second: Vec<f64> = match first.comps.iter().position(|&(g, j)| g == f && j == 1) {
            Some(i1) => sol.f.iter().map(|d| d[i1]).collect(),
            None => accel.iter().map(|a| a[i0]).collect(),
        };
        if second.iter().any(|v| !v.is_finite()) {
            second = interp::slopes(&sol.t, &ders);
        }
        let ifun = interp::make(lo_t, hi_t, &sol.t, &vals, &ders, Some(&second));
        if sys.applied {
            let xs = Expr::sym(&sys.x);
            rules.push(c("Rule", vec![c(name, vec![xs.clone()]), Expr::new(ifun, vec![xs])]));
        } else {
            rules.push(c("Rule", vec![Expr::sym(name), ifun]));
        }
    }
    Ok(Some(Expr::list(vec![Expr::list(rules)])))
}

fn interp_all(s: &Solution) -> Vec<interp::Data> {
    let m = s.y.first().map_or(0, |y| y.len());
    let mut idx: Vec<usize> = (0..s.t.len()).collect();
    idx.sort_by(|a, b| s.t[*a].partial_cmp(&s.t[*b]).unwrap());
    (0..m)
        .map(|j| interp::Data {
            lo: s.t[idx[0]],
            hi: s.t[*idx.last().unwrap()],
            t: idx.iter().map(|&i| s.t[i]).collect(),
            y: idx.iter().map(|&i| s.y[i][j]).collect(),
            d: idx.iter().map(|&i| s.f[i][j]).collect(),
            dd: None,
        })
        .collect()
}

/// NDSolveValue[eqns, expr, {x, a, b}]: expr with the solution put in.
pub fn ndsolve_value(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() < 3 {
        return Ok(None);
    }
    // the unknown functions are the heads in expr that the equations differentiate
    let mut names = Vec::new();
    collect_heads(&a[1], &mut names);
    let mut fs = Vec::new();
    for n in names {
        let mut found = Vec::new();
        system::apps(&a[0], &[n.clone()], &mut found);
        if !found.is_empty() {
            fs.push(Expr::sym(&n));
        }
    }
    if fs.is_empty() {
        return Ok(None);
    }
    let mut args = vec![a[0].clone(), Expr::list(fs), a[2].clone()];
    args.extend_from_slice(&a[3..]);
    let sol = match ndsolve(k, &c("NDSolve", args))? {
        Some(s) => s,
        None => return Ok(None),
    };
    let rules = sol.args()[0].clone();
    Ok(Some(k.eval(&c("ReplaceAll", vec![a[1].clone(), rules]))?))
}

fn collect_heads(e: &Expr, out: &mut Vec<String>) {
    match e {
        Expr::Sym(s) => {
            if !out.iter().any(|x| x == &**s) {
                out.push(s.to_string());
            }
        }
        Expr::Fn(n) => {
            collect_heads(&n.head, out);
            for a in &n.args {
                collect_heads(a, out);
            }
        }
        _ => {}
    }
}
