//! Programming support: code files and packages (Get, Needs, BeginPackage),
//! usage messages and Information, options for your own functions,
//! Reap and Sow, Trace, Exit, and Manipulate.

use super::{argr, c};
use crate::eval::{Flow, Kernel, Output, R};
use crate::expr::{intern, Expr};
use crate::format;
use crate::parse;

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

pub const NAMES: &[&str] = &[
    "Get", "Needs", "BeginPackage", "EndPackage", "Begin", "End", "Context", "$Context", "$Packages",
    "Information", "MessageName", "Message", "Options", "SetOptions", "OptionValue", "OptionsPattern", "Reap",
    "Sow", "Trace", "Exit", "Quit", "Manipulate", "Repeated", "RepeatedNull", "$ScriptCommandLine", "Pick",
];

/// Starting values of the session variables these functions keep up to date.
pub fn init(k: &mut Kernel) {
    set_var(k, "$Context", Expr::Str("Global`".into()));
    set_var(k, "$Packages", Expr::list(vec![]));
    set_var(k, "$ScriptCommandLine", Expr::list(vec![]));
}

fn set_var(k: &mut Kernel, name: &str, v: Expr) {
    k.defs.entry(intern(name)).or_default().own = Some((v, false));
}

fn string_arg(e: &Expr) -> Option<String> {
    match e {
        Expr::Str(s) => Some(s.to_string()),
        Expr::Sym(s) => Some(s.to_string()),
        _ => None,
    }
}

/// The text of a code file: the in-memory files (web), the notebook's folder,
/// then the working directory, trying .wl and .m when no extension is given.
fn read_code(k: &Kernel, name: &str) -> Option<(String, String)> {
    let mut names = vec![name.to_string()];
    if std::path::Path::new(name).extension().is_none() {
        names.push(format!("{}.wl", name));
        names.push(format!("{}.m", name));
    }
    for n in &names {
        if let Some(b) = crate::vfs::get(n) {
            return Some((n.clone(), String::from_utf8_lossy(&b).into_owned()));
        }
        for p in [k.resolve_path(n), std::path::PathBuf::from(n)] {
            if let Ok(t) = std::fs::read_to_string(&p) {
                return Some((n.clone(), t));
            }
        }
    }
    None
}

/// Evaluate a file of code statement by statement; messages name the file and
/// line. Returns the value of the last statement.
pub fn run_code(k: &mut Kernel, file: &str, text: &str) -> R<Expr> {
    let saved = k.location.take();
    let mut last = Expr::null();
    let mut result = Ok(());
    'outer: for (line, stmt) in parse::statements(text) {
        k.location = Some((file.to_string(), line));
        match parse::parse_program(&stmt) {
            Ok(exprs) => {
                for e in exprs {
                    match k.eval(&e) {
                        Ok(v) => last = v,
                        Err(f) => {
                            result = Err(f);
                            break 'outer;
                        }
                    }
                }
            }
            Err(err) => {
                let near: String = stmt.get(err.pos.min(stmt.len())..).unwrap_or("").chars().take(20).collect();
                let near = near.lines().next().unwrap_or("").to_string();
                k.message("Syntax", "sntx", &format!("{} in or before \"{}\".", err.msg, near));
                last = Expr::sym("$Failed");
                if k.script {
                    // a script that cannot be read through fails
                    k.exit_code.get_or_insert(1);
                }
                break;
            }
        }
    }
    k.location = saved;
    result.map(|_| last)
}

fn opt_key(e: &Expr) -> Option<String> {
    match e {
        Expr::Sym(s) => Some(s.to_string()),
        Expr::Str(s) => Some(s.to_string()),
        _ => None,
    }
}

/// The value of option `name` in a list of rules.
fn find_option(rules: &[Expr], name: &str) -> Option<Expr> {
    rules.iter().find(|r| r.args().len() == 2 && opt_key(&r.args()[0]).as_deref() == Some(name)).map(|r| r.args()[1].clone())
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    let a = e.args();
    Some(match name {
        "Get" => {
            if !argr(k, e, 1, 1) {
                return Some(none());
            }
            let n = match string_arg(&a[0]) {
                Some(n) => n,
                None => return Some(none()),
            };
            match read_code(k, &n) {
                Some((file, text)) => Ok(Some(tri!(run_code(k, &file, &text)))),
                None => {
                    k.message("Get", "noopen", &format!("Cannot open {}.", n));
                    Ok(Some(Expr::sym("$Failed")))
                }
            }
        }
        "Needs" => {
            if !argr(k, e, 1, 2) {
                return Some(none());
            }
            let ctx = match string_arg(&a[0]) {
                Some(n) => n,
                None => return Some(none()),
            };
            if k.packages.contains(&ctx) {
                return Some(Ok(Some(Expr::null())));
            }
            // "Stats`Tools`" lives in Stats/Tools.wl unless a file is named
            let file = match a.get(1).and_then(string_arg) {
                Some(f) => f,
                None => ctx.trim_end_matches('`').replace('`', "/"),
            };
            match read_code(k, &file) {
                Some((f, text)) => {
                    let r = tri!(run_code(k, &f, &text));
                    if !k.packages.contains(&ctx) {
                        k.packages.push(ctx);
                    }
                    publish_packages(k);
                    Ok(Some(if r.is_sym("$Failed") { r } else { Expr::null() }))
                }
                None => {
                    k.message("Needs", "nocont", &format!("Cannot find {} (looked for {}.wl).", ctx, file));
                    Ok(Some(Expr::sym("$Failed")))
                }
            }
        }
        "BeginPackage" | "Begin" => {
            if !argr(k, e, 1, 2) {
                return Some(none());
            }
            let ctx = match string_arg(&a[0]) {
                Some(n) => n,
                None => return Some(none()),
            };
            if name == "BeginPackage" {
                if let Some(needs) = a.get(1) {
                    let list = if needs.is_list() { needs.args().to_vec() } else { vec![needs.clone()] };
                    for n in list {
                        tri!(k.eval(&c("Needs", vec![n])));
                    }
                }
                if !k.packages.contains(&ctx) {
                    k.packages.push(ctx.clone());
                }
                publish_packages(k);
            }
            k.contexts.push(ctx.clone());
            set_var(k, "$Context", Expr::Str(ctx.as_str().into()));
            Ok(Some(if name == "Begin" { Expr::Str(ctx.as_str().into()) } else { Expr::null() }))
        }
        "EndPackage" | "End" => {
            let ctx = k.contexts.pop();
            let cur = k.contexts.last().cloned().unwrap_or_else(|| "Global`".into());
            set_var(k, "$Context", Expr::Str(cur.as_str().into()));
            Ok(Some(match (name, ctx) {
                ("End", Some(c)) => Expr::Str(c.as_str().into()),
                _ => Expr::null(),
            }))
        }
        "Context" => match a.first() {
            None => Ok(k.defs.get("$Context").and_then(|d| d.own.clone()).map(|(v, _)| v)),
            Some(Expr::Sym(s)) | Some(Expr::Str(s)) => {
                let builtin = k.attrs(s) & crate::eval::attr::PROTECTED != 0;
                Ok(Some(Expr::Str(if builtin { "System`" } else { "Global`" }.into())))
            }
            _ => none(),
        },
        "Information" => {
            let s = match a.first().and_then(string_arg) {
                Some(s) => s,
                None => return Some(none()),
            };
            information(k, &s);
            Ok(Some(Expr::null()))
        }
        "MessageName" => {
            if a.len() != 2 {
                return Some(none());
            }
            let (s, tag) = match (opt_key(&a[0]), opt_key(&a[1])) {
                (Some(s), Some(t)) => (intern(&s), intern(&t)),
                _ => return Some(none()),
            };
            Ok(k.msgs.get(&(s, tag)).cloned())
        }
        "Message" => {
            let mn = match a.first() {
                Some(m) if m.has_head("MessageName") && m.args().len() == 2 => m.clone(),
                _ => return Some(none()),
            };
            let (s, tag) = match (opt_key(&mn.args()[0]), opt_key(&mn.args()[1])) {
                (Some(s), Some(t)) => (s, t),
                _ => return Some(none()),
            };
            let mut args = Vec::new();
            for x in &a[1..] {
                args.push(tri!(k.eval(x)));
            }
            let text = match k.msgs.get(&(intern(&s), intern(&tag))) {
                Some(Expr::Str(t)) => {
                    // `1`, `2`, ... are the message's arguments
                    let mut t = t.to_string();
                    for (i, v) in args.iter().enumerate() {
                        t = t.replace(&format!("`{}`", i + 1), &format::output(v));
                    }
                    t
                }
                _ => {
                    let shown: Vec<String> = args.iter().map(format::output).collect();
                    format!("-- Message text not found --{}", if shown.is_empty() { String::new() } else { format!(" ({})", shown.join(", ")) })
                }
            };
            k.message(&s, &tag, &text);
            Ok(Some(Expr::null()))
        }
        "Options" => {
            let s = match a.first() {
                Some(Expr::Sym(s)) => s.clone(),
                _ => return Some(none()),
            };
            let all = k.opts.get(&s).cloned().unwrap_or_default();
            match a.get(1) {
                None => Ok(Some(Expr::list(all))),
                Some(n) => {
                    let names: Vec<String> = if n.is_list() { n.args().iter().filter_map(opt_key).collect() } else { opt_key(n).into_iter().collect() };
                    Ok(Some(Expr::list(all.into_iter().filter(|r| opt_key(&r.args()[0]).is_some_and(|k| names.contains(&k))).collect())))
                }
            }
        }
        "SetOptions" => {
            let s = match a.first() {
                Some(Expr::Sym(s)) => s.clone(),
                _ => return Some(none()),
            };
            let mut cur = k.opts.get(&s).cloned().unwrap_or_default();
            for r in &a[1..] {
                let rules = if r.is_list() { r.args().to_vec() } else { vec![r.clone()] };
                for r in rules {
                    let key = match r.args().first().and_then(opt_key) {
                        Some(x) if r.args().len() == 2 => x,
                        _ => continue,
                    };
                    match cur.iter().position(|o| opt_key(&o.args()[0]).as_deref() == Some(key.as_str())) {
                        Some(i) => cur[i] = r.clone(),
                        None => {
                            k.message("SetOptions", "optnf", &format!("{} is not a known option for {}.", key, s));
                        }
                    }
                }
            }
            k.opts.insert(s, cur.clone());
            Ok(Some(Expr::list(cur)))
        }
        "OptionValue" => {
            // OptionValue[f, {given options}, name] (made by definitions with
            // OptionsPattern[]) or OptionValue[f, name]
            let (f, given, n) = match a.len() {
                3 => (a[0].clone(), a[1].args().to_vec(), a[2].clone()),
                2 if matches!(a[0], Expr::Sym(_)) => (a[0].clone(), vec![], a[1].clone()),
                _ => return Some(none()),
            };
            let fname = match &f {
                Expr::Sym(s) => s.clone(),
                _ => return Some(none()),
            };
            let defaults = k.opts.get(&fname).cloned().unwrap_or_default();
            let one = |k: &mut Kernel, n: &Expr| -> Expr {
                let key = match opt_key(n) {
                    Some(x) => x,
                    None => return c("OptionValue", vec![n.clone()]),
                };
                if let Some(v) = find_option(&given, &key).or_else(|| find_option(&defaults, &key)) {
                    return v;
                }
                k.message("OptionValue", "optnf", &format!("Option name {} not found in defaults for {}.", key, fname));
                n.clone()
            };
            if n.is_list() {
                let v: Vec<Expr> = n.args().iter().map(|x| one(k, x)).collect();
                Ok(Some(Expr::list(v)))
            } else {
                Ok(Some(one(k, &n)))
            }
        }
        "Sow" => {
            if !argr(k, e, 1, 2) {
                return Some(none());
            }
            let tags = match a.get(1) {
                None => vec![Expr::sym("None")],
                Some(t) if t.is_list() => t.args().to_vec(),
                Some(t) => vec![t.clone()],
            };
            if let Some(top) = k.sown.last_mut() {
                for t in tags {
                    top.push((t, a[0].clone()));
                }
            }
            Ok(Some(a[0].clone()))
        }
        "Reap" => {
            if !argr(k, e, 1, 3) {
                return Some(none());
            }
            k.sown.push(Vec::new());
            let r = k.eval(&a[0]);
            let items = k.sown.pop().unwrap_or_default();
            let v = tri!(r);
            let patts = match a.get(1) {
                None => vec![Expr::call("Blank", vec![])],
                Some(p) if p.is_list() => p.args().to_vec(),
                Some(p) => vec![p.clone()],
            };
            let nested = a.get(1).is_some_and(|p| p.is_list());
            let mut taken = vec![false; items.len()];
            let mut groups_per_patt = Vec::new();
            for p in &patts {
                // distinct tags matching p, in order of first appearance
                let mut groups: Vec<(Expr, Vec<Expr>)> = Vec::new();
                for (i, (tag, val)) in items.iter().enumerate() {
                    if !tri!(k.matches(p, tag)) {
                        continue;
                    }
                    taken[i] = true;
                    match groups.iter_mut().find(|(t, _)| t == tag) {
                        Some(g) => g.1.push(val.clone()),
                        None => groups.push((tag.clone(), vec![val.clone()])),
                    }
                }
                let lists: Vec<Expr> = groups
                    .into_iter()
                    .map(|(t, vals)| match a.get(2) {
                        Some(f) => Expr::new(f.clone(), vec![t, Expr::list(vals)]),
                        None => Expr::list(vals),
                    })
                    .collect();
                groups_per_patt.push(Expr::list(lists));
            }
            // what this Reap doesn't collect goes on to an enclosing one
            if let Some(outer) = k.sown.last_mut() {
                for (i, it) in items.into_iter().enumerate() {
                    if !taken[i] {
                        outer.push(it);
                    }
                }
            }
            let collected = if nested { Expr::list(groups_per_patt) } else { groups_per_patt.into_iter().next().unwrap_or_else(|| Expr::list(vec![])) };
            Ok(Some(Expr::list(vec![v, collected])))
        }
        "Trace" => {
            if !argr(k, e, 1, 2) {
                return Some(none());
            }
            let saved = k.trace.take();
            let saved_steps = k.trace_steps;
            k.trace = Some(vec![Vec::new()]);
            k.trace_steps = 0;
            let r = k.eval(&a[0]);
            let frames = k.trace.take().unwrap_or_default();
            let hit_limit = k.trace_steps >= 20_000;
            k.trace = saved;
            k.trace_steps = saved_steps;
            tri!(r);
            if hit_limit {
                k.message("Trace", "lim", "The trace was cut short after 20000 steps.");
            }
            let tree = frames.into_iter().next().and_then(|f| f.into_iter().next()).unwrap_or_else(|| Expr::list(vec![]));
            match a.get(1) {
                None => Ok(Some(tree)),
                Some(form) => {
                    let form = form.clone();
                    Ok(Some(tri!(filter_trace(k, &tree, &form)).unwrap_or_else(|| Expr::list(vec![]))))
                }
            }
        }
        "Exit" | "Quit" => {
            let code = match a.first() {
                Some(Expr::Int(n)) => crate::num::ib_to_i64(n).unwrap_or(1) as i32,
                _ => 0,
            };
            if k.script {
                k.exit_code = Some(code);
                Err(Flow::Abort)
            } else {
                k.message(name, "nb", "Exit[] ends a script. To start over in the notebook, use Evaluation > Restart Kernel.");
                Ok(Some(Expr::null()))
            }
        }
        // Manipulate stays as it is: the notebook draws its controls
        "Manipulate" => none(),
        _ => return None,
    })
}

fn publish_packages(k: &mut Kernel) {
    let v = Expr::list(k.packages.iter().map(|p| Expr::Str(p.as_str().into())).collect());
    set_var(k, "$Packages", v);
}

/// Keep the parts of a trace that match `form` (a pattern, or a symbol meaning
/// expressions with that head), with the nesting; None if nothing is left.
fn filter_trace(k: &mut Kernel, tree: &Expr, form: &Expr) -> R<Option<Expr>> {
    if tree.is_list() {
        let mut kept = Vec::new();
        for x in tree.args() {
            if let Some(v) = filter_trace(k, x, form)? {
                kept.push(v);
            }
        }
        return Ok(if kept.is_empty() { None } else { Some(Expr::list(kept)) });
    }
    let inner = tree.args().first().cloned().unwrap_or_else(|| tree.clone());
    let ok = match form {
        Expr::Sym(s) => inner.head_name() == Some(&**s) || inner.is_sym(s),
        _ => k.matches(form, &inner)?,
    };
    Ok(if ok { Some(tree.clone()) } else { None })
}

fn information(k: &mut Kernel, s: &str) {
    let sym = intern(s);
    let mut lines = Vec::new();
    if let Some(Expr::Str(u)) = k.msgs.get(&(sym.clone(), intern("usage"))) {
        lines.push(u.to_string());
    } else if k.attrs(s) & crate::eval::attr::PROTECTED != 0 {
        lines.push(format!("{} is a built-in symbol.", s));
    }
    if let Some(d) = k.defs.get(s) {
        if let Some((v, delayed)) = &d.own {
            if k.attrs(s) & crate::eval::attr::PROTECTED == 0 {
                lines.push(format!("{} {} {}", s, if *delayed { ":=" } else { "=" }, format::input_form(v)));
            }
        }
        for r in d.down.iter().chain(d.sub.iter()) {
            lines.push(format!("{} {} {}", format::input_form(&r.lhs), if r.delayed { ":=" } else { "=" }, format::rhs_text(&r.rhs)));
        }
    }
    if let Some(o) = k.opts.get(&sym) {
        lines.push(format!("Options[{}] = {}", s, format::input_form(&Expr::list(o.clone()))));
    }
    let a = k.attrs(s) & !crate::eval::attr::TEMPORARY;
    if a != 0 {
        let names: Vec<&str> = crate::eval::attr::NAMES.iter().filter(|(_, b)| a & b != 0).map(|(n, _)| *n).collect();
        lines.push(format!("Attributes[{}] = {{{}}}", s, names.join(", ")));
    }
    if lines.is_empty() {
        lines.push(format!("{} has no definitions.", s));
    }
    k.print(lines.join("\n"));
}

/// Store f::tag = "text" and Options[f] = {...}; true if `lhs` was one of these.
pub fn assign_special(k: &mut Kernel, lhs: &Expr, rhs: &Expr) -> R<bool> {
    if lhs.has_head("MessageName") && lhs.args().len() == 2 {
        if let (Some(s), Some(t)) = (opt_key(&lhs.args()[0]), opt_key(&lhs.args()[1])) {
            k.msgs.insert((intern(&s), intern(&t)), rhs.clone());
            return Ok(true);
        }
    }
    if lhs.has_head("Options") && lhs.args().len() == 1 {
        if let Expr::Sym(s) = &lhs.args()[0] {
            let rules = if rhs.is_list() { rhs.args().to_vec() } else { vec![rhs.clone()] };
            k.opts.insert(s.clone(), rules);
            return Ok(true);
        }
    }
    Ok(false)
}

// ---------------------------------------------------------------------------
// Manipulate
// ---------------------------------------------------------------------------

/// A control of a Manipulate.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Control {
    /// var, label, min, max, step (0 = continuous), initial value, whole numbers only
    Slider { var: String, label: String, min: f64, max: f64, step: f64, init: f64, integer: bool },
    /// var, label, choices as (input form, label), index of the initial choice
    Choice { var: String, label: String, choices: Vec<(String, String)>, init: usize },
}

/// A Manipulate for the notebook: the body as input text and its controls.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Manip {
    pub body: String,
    pub controls: Vec<Control>,
}

impl Manip {
    /// The text that evaluates the body with these control values.
    pub fn source(&self, values: &[String]) -> String {
        let binds: Vec<String> = self
            .controls
            .iter()
            .zip(values)
            .map(|(c, v)| {
                let var = match c {
                    Control::Slider { var, .. } | Control::Choice { var, .. } => var,
                };
                format!("{} = {}", var, v)
            })
            .collect();
        format!("With[{{{}}}, {}]", binds.join(", "), self.body)
    }

    /// The controls' starting values, as input text.
    pub fn initial(&self) -> Vec<String> {
        self.controls
            .iter()
            .map(|c| match c {
                Control::Slider { init, integer, .. } => slider_text(*init, *integer),
                Control::Choice { choices, init, .. } => choices.get(*init).map(|c| c.0.clone()).unwrap_or_default(),
            })
            .collect()
    }
}

/// A slider value as input text: whole numbers without a decimal point.
pub fn slider_text(v: f64, integer: bool) -> String {
    if integer {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{:.6}", v);
        let s = s.trim_end_matches('0');
        if s.ends_with('.') {
            format!("{}0", s)
        } else {
            s.to_string()
        }
    }
}

/// Read Manipulate[body, {u, min, max}, ...] into a description of its controls.
pub fn manipulate_spec(k: &mut Kernel, e: &Expr) -> Option<Manip> {
    let a = e.args();
    if a.len() < 2 {
        return None;
    }
    let mut controls = Vec::new();
    for spec in &a[1..] {
        if spec.has_head("Rule") || spec.has_head("RuleDelayed") {
            continue; // options
        }
        if !spec.is_list() || spec.args().is_empty() {
            return None;
        }
        let s = spec.args();
        // {u, ...} or {{u, init}, ...} or {{u, init, "label"}, ...}
        let (var, init, label) = if s[0].is_list() {
            let v = s[0].args();
            let var = v.first()?.sym_name()?.to_string();
            let init = v.get(1).cloned();
            let label = match v.get(2) {
                Some(Expr::Str(l)) => l.to_string(),
                Some(x) => format::output(x),
                None => var.clone(),
            };
            (var, init, label)
        } else {
            let var = s[0].sym_name()?.to_string();
            (var.clone(), None, var)
        };
        let num = |k: &mut Kernel, x: &Expr| -> Option<f64> {
            let v = k.eval(&c("N", vec![x.clone()])).ok()?;
            crate::num::num_f64(&v)
        };
        if s.len() == 2 && s[1].is_list() {
            // {u, {choice1, choice2, ...}}
            let mut choices = Vec::new();
            for ch in s[1].args() {
                let (val, lab) = if ch.has_head("Rule") && ch.args().len() == 2 {
                    (ch.args()[0].clone(), format::output(&ch.args()[1]))
                } else {
                    (ch.clone(), format::output(ch))
                };
                choices.push((format::input_form(&val), lab));
            }
            let start = match &init {
                Some(i) => {
                    let t = format::input_form(i);
                    choices.iter().position(|c| c.0 == t).unwrap_or(0)
                }
                None => 0,
            };
            controls.push(Control::Choice { var, label, choices, init: start });
            continue;
        }
        if s.len() < 3 {
            return None;
        }
        let min = num(k, &s[1])?;
        let max = num(k, &s[2])?;
        let step = match s.get(3) {
            Some(x) => num(k, x)?,
            None => 0.0,
        };
        let exact = |x: &Expr| matches!(x, Expr::Int(_));
        let integer = exact(&s[1]) && s.get(3).is_some_and(exact) && init.as_ref().is_none_or(exact);
        let start = match &init {
            Some(i) => num(k, i)?,
            None => min,
        };
        if !(min.is_finite() && max.is_finite() && max > min) {
            return None;
        }
        controls.push(Control::Slider { var, label, min, max, step, init: start.clamp(min, max), integer });
    }
    if controls.is_empty() {
        return None;
    }
    Some(Manip { body: format::input_form(&a[0]), controls })
}

/// What a Manipulate shows first: its body evaluated at the starting values.
pub fn manipulate_output(k: &mut Kernel, line: usize, e: &Expr) -> Option<Output> {
    let m = manipulate_spec(k, e)?;
    let first = k.preview(&m.source(&m.initial()));
    Some(match first {
        Output::Result { text, graphics, boxes, .. } => Output::Result { line, text, graphics, boxes, manipulate: Some(Box::new(m)) },
        other => other,
    })
}
