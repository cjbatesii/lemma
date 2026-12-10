//! Control flow, assignment, scoping, logic, predicates, rules and
//! session functions.

use super::{argc, argr, c};
use crate::eval::{attr, Flow, Kernel, R};
use crate::expr::{order, Expr};
use crate::format;
use crate::num;
use dashu::base::BitTest;
use web_time::Instant;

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

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    let a = e.args();
    Some(match name {
        "CompoundExpression" => {
            let mut last = Expr::null();
            for x in a {
                last = tri!(k.eval(x));
            }
            Ok(Some(last))
        }
        "If" => {
            if !argr(k, e, 2, 4) {
                return Some(none());
            }
            if a[0].is_true() {
                Ok(Some(a[1].clone()))
            } else if a[0].is_false() {
                Ok(Some(if a.len() >= 3 { a[2].clone() } else { Expr::null() }))
            } else if a.len() == 4 {
                Ok(Some(a[3].clone()))
            } else {
                none()
            }
        }
        "Which" => {
            let mut i = 0;
            while i + 1 < a.len() {
                let t = tri!(k.eval(&a[i]));
                if t.is_true() {
                    return Some(Ok(Some(a[i + 1].clone())));
                }
                if !t.is_false() {
                    let mut rest = vec![t];
                    rest.extend(a[i + 1..].iter().cloned());
                    return Some(Ok(Some(c("Which", rest))));
                }
                i += 2;
            }
            Ok(Some(Expr::null()))
        }
        "Switch" => {
            let mut i = 1;
            while i + 1 < a.len() {
                if tri!(k.matches(&a[i], &a[0])) {
                    return Some(Ok(Some(a[i + 1].clone())));
                }
                i += 2;
            }
            Ok(Some(Expr::null()))
        }
        "Do" => loop_do(k, e),
        "While" => loop_while(k, e),
        "For" => loop_for(k, e),
        "Table" => table(k, e),
        "Sum" | "Product" => sum_product(k, name == "Sum", e),
        "Return" => Err(Flow::Return(a.first().cloned().unwrap_or_else(Expr::null))),
        "Break" if a.is_empty() => Err(Flow::Break),
        "Continue" if a.is_empty() => Err(Flow::Continue),
        "Throw" => {
            if !argr(k, e, 1, 2) {
                return Some(none());
            }
            Err(Flow::Throw(a[0].clone(), a.get(1).cloned()))
        }
        "Catch" => catch(k, e),
        "Module" | "Block" | "With" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            match name {
                "Module" => k.module(&a[0], &a[1]),
                "Block" => k.block(&a[0], &a[1]),
                _ => k.with(&a[0], &a[1]),
            }
        }
        "Set" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            tri!(k.assign(&a[0], a[1].clone(), false));
            Ok(Some(a[1].clone()))
        }
        "SetDelayed" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            match tri!(k.assign(&a[0], a[1].clone(), true)) {
                true => Ok(Some(Expr::null())),
                false => Ok(Some(Expr::sym("$Failed"))),
            }
        }
        "Unset" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            unset(k, &a[0]);
            Ok(Some(Expr::null()))
        }
        "Clear" | "ClearAll" => {
            for x in a {
                let n = match x {
                    Expr::Sym(s) => s.clone(),
                    Expr::Str(s) => crate::expr::intern(s),
                    _ => continue,
                };
                if k.attrs(&n) & attr::PROTECTED != 0 {
                    k.message(name, "wrsym", &format!("Symbol {} is Protected.", n));
                    continue;
                }
                if let Some(d) = k.defs.get_mut(&n) {
                    d.own = None;
                    d.down.clear();
                    d.sub.clear();
                    if name == "ClearAll" {
                        d.attrs = 0;
                    }
                }
            }
            Ok(Some(Expr::null()))
        }
        "Increment" | "Decrement" | "PreIncrement" | "PreDecrement" => incdec(k, name, e),
        "AddTo" | "SubtractFrom" | "TimesBy" | "DivideBy" => op_assign(k, name, e),
        "AppendTo" | "PrependTo" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            let cur = tri!(k.eval(&a[0]));
            if cur.is_atom() {
                k.message(name, "normal", "Nonatomic expression expected.");
                return Some(none());
            }
            let mut v = cur.args().to_vec();
            if name == "AppendTo" {
                v.push(a[1].clone());
            } else {
                v.insert(0, a[1].clone());
            }
            let new = cur.with_args(v);
            tri!(k.assign(&a[0], new.clone(), false));
            Ok(Some(new))
        }
        // Names[] lists every symbol with a definition or attributes (the
        // built-ins included); Names["pat"] keeps the names matching a pattern
        // where * is any characters and @ any lowercase ones
        "Names" if a.len() <= 1 => {
            let pat = match a.first() {
                None => None,
                Some(x) => match x.as_str() {
                    Some(p) => Some(p.chars().collect::<Vec<char>>()),
                    None => return Some(none()),
                },
            };
            fn matches(p: &[char], s: &[char]) -> bool {
                match p.first() {
                    None => s.is_empty(),
                    Some('*') => (0..=s.len()).any(|i| matches(&p[1..], &s[i..])),
                    Some('@') => (0..=s.len()).take_while(|i| *i == 0 || !s[i - 1].is_uppercase()).any(|i| matches(&p[1..], &s[i..])),
                    Some(c) => s.first() == Some(c) && matches(&p[1..], &s[1..]),
                }
            }
            let mut names: Vec<String> = k
                .defs
                .iter()
                .filter(|(_, d)| d.attrs != 0 || d.own.is_some() || !d.down.is_empty() || !d.sub.is_empty())
                .map(|(n, _)| n.to_string())
                .filter(|n| pat.as_ref().is_none_or(|p| matches(p, &n.chars().collect::<Vec<char>>())))
                .collect();
            names.sort();
            Ok(Some(Expr::list(names.iter().map(|n| Expr::string(n)).collect())))
        }
        "Attributes" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            match a[0].sym_name() {
                Some(s) => Ok(Some(attr_list(k.attrs(s)))),
                None => none(),
            }
        }
        "SetAttributes" | "ClearAttributes" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            let syms: Vec<Expr> = if a[0].is_list() { a[0].args().to_vec() } else { vec![a[0].clone()] };
            let names: Vec<Expr> = if a[1].is_list() { a[1].args().to_vec() } else { vec![a[1].clone()] };
            let mut bits = 0;
            for n in &names {
                match n.sym_name().and_then(|s| attr::NAMES.iter().find(|(x, _)| *x == s)) {
                    Some((_, b)) => bits |= b,
                    None => {
                        k.message(name, "unknownattr", &format!("{} is not a known attribute.", format::standard(n)));
                        return Some(none());
                    }
                }
            }
            for s in syms {
                if let Some(n) = s.sym_name() {
                    if k.attrs(n) & attr::PROTECTED != 0 && bits & attr::PROTECTED == 0 {
                        k.message(name, "wrsym", &format!("Symbol {} is Protected.", n));
                        continue;
                    }
                    let d = k.defs.entry(crate::expr::intern(n)).or_default();
                    if name == "SetAttributes" {
                        d.attrs |= bits;
                    } else {
                        d.attrs &= !bits;
                    }
                }
            }
            Ok(Some(Expr::null()))
        }
        "Protect" | "Unprotect" => {
            let mut changed = Vec::new();
            for x in a {
                if let Some(n) = x.sym_name() {
                    let d = k.defs.entry(crate::expr::intern(n)).or_default();
                    let was = d.attrs & attr::PROTECTED != 0;
                    if name == "Protect" {
                        d.attrs |= attr::PROTECTED;
                    } else {
                        d.attrs &= !attr::PROTECTED;
                    }
                    if was != (name == "Protect") {
                        changed.push(Expr::string(n));
                    }
                }
            }
            Ok(Some(Expr::list(changed)))
        }
        "Definition" => definition(k, e),
        "Hold" | "HoldForm" | "HoldComplete" | "HoldPattern" => none(),
        "ReleaseHold" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            let x = &a[0];
            if matches!(x.head_name(), Some("Hold") | Some("HoldForm") | Some("HoldComplete")) {
                Ok(Some(if x.args().len() == 1 { x.args()[0].clone() } else { c("Sequence", x.args().to_vec()) }))
            } else {
                Ok(Some(x.clone()))
            }
        }
        "Evaluate" | "Identity" if a.len() == 1 => Ok(Some(a[0].clone())),
        "Echo" if a.len() == 1 => {
            k.print(format!(">> {}", format::standard(&a[0])));
            Ok(Some(a[0].clone()))
        }
        "Print" => {
            let s: String = a.iter().map(format::output).collect();
            k.print(s);
            Ok(Some(Expr::null()))
        }
        "Quiet" => {
            if a.is_empty() || a.len() > 2 {
                return Some(none());
            }
            // messages are suppressed while the argument evaluates
            let v = k.eval_quiet(&a[0]);
            Ok(Some(tri!(v)))
        }
        "Timing" | "AbsoluteTiming" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            let t = Instant::now();
            let v = tri!(k.eval(&a[0]));
            Ok(Some(Expr::list(vec![Expr::Real(t.elapsed().as_secs_f64()), v])))
        }
        "Out" => {
            let n = match a.first() {
                None => k.line as i64 - 1,
                Some(x) => match x.as_i64() {
                    Some(i) if i < 0 => k.line as i64 + i,
                    Some(i) => i,
                    None => return Some(none()),
                },
            };
            Ok(k.outs.get(&(n.max(0) as usize)).cloned())
        }
        "And" | "Or" => {
            let short = name == "Or"; // value that decides the result
            let mut rest = Vec::new();
            for x in a {
                let v = tri!(k.eval(x));
                if (short && v.is_true()) || (!short && v.is_false()) {
                    return Some(Ok(Some(Expr::boolean(short))));
                }
                if !(v.is_true() || v.is_false()) {
                    rest.push(v);
                }
            }
            Ok(Some(match rest.len() {
                0 => Expr::boolean(!short),
                1 => rest.pop().unwrap(),
                _ => c(name, rest),
            }))
        }
        "Not" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            if a[0].is_true() {
                Ok(Some(Expr::fals()))
            } else if a[0].is_false() {
                Ok(Some(Expr::tru()))
            } else if a[0].has_head("Not") && a[0].args().len() == 1 {
                Ok(Some(a[0].args()[0].clone()))
            } else {
                none()
            }
        }
        "Xor" => {
            if a.iter().all(|x| x.is_true() || x.is_false()) {
                Ok(Some(Expr::boolean(a.iter().filter(|x| x.is_true()).count() % 2 == 1)))
            } else {
                none()
            }
        }
        "TrueQ" if a.len() == 1 => Ok(Some(Expr::boolean(a[0].is_true()))),
        "Boole" if a.len() == 1 => {
            if a[0].is_true() {
                Ok(Some(Expr::int(1)))
            } else if a[0].is_false() {
                Ok(Some(Expr::int(0)))
            } else {
                none()
            }
        }
        "SameQ" => Ok(Some(Expr::boolean(a.windows(2).all(|w| w[0] == w[1])))),
        "UnsameQ" => {
            let mut distinct = true;
            for i in 0..a.len() {
                for j in i + 1..a.len() {
                    if a[i] == a[j] {
                        distinct = false;
                    }
                }
            }
            Ok(Some(Expr::boolean(distinct)))
        }
        "IntegerQ" if a.len() == 1 => Ok(Some(Expr::boolean(matches!(a[0], Expr::Int(_))))),
        "NumberQ" if a.len() == 1 => Ok(Some(Expr::boolean(a[0].is_number()))),
        "StringQ" if a.len() == 1 => Ok(Some(Expr::boolean(matches!(a[0], Expr::Str(_))))),
        "AtomQ" if a.len() == 1 => Ok(Some(Expr::boolean(a[0].is_atom()))),
        "ListQ" if a.len() == 1 => Ok(Some(Expr::boolean(a[0].is_list()))),
        "EvenQ" | "OddQ" if a.len() == 1 => {
            let r = match &a[0] {
                Expr::Int(i) => {
                    let even = (i % num::ib(2)) == num::ib(0);
                    if name == "EvenQ" {
                        even
                    } else {
                        !even
                    }
                }
                _ => false,
            };
            Ok(Some(Expr::boolean(r)))
        }
        "VectorQ" if a.len() == 1 => Ok(Some(Expr::boolean(a[0].is_list() && a[0].args().iter().all(|x| !x.is_list())))),
        "MatrixQ" if a.len() == 1 => {
            let m = &a[0];
            let ok = m.is_list()
                && !m.args().is_empty()
                && m.args().iter().all(|r| {
                    r.is_list() && r.args().len() == m.args()[0].args().len() && r.args().iter().all(|x| !x.is_list())
                });
            Ok(Some(Expr::boolean(ok)))
        }
        "OrderedQ" if a.len() == 1 => {
            let v = a[0].args();
            Ok(Some(Expr::boolean(v.windows(2).all(|w| order(&w[0], &w[1]) != std::cmp::Ordering::Greater))))
        }
        "MatchQ" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            k.matches(&a[1], &a[0]).map(|b| Some(Expr::boolean(b)))
        }
        "Replace" if a.len() == 3 => {
            // Replace[expr, rules, levelspec]: n, {n}, {m, n}, Infinity or All
            let lv = |x: &Expr| -> Option<usize> { if x.is_sym("Infinity") { Some(usize::MAX) } else { x.as_i64().filter(|&v| v >= 0).map(|v| v as usize) } };
            let (lo, hi) = if a[2].is_sym("All") {
                (0, usize::MAX)
            } else if let Some(n) = lv(&a[2]) {
                (1, n)
            } else if a[2].is_list() && a[2].args().len() == 1 {
                match lv(&a[2].args()[0]) { Some(n) => (n, n), None => return Some(none()) }
            } else if a[2].is_list() && a[2].args().len() == 2 {
                match (lv(&a[2].args()[0]), lv(&a[2].args()[1])) { (Some(m), Some(n)) => (m, n), _ => return Some(none()) }
            } else {
                return Some(none());
            };
            let rules = match rule_list(k, name, &a[1]) {
                Some(r) => r,
                None => return Some(none()),
            };
            fn rep(k: &mut Kernel, e: &Expr, depth: usize, lo: usize, hi: usize, rules: &[Expr]) -> R<Expr> {
                let inner = if depth < hi && !e.is_atom() {
                    let mut v = Vec::with_capacity(e.args().len());
                    for x in e.args() {
                        v.push(rep(k, x, depth + 1, lo, hi, rules)?);
                    }
                    e.with_args(v)
                } else {
                    e.clone()
                };
                if depth >= lo && depth <= hi {
                    return replace_top(k, &inner, rules);
                }
                Ok(inner)
            }
            rep(k, &a[0], 0, lo, hi, &rules).map(Some)
        }
        "ReplaceAll" | "Replace" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            // a list of rule lists gives one result per list
            if a[1].is_list() && !a[1].args().is_empty() && a[1].args().iter().all(|r| r.is_list()) {
                let mut out = Vec::new();
                for rl in a[1].args() {
                    let rs = match rule_list(k, name, rl) {
                        Some(r) => r,
                        None => return Some(none()),
                    };
                    out.push(if name == "ReplaceAll" { tri!(k.replace_all(&a[0], &rs)).0 } else { tri!(replace_top(k, &a[0], &rs)) });
                }
                return Some(Ok(Some(Expr::list(out))));
            }
            let rules = match rule_list(k, name, &a[1]) {
                Some(r) => r,
                None => return Some(none()),
            };
            if name == "ReplaceAll" {
                k.replace_all(&a[0], &rules).map(|v| Some(v.0))
            } else {
                replace_top(k, &a[0], &rules).map(Some)
            }
        }
        "ReplaceRepeated" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            let rules = match rule_list(k, name, &a[1]) {
                Some(r) => r,
                None => return Some(none()),
            };
            let mut cur = a[0].clone();
            for _ in 0..65536 {
                let (v, changed) = tri!(k.replace_all(&cur, &rules));
                if !changed {
                    return Some(Ok(Some(cur)));
                }
                let v = tri!(k.eval(&v));
                if v == cur {
                    return Some(Ok(Some(cur)));
                }
                cur = v;
            }
            k.message("ReplaceRepeated", "rrlim", "Exiting after 65536 iterations.");
            Ok(Some(cur))
        }
        "Head" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            Ok(Some(a[0].head()))
        }
        "RandomInteger" => random_integer(k, e),
        "RandomReal" => random_real(k, e),
        "RandomSample" | "RandomChoice" => {
            // RandomSample[list]: a shuffle; RandomSample[list, n]: n distinct
            // elements; RandomChoice[list] or [list, n]: drawn with replacement
            if !argr(k, e, 1, 2) {
                return Some(none());
            }
            if name == "RandomChoice" && a[0].has_head("Rule") {
                // RandomChoice[weights -> list, n]: drawn in proportion to the weights
                let (w, v) = (&a[0].args()[0], &a[0].args()[1]);
                let ws: Option<Vec<f64>> = w.args().iter().map(crate::num::num_f64).collect();
                let ws = match ws {
                    Some(ws) if w.is_list() && v.is_list() && ws.len() == v.args().len() && !ws.is_empty()
                        && ws.iter().all(|&x| x >= 0.0 && x.is_finite()) && ws.iter().sum::<f64>() > 0.0 => ws,
                    _ => return Some(none()),
                };
                let total: f64 = ws.iter().sum();
                let v = v.args().to_vec();
                let mut pick = |k: &mut Kernel| {
                    let u = (k.random_u64() >> 11) as f64 / (1u64 << 53) as f64 * total;
                    let mut acc = 0.0;
                    for (i, wi) in ws.iter().enumerate() {
                        acc += wi;
                        if u < acc {
                            return v[i].clone();
                        }
                    }
                    v[ws.iter().rposition(|&x| x > 0.0).unwrap()].clone()
                };
                return Some(Ok(match a.get(1) {
                    None => Some(pick(k)),
                    Some(spec) => random_array(k, name, spec, &mut pick),
                }));
            }
            if !a[0].is_list() {
                return Some(none());
            }
            let v = a[0].args();
            let below = |k: &mut Kernel, m: usize| ((k.random_u64() >> 11) as f64 / (1u64 << 53) as f64 * m as f64) as usize % m.max(1);
            if name == "RandomChoice" && a.get(1).is_some_and(|d| d.is_list()) && !v.is_empty() {
                let v = v.to_vec();
                return Some(Ok(random_array(k, name, &a[1], &mut |k| v[below(k, v.len())].clone())));
            }
            let n = match a.get(1).map(|n| n.as_i64()) {
                None => None,
                Some(Some(n)) if n >= 0 => Some(n as usize),
                _ => return Some(none()),
            };
            if name == "RandomChoice" {
                if v.is_empty() {
                    return Some(none());
                }
                if n.is_some_and(|n| super::too_many(k, name, &[n as i64])) {
                    return Some(none());
                }
                return Some(Ok(Some(match n {
                    None => v[below(k, v.len())].clone(),
                    Some(n) => Expr::list((0..n).map(|_| v[below(k, v.len())].clone()).collect()),
                })));
            }
            // Fisher-Yates
            let take = n.unwrap_or(v.len()).min(v.len());
            let mut w = v.to_vec();
            for i in 0..take {
                let j = i + below(k, w.len() - i);
                w.swap(i, j);
            }
            w.truncate(take);
            Ok(Some(Expr::list(w)))
        }
        "SeedRandom" => {
            let s = a.first().and_then(|x| x.as_i64()).unwrap_or(0);
            k.rng = (s as u64) ^ 0x9E37_79B9_7F4A_7C15;
            if k.rng == 0 {
                k.rng = 1;
            }
            Ok(Some(Expr::null()))
        }
        _ => return None,
    })
}

fn attr_list(bits: u32) -> Expr {
    let mut v: Vec<Expr> = Vec::new();
    for (n, b) in attr::NAMES {
        // HoldAll covers HoldFirst and HoldRest; list only HoldAll
        if (*b == attr::HOLD_FIRST || *b == attr::HOLD_REST) && bits & attr::HOLD_ALL == attr::HOLD_ALL {
            continue;
        }
        if bits & b == *b {
            v.push(Expr::sym(n));
        }
    }
    Expr::list(v)
}

fn unset(k: &mut Kernel, lhs: &Expr) {
    match lhs {
        Expr::Sym(s) => {
            if let Some(d) = k.defs.get_mut(s) {
                d.own = None;
            }
        }
        Expr::Fn(n) => {
            if let Some(s) = n.head.sym_name() {
                let s = crate::expr::intern(s);
                // compare against the stored lhs with evaluated arguments
                let mut args = Vec::new();
                for x in &n.args {
                    args.push(k.eval(x).unwrap_or_else(|_| x.clone()));
                }
                let target = Expr::new(n.head.clone(), args);
                if let Some(d) = k.defs.get_mut(&s) {
                    d.down.retain(|r| r.lhs != target && r.lhs != *lhs);
                }
            }
        }
        _ => {}
    }
}

fn incdec(k: &mut Kernel, name: &str, e: &Expr) -> R<Option<Expr>> {
    if !argc(k, e, 1) {
        return Ok(None);
    }
    let var = &e.args()[0];
    let old = k.eval(var)?;
    if old == *var {
        k.message(name, "rvalue", &format!("{} is not a variable with a value, so its value cannot be changed.", format::standard(var)));
        return Ok(None);
    }
    let delta = if name.contains("Inc") { Expr::int(1) } else { Expr::int(-1) };
    let new = k.eval(&c("Plus", vec![old.clone(), delta]))?;
    k.assign(var, new.clone(), false)?;
    Ok(Some(if name.starts_with("Pre") { new } else { old }))
}

fn op_assign(k: &mut Kernel, name: &str, e: &Expr) -> R<Option<Expr>> {
    if !argc(k, e, 2) {
        return Ok(None);
    }
    let var = &e.args()[0];
    let d = &e.args()[1];
    let old = k.eval(var)?;
    if old == *var {
        k.message(name, "rvalue", &format!("{} is not a variable with a value, so its value cannot be changed.", format::standard(var)));
        return Ok(None);
    }
    let expr = match name {
        "AddTo" => c("Plus", vec![old, d.clone()]),
        "SubtractFrom" => c("Plus", vec![old, c("Times", vec![Expr::int(-1), d.clone()])]),
        "TimesBy" => c("Times", vec![old, d.clone()]),
        _ => c("Times", vec![old, c("Power", vec![d.clone(), Expr::int(-1)])]),
    };
    let new = k.eval(&expr)?;
    k.assign(var, new.clone(), false)?;
    Ok(Some(new))
}

/// Evaluate a loop body; false means Break was hit.
fn body_loop(k: &mut Kernel, body: &Expr) -> R<bool> {
    match k.eval(body) {
        Ok(_) | Err(Flow::Continue) => Ok(true),
        Err(Flow::Break) => Ok(false),
        Err(f) => Err(f),
    }
}

fn loop_do(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    if !argr(k, e, 2, usize::MAX) {
        return Ok(None);
    }
    let a = e.args();
    let body = a[0].clone();
    nested(k, "Do", &a[1..], &mut |k| body_loop(k, &body))?;
    Ok(Some(Expr::null()))
}

/// Run `f` for every combination of nested iterators. False = stopped early.
fn nested(k: &mut Kernel, who: &str, specs: &[Expr], f: &mut dyn FnMut(&mut Kernel) -> R<bool>) -> R<bool> {
    if specs.is_empty() {
        return f(k);
    }
    let rest = &specs[1..];
    let mut cont = true;
    let ok = k.iterate(who, &specs[0], i64::MAX, &mut |k| {
        cont = nested(k, who, rest, f)?;
        Ok(cont)
    })?;
    Ok(ok && cont)
}

fn loop_while(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    if !argr(k, e, 1, 2) {
        return Ok(None);
    }
    let a = e.args();
    loop {
        k.check_abort()?;
        if !k.eval(&a[0])?.is_true() {
            break;
        }
        if a.len() == 2 && !body_loop(k, &a[1])? {
            break;
        }
    }
    Ok(Some(Expr::null()))
}

fn loop_for(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    if !argr(k, e, 3, 4) {
        return Ok(None);
    }
    let a = e.args();
    k.eval(&a[0])?;
    loop {
        k.check_abort()?;
        if !k.eval(&a[1])?.is_true() {
            break;
        }
        if a.len() == 4 && !body_loop(k, &a[3])? {
            break;
        }
        k.eval(&a[2])?;
    }
    Ok(Some(Expr::null()))
}

fn table(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    if !argr(k, e, 1, usize::MAX) {
        return Ok(None);
    }
    let a = e.args();
    if a.len() == 1 {
        return Ok(Some(a[0].clone()));
    }
    let mut left = super::MAX_ELEMENTS;
    table_rec(k, &a[0], &a[1..], &mut left)
}

/// `left` is how many more elements the whole table may hold: each level
/// refuses an iterator longer than that before building anything.
fn table_rec(k: &mut Kernel, body: &Expr, specs: &[Expr], left: &mut i64) -> R<Option<Expr>> {
    let mut out = Vec::new();
    let mut bad = false;
    let max = *left;
    let ok = k.iterate("Table", &specs[0], max, &mut |k| {
        if specs.len() == 1 {
            *left -= 1;
            out.push(k.eval(body)?);
        } else {
            match table_rec(k, body, &specs[1..], left)? {
                Some(v) => out.push(v),
                None => {
                    bad = true;
                    return Ok(false);
                }
            }
        }
        Ok(true)
    })?;
    if !ok || bad {
        return Ok(None);
    }
    Ok(Some(Expr::list(out)))
}

fn sum_product(k: &mut Kernel, sum: bool, e: &Expr) -> R<Option<Expr>> {
    if !argr(k, e, 2, usize::MAX) {
        return Ok(None);
    }
    let a = e.args();
    // symbolic or infinite bounds: closed forms
    if sum && a.len() == 2 && a[1].is_list() && matches!(a[1].args().len(), 2 | 3) {
        let mut symbolic = false;
        let mut bounds = Vec::new();
        for b in &a[1].args()[1..] {
            let v = k.eval(b)?;
            if !v.is_number() && !v.is_list() {
                symbolic = true;
            }
            bounds.push(v);
        }
        if symbolic {
            return crate::algebra::sum::symbolic_sum(k, &a[0], &a[1]);
        }
        // a huge numeric range (Sum[i, {i, 10^30}]): the closed form when there is one,
        // rather than a loop that would never finish
        let (lo, hi) = if bounds.len() == 1 { (Some(1.0), crate::num::num_f64(&bounds[0])) } else { (crate::num::num_f64(&bounds[0]), crate::num::num_f64(&bounds[1])) };
        if let (Some(lo), Some(hi)) = (lo, hi) {
            if hi - lo > 1e6 {
                if let Some(v) = crate::algebra::sum::symbolic_sum(k, &a[0], &a[1])? {
                    if !v.has_head("Sum") {
                        return Ok(Some(v));
                    }
                }
            }
        }
    }
    // more terms than could ever be added one at a time (it would take years)
    if a[1..].iter().any(|spec| spec.is_list() && iterator_length(k, spec).is_some_and(|n| n > 1e15)) {
        let who = if sum { "Sum" } else { "Product" };
        k.message(who, "toolong", "There are too many terms to work out one at a time, and no closed form was found.");
        return Ok(None);
    }
    let h = if sum { "Plus" } else { "Times" };
    let mut terms = Vec::new();
    let body = a[0].clone();
    let ok = nested(k, if sum { "Sum" } else { "Product" }, &a[1..], &mut |k| {
        terms.push(k.eval(&body)?);
        // keep memory bounded on long numeric sums
        if terms.len() >= 4096 {
            let v = k.eval(&c(h, std::mem::take(&mut terms)))?;
            terms.push(v);
        }
        Ok(true)
    })?;
    if !ok {
        // symbolic sums arrive in a later round
        return Ok(None);
    }
    Ok(Some(c(h, terms)))
}

/// The number of steps of a numeric iterator {i, n}, {i, a, b} or {i, a, b, d},
/// without running it (None when the bounds are not plain numbers).
fn iterator_length(k: &mut Kernel, spec: &Expr) -> Option<f64> {
    let s = spec.args();
    let num = |k: &mut Kernel, e: &Expr| -> Option<f64> { k.eval_quiet(e).ok().and_then(|v| crate::num::num_f64(&v)) };
    let (lo, hi, d) = match s.len() {
        2 => (1.0, num(k, &s[1])?, 1.0),
        3 => (num(k, &s[1])?, num(k, &s[2])?, 1.0),
        4 => (num(k, &s[1])?, num(k, &s[2])?, num(k, &s[3])?),
        _ => return None,
    };
    if d == 0.0 {
        return None;
    }
    Some(((hi - lo) / d).floor() + 1.0)
}

fn catch(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    if !argr(k, e, 1, 2) {
        return Ok(None);
    }
    let a = e.args();
    match k.eval(&a[0]) {
        Ok(v) => Ok(Some(v)),
        Err(Flow::Throw(v, tag)) => {
            if a.len() == 1 {
                if tag.is_none() {
                    return Ok(Some(v));
                }
                return Err(Flow::Throw(v, tag));
            }
            let t = tag.unwrap_or_else(Expr::null);
            if k.matches(&a[1], &t)? {
                Ok(Some(v))
            } else {
                Err(Flow::Throw(v, Some(t)))
            }
        }
        Err(f) => Err(f),
    }
}

fn rule_list(k: &mut Kernel, who: &str, r: &Expr) -> Option<Vec<Expr>> {
    let is_rule = |x: &Expr| (x.has_head("Rule") || x.has_head("RuleDelayed")) && x.args().len() == 2;
    if is_rule(r) {
        return Some(vec![r.clone()]);
    }
    if r.is_list() && r.args().iter().all(is_rule) {
        return Some(r.args().to_vec());
    }
    k.message(who, "reps", &format!("{} is not a valid list of replacement rules.", format::standard(r)));
    None
}

fn replace_top(k: &mut Kernel, e: &Expr, rules: &[Expr]) -> R<Expr> {
    for r in rules {
        if let Some(v) = k.apply_rule(r, e)? {
            return Ok(v);
        }
    }
    Ok(e.clone())
}

fn definition(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let s = match e.args().first().and_then(|x| x.sym_name()) {
        Some(s) => s.to_string(),
        None => return Ok(None),
    };
    let mut lines = Vec::new();
    if let Some(d) = k.defs.get(s.as_str()) {
        let a = d.attrs & !attr::TEMPORARY;
        if a != 0 {
            lines.push(format!("Attributes[{}] = {}", s, format::standard(&attr_list(a))));
        }
        if let Some((v, delayed)) = &d.own {
            lines.push(format!("{} {} {}", s, if *delayed { ":=" } else { "=" }, format::input_form(v)));
        }
        for r in d.down.iter().chain(d.sub.iter()) {
            lines.push(format!("{} {} {}", format::input_form(&r.lhs), if r.delayed { ":=" } else { "=" }, format::rhs_text(&r.rhs)));
        }
    }
    if lines.is_empty() {
        lines.push("Null".into());
    }
    k.print(lines.join("\n\n"));
    Ok(Some(Expr::null()))
}

fn random_range(k: &mut Kernel, lo: &num::IBig, hi: &num::IBig) -> num::IBig {
    let span = hi - lo + num::ib(1);
    if span <= num::ib(0) {
        return lo.clone();
    }
    // build a random number with 64 more bits than the span, then reduce
    let mut r = num::ib(0);
    let bits = span.bit_len() + 64;
    let mut have = 0;
    while have < bits {
        r = (r << 64) + num::IBig::from(k.random_u64());
        have += 64;
    }
    lo + (r % span)
}

fn random_integer(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    let (lo, hi) = match a.first() {
        None => (num::ib(0), num::ib(1)),
        Some(Expr::Int(n)) => (num::ib(0), n.clone()),
        Some(x) if x.is_list() && x.args().len() == 2 => match (&x.args()[0], &x.args()[1]) {
            (Expr::Int(l), Expr::Int(h)) => (l.clone(), h.clone()),
            _ => return Ok(None),
        },
        _ => return Ok(None),
    };
    match a.get(1) {
        None => Ok(Some(Expr::Int(random_range(k, &lo, &hi)))),
        Some(spec) => Ok(random_array(k, "RandomInteger", spec, &mut |k| Expr::Int(random_range(k, &lo, &hi)))),
    }
}

/// n values, or a nested array of the given dimensions, each from `one`.
pub(crate) fn random_array(k: &mut Kernel, who: &str, spec: &Expr, one: &mut dyn FnMut(&mut Kernel) -> Expr) -> Option<Expr> {
    let dims: Vec<i64> = if let Some(n) = spec.as_i64() {
        vec![n]
    } else if spec.is_list() && !spec.args().is_empty() {
        spec.args().iter().map(|d| d.as_i64()).collect::<Option<Vec<_>>>()?
    } else {
        return None;
    };
    if dims.iter().any(|&d| d < 0) || super::too_many(k, who, &dims) {
        return None;
    }
    fn build(k: &mut Kernel, dims: &[i64], one: &mut dyn FnMut(&mut Kernel) -> Expr) -> Expr {
        Expr::list((0..dims[0]).map(|_| if dims.len() == 1 { one(k) } else { build(k, &dims[1..], one) }).collect())
    }
    Some(build(k, &dims, one))
}

fn random_real(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    let (lo, hi) = match a.first() {
        None => (0.0, 1.0),
        Some(x) if x.is_number() => (0.0, num::num_f64(x).unwrap()),
        Some(x) if x.is_list() && x.args().len() == 2 => match (num::num_f64(&x.args()[0]), num::num_f64(&x.args()[1])) {
            (Some(l), Some(h)) => (l, h),
            _ => return Ok(None),
        },
        _ => return Ok(None),
    };
    let one = |k: &mut Kernel| Expr::Real(lo + (hi - lo) * ((k.random_u64() >> 11) as f64 / (1u64 << 53) as f64));
    match a.get(1) {
        None => Ok(Some(one(k))),
        Some(spec) => Ok(random_array(k, "RandomReal", spec, &mut |k| one(k))),
    }
}
