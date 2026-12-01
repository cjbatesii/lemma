//! Reading differential equations: which functions are unknown, their
//! orders, which equations are differential and which are conditions.

use crate::eval::{Kernel, R};
use crate::expr::Expr;

/// An occurrence of an unknown function or one of its derivatives.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub func: usize,
    pub order: usize,
    pub arg: Expr,
}

/// e itself as u[a] or Derivative[k][u][a].
pub fn as_app(e: &Expr, funcs: &[String]) -> Option<App> {
    let n = match e {
        Expr::Fn(n) if n.args.len() == 1 => n,
        _ => return None,
    };
    if let Some(name) = n.head.sym_name() {
        return funcs.iter().position(|f| f == name).map(|i| App { func: i, order: 0, arg: n.args[0].clone() });
    }
    if let Expr::Fn(h) = &n.head {
        if h.head.has_head("Derivative") && h.args.len() == 1 && h.head.args().len() == 1 {
            if let (Some(name), Some(k)) = (h.args[0].sym_name(), h.head.args()[0].as_i64()) {
                return funcs.iter().position(|f| f == name).map(|i| App { func: i, order: k.max(0) as usize, arg: n.args[0].clone() });
            }
        }
    }
    None
}

/// Unknown functions found in an expression.
pub fn apps(e: &Expr, funcs: &[String], out: &mut Vec<App>) {
    if let Some(a) = as_app(e, funcs) {
        out.push(a);
        return;
    }
    if let Expr::Fn(n) = e {
        apps(&n.head, funcs, out);
        for a in &n.args {
            apps(a, funcs, out);
        }
    }
}

pub struct Sys {
    pub x: String,
    pub funcs: Vec<String>,
    /// whether each function was given as u[x] (results as u[x] -> ...)
    pub applied: bool,
    pub orders: Vec<usize>,
    /// differential equations, as lhs - rhs
    pub odes: Vec<Expr>,
    /// conditions: equations without the independent variable, as lhs - rhs
    pub conds: Vec<Expr>,
}

fn eqs_of(e: &Expr) -> Vec<Expr> {
    if e.is_list() || e.has_head("And") {
        e.args().iter().flat_map(eqs_of).collect()
    } else {
        vec![e.clone()]
    }
}

/// Analyse DSolve/NDSolve arguments: equations, functions, and the variable
/// (a symbol, or {x, a, b}).
pub fn read(k: &mut Kernel, fname: &str, eqs: &Expr, funcs: &Expr, var: &Expr) -> R<Option<Sys>> {
    let x = match var.sym_name().or_else(|| var.args().first().and_then(|v| v.sym_name())) {
        Some(x) => x.to_string(),
        None => {
            k.message(fname, "dvar", &format!("{} is not a valid independent variable.", crate::format::standard(var)));
            return Ok(None);
        }
    };
    let fl: Vec<&Expr> = if funcs.is_list() { funcs.args().iter().collect() } else { vec![funcs] };
    let mut names = Vec::new();
    let mut applied = false;
    for f in fl {
        if let Some(s) = f.sym_name() {
            names.push(s.to_string());
        } else if let Some(s) = f.head().sym_name() {
            applied = true;
            names.push(s.to_string());
        } else {
            k.message(fname, "dvlen", &format!("{} is not a function to solve for.", crate::format::standard(f)));
            return Ok(None);
        }
    }
    let xs = Expr::sym(&x);
    let mut odes = Vec::new();
    let mut conds = Vec::new();
    let mut orders = vec![0usize; names.len()];
    for eq in eqs_of(eqs) {
        let diff = if eq.has_head("Equal") && eq.args().len() == 2 {
            Expr::call("Plus", vec![eq.args()[0].clone(), Expr::call("Times", vec![Expr::int(-1), eq.args()[1].clone()])])
        } else if eq.is_true() {
            continue;
        } else {
            k.message(fname, "deqn", &format!("{} is not an equation.", crate::format::standard(&eq)));
            return Ok(None);
        };
        let mut found = Vec::new();
        apps(&diff, &names, &mut found);
        if found.iter().any(|a| a.arg == xs) {
            for a in &found {
                if a.arg == xs {
                    orders[a.func] = orders[a.func].max(a.order);
                }
            }
            odes.push(diff);
        } else if !found.is_empty() {
            conds.push(diff);
        } else {
            k.message(fname, "deqn", &format!("{} has none of the unknown functions.", crate::format::standard(&eq)));
            return Ok(None);
        }
    }
    if odes.is_empty() {
        k.message(fname, "deqn", "There are no differential equations to solve.");
        return Ok(None);
    }
    Ok(Some(Sys { x, funcs: names, applied, orders, odes, conds }))
}

/// Replace u[x], u'[x], ... by symbols, using `name(func, order)`.
pub fn replace_apps(e: &Expr, sys: &Sys, name: &dyn Fn(usize, usize) -> Option<Expr>) -> Expr {
    if let Some(a) = as_app(e, &sys.funcs) {
        if a.arg.is_sym(&sys.x) {
            if let Some(s) = name(a.func, a.order) {
                return s;
            }
        }
    }
    if let Expr::Fn(n) = e {
        let head = replace_apps(&n.head, sys, name);
        let args = n.args.iter().map(|a| replace_apps(a, sys, name)).collect();
        return Expr::new(head, args);
    }
    e.clone()
}

/// Replace every occurrence of `what` in e by `with`.
pub fn subst(e: &Expr, what: &Expr, with: &Expr) -> Expr {
    if e == what {
        return with.clone();
    }
    if let Expr::Fn(n) = e {
        let head = subst(&n.head, what, with);
        let args = n.args.iter().map(|a| subst(a, what, with)).collect();
        return Expr::new(head, args);
    }
    e.clone()
}

pub fn app_expr(f: &str, order: usize, arg: &Expr) -> Expr {
    if order == 0 {
        Expr::call(f, vec![arg.clone()])
    } else {
        Expr::new(Expr::new(Expr::call("Derivative", vec![Expr::int(order as i64)]), vec![Expr::sym(f)]), vec![arg.clone()])
    }
}
