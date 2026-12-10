//! Differentiation: D and Derivative (f', f'').

use crate::eval::{Kernel, R};
use crate::expr::{intern, Expr};
use crate::pattern::subst_with;

fn c(h: &str, a: Vec<Expr>) -> Expr {
    Expr::call(h, a)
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

/// Derivative of a built-in function of one argument at u, if known.
fn known(f: &str, u: &Expr) -> Option<Expr> {
    let u = u.clone();
    let half = crate::num::rat(crate::num::ib(-1), crate::num::ib(2));
    let one_minus_sq = c("Plus", vec![Expr::int(1), neg(pow(u.clone(), Expr::int(2)))]);
    Some(match f {
        "Sin" => c("Cos", vec![u]),
        "Cos" => neg(c("Sin", vec![u])),
        "Tan" => pow(c("Sec", vec![u]), Expr::int(2)),
        "Cot" => neg(pow(c("Csc", vec![u]), Expr::int(2))),
        "Sec" => times(vec![c("Sec", vec![u.clone()]), c("Tan", vec![u])]),
        "Csc" => neg(times(vec![c("Cot", vec![u.clone()]), c("Csc", vec![u])])),
        "Log" => pow(u, Expr::int(-1)),
        "ArcSin" => pow(one_minus_sq, half),
        "ArcCos" => neg(pow(one_minus_sq, half)),
        "ArcTan" => pow(c("Plus", vec![Expr::int(1), pow(u, Expr::int(2))]), Expr::int(-1)),
        "Sinh" => c("Cosh", vec![u]),
        "Cosh" => c("Sinh", vec![u]),
        "Tanh" => pow(c("Sech", vec![u]), Expr::int(2)),
        "Coth" => neg(pow(c("Csch", vec![u]), Expr::int(2))),
        "Sech" => neg(times(vec![c("Sech", vec![u.clone()]), c("Tanh", vec![u])])),
        "Csch" => neg(times(vec![c("Coth", vec![u.clone()]), c("Csch", vec![u])])),
        "Exp" => c("Exp", vec![u]),
        "ArcSinh" => pow(c("Plus", vec![Expr::int(1), pow(u, Expr::int(2))]), half),
        "ArcCosh" => times(vec![
            pow(c("Plus", vec![Expr::int(-1), u.clone()]), half.clone()),
            pow(c("Plus", vec![Expr::int(1), u]), half),
        ]),
        "ArcTanh" => pow(one_minus_sq, Expr::int(-1)),
        _ => return None,
    })
}

pub fn is_known(f: &str) -> bool {
    known(f, &Expr::int(0)).is_some()
}

/// d e / d x, unevaluated (the caller evaluates).
pub fn d(e: &Expr, x: &Expr) -> Expr {
    if e == x {
        return Expr::int(1);
    }
    if !e.contains(x) {
        return Expr::int(0);
    }
    let n = match e {
        Expr::Fn(n) => n,
        _ => return Expr::int(0),
    };
    let a = &n.args;
    match n.head.sym_name() {
        Some("Plus") => return c("Plus", a.iter().map(|t| d(t, x)).collect()),
        // Piecewise: differentiate each piece, keeping its condition
        Some("Piecewise") if !a.is_empty() && a[0].is_list() && a[0].args().iter().all(|p| p.is_list() && p.args().len() == 2) => {
            let pieces = a[0].args().iter().map(|p| Expr::list(vec![d(&p.args()[0], x), p.args()[1].clone()])).collect();
            let mut args = vec![Expr::list(pieces)];
            if let Some(dflt) = a.get(1) {
                args.push(d(dflt, x));
            }
            return c("Piecewise", args);
        }
        Some("Times") => {
            let mut terms = Vec::new();
            for i in 0..a.len() {
                if !a[i].contains(x) {
                    continue;
                }
                let mut f: Vec<Expr> = a.clone();
                f[i] = d(&a[i], x);
                terms.push(times(f));
            }
            return c("Plus", terms);
        }
        Some("Power") if a.len() == 2 => {
            let (b, p) = (&a[0], &a[1]);
            if !p.contains(x) {
                let pm1 = c("Plus", vec![p.clone(), Expr::int(-1)]);
                return times(vec![p.clone(), pow(b.clone(), pm1), d(b, x)]);
            }
            if !b.contains(x) {
                return times(vec![e.clone(), c("Log", vec![b.clone()]), d(p, x)]);
            }
            let inner = c(
                "Plus",
                vec![
                    times(vec![d(p, x), c("Log", vec![b.clone()])]),
                    times(vec![p.clone(), d(b, x), pow(b.clone(), Expr::int(-1))]),
                ],
            );
            return times(vec![e.clone(), inner]);
        }
        Some("List") | Some("Equal") | Some("Unequal") | Some("Rule") => {
            return Expr::new(n.head.clone(), a.iter().map(|t| d(t, x)).collect());
        }
        Some(f) if a.len() == 1 => {
            if let Some(fp) = known(f, &a[0]) {
                return times(vec![fp, d(&a[0], x)]);
            }
        }
        _ => {}
    }
    // f[u1, ..., un] or Derivative[k...][f][u...]: chain rule through Derivative
    let (base, orders) = match &n.head {
        Expr::Fn(h) if h.head.has_head("Derivative") && h.args.len() == 1 => {
            let ks: Vec<i64> = h.head.args().iter().map(|k| k.as_i64().unwrap_or(0)).collect();
            (h.args[0].clone(), ks)
        }
        _ => (n.head.clone(), vec![0; a.len()]),
    };
    let mut terms = Vec::new();
    for i in 0..a.len() {
        if !a[i].contains(x) {
            continue;
        }
        let mut ks = orders.clone();
        ks.resize(a.len(), 0);
        ks[i] += 1;
        let dh = Expr::new(c("Derivative", ks.into_iter().map(Expr::int).collect()), vec![base.clone()]);
        terms.push(times(vec![Expr::new(dh, a.clone()), d(&a[i], x)]));
    }
    c("Plus", terms)
}

/// D[f, x], D[f, {x, n}], D[f, x, y, ...]
pub fn d_builtin(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() < 2 {
        return Ok(None);
    }
    let mut cur = a[0].clone();
    for spec in &a[1..] {
        let (x, n) = if spec.is_list() && spec.args().len() == 2 {
            match spec.args()[1].as_i64() {
                Some(n) if n >= 0 => (spec.args()[0].clone(), n),
                _ => return Ok(None),
            }
        } else {
            (spec.clone(), 1)
        };
        if x.is_number() || matches!(x, Expr::Str(_)) {
            k.message("D", "ivar", &format!("{} is not a valid variable.", crate::format::standard(&x)));
            return Ok(None);
        }
        for _ in 0..n {
            k.check_abort()?;
            cur = k.eval(&d(&cur, &x))?;
        }
    }
    Ok(Some(cur))
}

/// Derivative[n1, n2, ...][f]: the derivative as a pure function, when it can be found.
pub fn derivative(k: &mut Kernel, dhead: &Expr, args: &[Expr]) -> R<Option<Expr>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let ns: Option<Vec<i64>> = dhead.args().iter().map(|x| x.as_i64().filter(|&n| n >= 0)).collect();
    let ns = match ns {
        Some(v) if !v.is_empty() => v,
        _ => return Ok(None),
    };
    let f = &args[0];
    if ns.iter().all(|&n| n == 0) {
        return Ok(Some(f.clone()));
    }
    let can = match f {
        Expr::Sym(s) => is_known(s) || k.defs.get(s).is_some_and(|d| !d.down.is_empty()),
        _ => f.has_head("Function"),
    };
    if !can {
        return Ok(None);
    }
    let vars: Vec<Expr> = (1..=ns.len()).map(|i| Expr::Sym(intern(&format!("Derivative${}", i)))).collect();
    let applied = k.eval(&Expr::new(f.clone(), vars.clone()))?;
    if let Expr::Sym(s) = f {
        if !is_known(s) && applied.head() == *f {
            return Ok(None); // the definitions did not apply
        }
    }
    let mut body = applied;
    for (i, &n) in ns.iter().enumerate() {
        for _ in 0..n {
            body = k.eval(&d(&body, &vars[i]))?;
        }
    }
    let names: Vec<String> = vars.iter().map(|v| v.sym_name().unwrap().to_string()).collect();
    let slotted = subst_with(&body, &|s| names.iter().position(|n| n == s).map(|i| c("Slot", vec![Expr::int(i as i64 + 1)])));
    Ok(Some(c("Function", vec![slotted])))
}
