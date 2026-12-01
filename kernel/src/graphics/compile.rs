//! A small numeric compiler for plotting: turns an expression in the plot
//! variables into a tree evaluated with machine reals. Results that would be
//! complex (Sqrt of a negative, Log of a negative) come out as NaN, which the
//! plots treat as "no point here". Anything it does not know is evaluated by
//! the kernel point by point instead.

use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::num;
use std::rc::Rc;

#[derive(Clone, Copy, Debug)]
pub enum F1 {
    Sin, Cos, Tan, Cot, Sec, Csc,
    ArcSin, ArcCos, ArcTan,
    Sinh, Cosh, Tanh, Coth, Sech, Csch,
    ArcSinh, ArcCosh, ArcTanh,
    Exp, Log, Abs, Sign, Floor, Ceiling, Round, IntegerPart, FractionalPart, Sqrt, Gamma, Factorial,
    Erf, Erfc,
}

#[derive(Clone, Copy, Debug)]
pub enum Op {
    Lt, Le, Gt, Ge, Eq, Ne,
}

#[derive(Clone, Debug)]
pub enum C {
    K(f64),
    V(usize),
    Add(Vec<C>),
    Mul(Vec<C>),
    PowI(Box<C>, i32),
    Pow(Box<C>, Box<C>),
    F(F1, Box<C>),
    Log2(Box<C>, Box<C>),
    ArcTan2(Box<C>, Box<C>),
    Max(Vec<C>),
    Min(Vec<C>),
    Mod(Box<C>, Box<C>),
    If(Box<B>, Box<C>, Box<C>),
    /// an InterpolatingFunction (or a derivative of one) at a point
    Interp(std::rc::Rc<crate::ode::interp::Data>, usize, Box<C>),
}

#[derive(Clone, Debug)]
pub enum B {
    K(bool),
    Cmp(Op, Box<C>, Box<C>),
    And(Vec<B>),
    Or(Vec<B>),
    Not(Box<B>),
}

fn f1(name: &str) -> Option<F1> {
    use F1::*;
    Some(match name {
        "Sin" => Sin,
        "Cos" => Cos,
        "Tan" => Tan,
        "Cot" => Cot,
        "Sec" => Sec,
        "Csc" => Csc,
        "ArcSin" => ArcSin,
        "ArcCos" => ArcCos,
        "ArcTan" => ArcTan,
        "Sinh" => Sinh,
        "Cosh" => Cosh,
        "Tanh" => Tanh,
        "Coth" => Coth,
        "Sech" => Sech,
        "Csch" => Csch,
        "ArcSinh" => ArcSinh,
        "ArcCosh" => ArcCosh,
        "ArcTanh" => ArcTanh,
        "Exp" => Exp,
        "Log" => Log,
        "Abs" => Abs,
        "Sign" => Sign,
        "Floor" => Floor,
        "Ceiling" => Ceiling,
        "Round" => Round,
        "IntegerPart" => IntegerPart,
        "FractionalPart" => FractionalPart,
        "Sqrt" => Sqrt,
        "Gamma" => Gamma,
        "Erf" => Erf,
        "Erfc" => Erfc,
        "Factorial" => Factorial,
        _ => return None,
    })
}

pub fn compile(e: &Expr, vars: &[&str]) -> Option<C> {
    match e {
        Expr::Int(_) | Expr::Rat(_) | Expr::Real(_) => Some(C::K(num::num_f64(e)?)),
        Expr::Sym(s) => {
            if let Some(i) = vars.iter().position(|v| **v == **s) {
                return Some(C::V(i));
            }
            crate::builtins::arith::constant_value(e).map(C::K)
        }
        Expr::Fn(n) => {
            if n.args.len() == 1 {
                if let Some(d) = crate::ode::interp::data(&n.head) {
                    return Some(C::Interp(d, 0, Box::new(compile(&n.args[0], vars)?)));
                }
                if let Expr::Fn(h) = &n.head {
                    if h.head.has_head("Derivative") && h.args.len() == 1 {
                        if let (Some(d), Some(k)) = (crate::ode::interp::data(&h.args[0]), h.head.args().first().and_then(|x| x.as_i64())) {
                            return Some(C::Interp(d, k.max(0) as usize, Box::new(compile(&n.args[0], vars)?)));
                        }
                    }
                }
            }
            let h = n.head.sym_name()?;
            let a = &n.args;
            let all = |a: &[Expr]| -> Option<Vec<C>> { a.iter().map(|x| compile(x, vars)).collect() };
            match h {
                "Plus" => Some(C::Add(all(a)?)),
                "Times" => Some(C::Mul(all(a)?)),
                "Power" if a.len() == 2 => {
                    if let Some(i) = a[1].as_i64() {
                        if i.abs() <= 64 {
                            return Some(C::PowI(Box::new(compile(&a[0], vars)?), i as i32));
                        }
                    }
                    if a[0].is_sym("E") {
                        return Some(C::F(F1::Exp, Box::new(compile(&a[1], vars)?)));
                    }
                    if let Expr::Rat(_) = &a[1] {
                        let r = num::num_f64(&a[1]).unwrap_or(0.0);
                        if r == 0.5 {
                            return Some(C::F(F1::Sqrt, Box::new(compile(&a[0], vars)?)));
                        }
                        if r == -0.5 {
                            return Some(C::PowI(Box::new(C::F(F1::Sqrt, Box::new(compile(&a[0], vars)?))), -1));
                        }
                    }
                    Some(C::Pow(Box::new(compile(&a[0], vars)?), Box::new(compile(&a[1], vars)?)))
                }
                "Log" if a.len() == 2 => Some(C::Log2(Box::new(compile(&a[0], vars)?), Box::new(compile(&a[1], vars)?))),
                "ArcTan" if a.len() == 2 => Some(C::ArcTan2(Box::new(compile(&a[0], vars)?), Box::new(compile(&a[1], vars)?))),
                "Max" if !a.is_empty() => Some(C::Max(all(a)?)),
                "Min" if !a.is_empty() => Some(C::Min(all(a)?)),
                "Mod" if a.len() == 2 => Some(C::Mod(Box::new(compile(&a[0], vars)?), Box::new(compile(&a[1], vars)?))),
                "Piecewise" if (a.len() == 1 || a.len() == 2) && a[0].is_list() => {
                    // nested Ifs, the default last
                    let mut acc = match a.get(1) {
                        Some(d) => compile(d, vars)?,
                        None => C::K(0.0),
                    };
                    for clause in a[0].args().iter().rev() {
                        if !(clause.is_list() && clause.args().len() == 2) {
                            return None;
                        }
                        acc = C::If(Box::new(cond(&clause.args()[1], vars)?), Box::new(compile(&clause.args()[0], vars)?), Box::new(acc));
                    }
                    Some(acc)
                }
                "If" if a.len() == 3 => Some(C::If(Box::new(cond(&a[0], vars)?), Box::new(compile(&a[1], vars)?), Box::new(compile(&a[2], vars)?))),
                "Boole" if a.len() == 1 => Some(C::If(Box::new(cond(&a[0], vars)?), Box::new(C::K(1.0)), Box::new(C::K(0.0)))),
                _ if a.len() == 1 => Some(C::F(f1(h)?, Box::new(compile(&a[0], vars)?))),
                _ => None,
            }
        }
        _ => None,
    }
}

fn cond(e: &Expr, vars: &[&str]) -> Option<B> {
    if e.is_true() {
        return Some(B::K(true));
    }
    if e.is_false() {
        return Some(B::K(false));
    }
    let a = e.args();
    let op = match e.head_name()? {
        "Less" => Op::Lt,
        "LessEqual" => Op::Le,
        "Greater" => Op::Gt,
        "GreaterEqual" => Op::Ge,
        "Equal" => Op::Eq,
        "Unequal" => Op::Ne,
        "And" => return Some(B::And(a.iter().map(|x| cond(x, vars)).collect::<Option<_>>()?)),
        "Or" => return Some(B::Or(a.iter().map(|x| cond(x, vars)).collect::<Option<_>>()?)),
        "Not" if a.len() == 1 => return Some(B::Not(Box::new(cond(&a[0], vars)?))),
        _ => return None,
    };
    if a.len() < 2 {
        return None;
    }
    let cs: Vec<C> = a.iter().map(|x| compile(x, vars)).collect::<Option<_>>()?;
    let mut parts = Vec::new();
    for w in cs.windows(2) {
        parts.push(B::Cmp(op, Box::new(w[0].clone()), Box::new(w[1].clone())));
    }
    Some(if parts.len() == 1 { parts.pop().unwrap() } else { B::And(parts) })
}

impl C {
    pub fn eval(&self, v: &[f64]) -> f64 {
        match self {
            C::K(x) => *x,
            C::V(i) => v[*i],
            C::Add(t) => t.iter().map(|c| c.eval(v)).sum(),
            C::Mul(t) => t.iter().map(|c| c.eval(v)).product(),
            C::PowI(b, n) => {
                let x = b.eval(v);
                if x == 0.0 && *n < 0 {
                    f64::NAN
                } else {
                    x.powi(*n)
                }
            }
            C::Pow(b, e) => {
                let (x, y) = (b.eval(v), e.eval(v));
                if x < 0.0 && y.fract() != 0.0 {
                    f64::NAN
                } else {
                    x.powf(y)
                }
            }
            C::F(f, a) => {
                let x = a.eval(v);
                use F1::*;
                match f {
                    Sin => x.sin(),
                    Cos => x.cos(),
                    Tan => x.tan(),
                    Cot => 1.0 / x.tan(),
                    Sec => 1.0 / x.cos(),
                    Csc => 1.0 / x.sin(),
                    ArcSin => x.asin(),
                    ArcCos => x.acos(),
                    ArcTan => x.atan(),
                    Sinh => x.sinh(),
                    Cosh => x.cosh(),
                    Tanh => x.tanh(),
                    Coth => 1.0 / x.tanh(),
                    Sech => 1.0 / x.cosh(),
                    Csch => 1.0 / x.sinh(),
                    ArcSinh => x.asinh(),
                    ArcCosh => x.acosh(),
                    ArcTanh => {
                        if x.abs() >= 1.0 {
                            f64::NAN
                        } else {
                            x.atanh()
                        }
                    }
                    Exp => x.exp(),
                    Log => {
                        if x < 0.0 {
                            f64::NAN
                        } else {
                            x.ln()
                        }
                    }
                    Abs => x.abs(),
                    Sign => {
                        if x > 0.0 {
                            1.0
                        } else if x < 0.0 {
                            -1.0
                        } else {
                            0.0
                        }
                    }
                    Floor => x.floor(),
                    Ceiling => x.ceil(),
                    Round => x.round_ties_even(),
                    IntegerPart => x.trunc(),
                    FractionalPart => x.fract(),
                    Sqrt => x.sqrt(),
                    Erf => crate::stats::dist::erf(x),
                    Erfc => crate::stats::dist::erfc(x),
                    Gamma | Factorial => {
                        let z = if matches!(f, Factorial) { x + 1.0 } else { x };
                        if z <= 0.0 && z.fract() == 0.0 {
                            f64::NAN
                        } else {
                            crate::builtins::numtheory::gamma(z)
                        }
                    }
                }
            }
            C::Log2(b, x) => {
                let (b, x) = (b.eval(v), x.eval(v));
                if b <= 0.0 || x < 0.0 {
                    f64::NAN
                } else {
                    x.ln() / b.ln()
                }
            }
            C::ArcTan2(x, y) => y.eval(v).atan2(x.eval(v)),
            C::Max(t) => t.iter().map(|c| c.eval(v)).fold(f64::NEG_INFINITY, f64::max),
            C::Min(t) => t.iter().map(|c| c.eval(v)).fold(f64::INFINITY, f64::min),
            C::Mod(a, b) => {
                let (a, b) = (a.eval(v), b.eval(v));
                a - b * (a / b).floor()
            }
            C::Interp(d, k, x) => d.eval(x.eval(v), *k),
            C::If(c, a, b) => match c.eval(v) {
                Some(true) => a.eval(v),
                Some(false) => b.eval(v),
                None => f64::NAN,
            },
        }
    }
}

impl B {
    fn eval(&self, v: &[f64]) -> Option<bool> {
        match self {
            B::K(b) => Some(*b),
            B::Cmp(op, a, b) => {
                let (x, y) = (a.eval(v), b.eval(v));
                if x.is_nan() || y.is_nan() {
                    return None;
                }
                Some(match op {
                    Op::Lt => x < y,
                    Op::Le => x <= y,
                    Op::Gt => x > y,
                    Op::Ge => x >= y,
                    Op::Eq => x == y,
                    Op::Ne => x != y,
                })
            }
            B::And(t) => {
                for c in t {
                    if !c.eval(v)? {
                        return Some(false);
                    }
                }
                Some(true)
            }
            B::Or(t) => {
                for c in t {
                    if c.eval(v)? {
                        return Some(true);
                    }
                }
                Some(false)
            }
            B::Not(c) => c.eval(v).map(|b| !b),
        }
    }
}

/// A function of the plot variables: compiled when possible, otherwise the
/// expression is evaluated by the kernel with the variables replaced by numbers.
pub enum Fun {
    Compiled(C),
    Kernel(Expr, Vec<Rc<str>>),
}

impl Fun {
    /// `body` is held (unevaluated); `vars` are the plot variables.
    pub fn new(k: &mut Kernel, body: &Expr, vars: &[&str]) -> R<Fun> {
        if let Some(c) = compile(body, vars) {
            return Ok(Fun::Compiled(c));
        }
        // evaluate symbolically with fresh variables (so a value of x does not
        // interfere), then try again
        let fresh: Vec<String> = vars.iter().map(|v| format!("Plot${}", v.trim_start_matches("Plot$"))).collect();
        let renamed = crate::pattern::subst_with(body, &|s| vars.iter().position(|v| *v == s).map(|i| Expr::sym(&fresh[i])));
        let ev = k.eval_quiet(&renamed)?;
        let fr: Vec<&str> = fresh.iter().map(|s| s.as_str()).collect();
        if let Some(c) = compile(&ev, &fr) {
            return Ok(Fun::Compiled(c));
        }
        // a symbol whose value mentions the plot variable, as in
        // sol = Sin[x]; Plot[sol, {x, 0, 1}]: rename the variable in the value
        let ev2 = crate::pattern::subst_with(&ev, &|s| vars.iter().position(|v| *v == s).map(|i| Expr::sym(&fresh[i])));
        if ev2 != ev {
            if let Some(c) = compile(&ev2, &fr) {
                return Ok(Fun::Compiled(c));
            }
        }
        Ok(Fun::Kernel(body.clone(), vars.iter().map(|v| crate::expr::intern(v)).collect()))
    }

    pub fn eval(&self, k: &mut Kernel, x: &[f64]) -> R<f64> {
        match self {
            Fun::Compiled(c) => {
                let v = c.eval(x);
                Ok(if v.is_finite() { v } else { f64::NAN })
            }
            Fun::Kernel(body, vars) => {
                k.check_abort()?;
                let e = crate::pattern::subst_with(body, &|s| vars.iter().position(|v| **v == *s).map(|i| Expr::Real(x[i])));
                // the variables also get values while evaluating, as Block
                // does, for symbols whose values mention them
                let spec = Expr::list(vars.iter().zip(x).map(|(v, &xv)| Expr::call("Set", vec![Expr::Sym(v.clone()), Expr::Real(xv)])).collect());
                k.quiet += 1;
                let r = k.block(&spec, &Expr::call("N", vec![e]));
                k.quiet -= 1;
                let r = match r? {
                    Some(v) => v,
                    None => return Ok(f64::NAN),
                };
                Ok(real_value(&r))
            }
        }
    }
}

/// A plottable real number from a result (NaN if none).
pub fn real_value(e: &Expr) -> f64 {
    match e {
        Expr::Int(_) | Expr::Rat(_) | Expr::Real(_) => {
            let v = num::num_f64(e).unwrap_or(f64::NAN);
            if v.is_finite() {
                v
            } else {
                f64::NAN
            }
        }
        Expr::Complex(c) => {
            let (re, im) = (num::num_f64(&c.0).unwrap_or(f64::NAN), num::num_f64(&c.1).unwrap_or(f64::NAN));
            if im.abs() <= 1e-9 * re.abs().max(1e-300) {
                re
            } else {
                f64::NAN
            }
        }
        _ => f64::NAN,
    }
}
