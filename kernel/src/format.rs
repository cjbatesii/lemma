//! Text formatting of expressions: StandardForm-like output, InputForm,
//! FullForm, and simple grid layouts for MatrixForm / TableForm.

use crate::expr::Expr;
use crate::num::{self, IBig};
use dashu::base::Signed;

#[derive(Clone, Copy)]
struct Style {
    quotes: bool,
    full_reals: bool,
}

const STD: Style = Style { quotes: false, full_reals: false };
const INPUT: Style = Style { quotes: true, full_reals: true };

/// Text shown for a result in the notebook.
pub fn output(e: &Expr) -> String {
    match e.head_name() {
        Some("FullForm") if e.args().len() == 1 => full_form(&e.args()[0]),
        Some("InputForm") if e.args().len() == 1 => input_form(&e.args()[0]),
        Some("MatrixForm") | Some("TableForm") if e.args().len() == 1 => grid(&e.args()[0], e.has_head("MatrixForm")),
        Some("TraditionalForm") | Some("StandardForm") if e.args().len() == 1 => output(&e.args()[0]),
        Some("TeXForm") if e.args().len() == 1 => crate::typeset::tex::tex(&crate::typeset::boxes_traditional(&e.args()[0])),
        _ => standard(e),
    }
}

pub fn standard(e: &Expr) -> String {
    fmt(e, 0, STD)
}

pub fn input_form(e: &Expr) -> String {
    fmt(e, 0, INPUT)
}

pub fn full_form(e: &Expr) -> String {
    match e {
        Expr::Int(i) => i.to_string(),
        Expr::Rat(r) => format!("Rational[{}, {}]", r.numerator(), r.denominator()),
        Expr::Real(f) => num::format_real_full(*f),
        Expr::Complex(c) => format!("Complex[{}, {}]", full_form(&c.0), full_form(&c.1)),
        Expr::Str(s) => quote(s),
        Expr::Sym(s) => s.to_string(),
        Expr::Fn(n) => {
            let args: Vec<String> = n.args.iter().map(full_form).collect();
            format!("{}[{}]", full_form(&n.head), args.join(", "))
        }
    }
}

fn quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            _ => o.push(c),
        }
    }
    o.push('"');
    o
}

fn paren(s: String, p: u16, ctx: u16) -> String {
    if p < ctx {
        format!("({})", s)
    } else {
        s
    }
}

fn num_prec(e: &Expr) -> u16 {
    match e {
        Expr::Int(i) if i.is_negative() => 480,
        Expr::Real(f) if *f < 0.0 => 480,
        Expr::Rat(_) => 470,
        _ => 1000,
    }
}

fn atom(e: &Expr, st: Style) -> String {
    match e {
        Expr::Int(i) => i.to_string(),
        Expr::Rat(r) => format!("{}/{}", r.numerator(), r.denominator()),
        Expr::Real(f) => {
            if st.full_reals {
                num::format_real_full(*f)
            } else {
                num::format_real(*f)
            }
        }
        Expr::Str(s) => {
            if st.quotes {
                quote(s)
            } else {
                s.to_string()
            }
        }
        Expr::Sym(s) => s.to_string(),
        Expr::Complex(_) | Expr::Fn(_) => unreachable!(),
    }
}

/// A complex number, or a product led by a purely imaginary coefficient.
fn has_complex_coef(t: &Expr) -> bool {
    match t {
        Expr::Complex(_) => true,
        _ => t.has_head("Times") && matches!(&t.args()[0], Expr::Complex(cc) if num::is_zero(&cc.0)),
    }
}

/// A complex number written as re + im I for display.
fn complex_display(e: &Expr) -> Expr {
    let (re, im) = num::parts(e);
    let i = Expr::sym("I");
    let imt = if num::is_exact_one(&im) { i } else { Expr::call("Times", vec![im, i]) };
    if num::is_zero(&re) && num::is_exact(&re) {
        imt
    } else {
        Expr::call("Plus", vec![re, imt])
    }
}

/// Is this term printed with a leading minus sign?
pub(crate) fn is_negative_term(e: &Expr) -> bool {
    if e.is_number() {
        return num::is_neg(e);
    }
    if e.has_head("Times") {
        if let Some(c) = e.args().first() {
            return c.is_number() && num::is_neg(c);
        }
    }
    false
}

pub(crate) fn negate_term(e: &Expr) -> Expr {
    if e.is_number() {
        return num::neg(e);
    }
    let a = e.args();
    let c = num::neg(&a[0]);
    let mut rest: Vec<Expr> = Vec::new();
    if !num::is_exact_one(&c) {
        rest.push(c);
    }
    rest.extend(a[1..].iter().cloned());
    if rest.len() == 1 {
        rest.pop().unwrap()
    } else {
        Expr::call("Times", rest)
    }
}

fn binop(n: &[Expr], op: &str, p: u16, ctx: u16, st: Style) -> String {
    let s: Vec<String> = n.iter().map(|a| fmt(a, p + 1, st)).collect();
    paren(s.join(op), p, ctx)
}

fn fmt(e: &Expr, ctx: u16, st: Style) -> String {
    let n = match e {
        Expr::Fn(n) => n,
        Expr::Complex(_) => return fmt(&complex_display(e), ctx, st),
        _ => {
            let s = atom(e, st);
            return paren(s, num_prec(e), ctx);
        }
    };
    let a = &n.args;
    // Derivative[2][f] prints as f''
    if n.head.has_head("Derivative") && n.head.args().len() == 1 && a.len() == 1 {
        if let Some(k) = n.head.args()[0].as_i64().filter(|&k| (1..=4).contains(&k)) {
            return format!("{}{}", fmt(&a[0], 1000, st), "'".repeat(k as usize));
        }
    }
    let h = n.head.sym_name().unwrap_or("");
    if !st.quotes && matches!(h, "Graphics" | "Graphics3D" | "GraphicsRow") {
        return format!("-{}-", h);
    }
    if h == "InterpolatingFunction" && (a.len() == 4 || a.len() == 5) && !a[0].args().is_empty() {
        return format!("InterpolatingFunction[{}, <>]", fmt(&a[0], 0, st));
    }
    if h == "Association" {
        let s: Vec<String> = a.iter().map(|x| fmt(x, 0, st)).collect();
        return format!("<|{}|>", s.join(", "));
    }
    if h == "Dataset" && a.len() == 1 && !st.quotes {
        return dataset_text(&a[0]);
    }
    if (h == "TimeSeriesModel" || h == "TimeSeriesPredictionLimits") && a.len() == 1 && a[0].has_head("Association") && !st.quotes {
        if let Some(s) = crate::stats::ts::summary(e) {
            return s;
        }
    }
    if (h == "ClassifierFunction" || h == "ClassifierMeasurementsObject") && a.len() == 1 && !st.quotes {
        if let Some(s) = crate::stats::learn::summary(e) {
            return s;
        }
    }
    if h == "FittedModel" && a.len() == 1 && !st.quotes {
        let bf = a[0].args().iter().find(|r| r.args().len() == 2 && r.args()[0].as_str() == Some("BestFit")).map(|r| r.args()[1].clone());
        if let Some(bf) = bf {
            return format!("FittedModel[{}]", fmt(&bf, 0, st));
        }
    }
    match (h, a.len()) {
        ("List", _) => {
            let s: Vec<String> = a.iter().map(|x| fmt(x, 0, st)).collect();
            format!("{{{}}}", s.join(", "))
        }
        ("Plus", l) if l >= 2 && a.iter().any(has_complex_coef) => {
            // write complex parts out so signs come out right: -1/2 - (I Sqrt[3])/2
            let mut v = Vec::new();
            for t in a {
                if let Expr::Complex(_) = t {
                    let d = complex_display(t);
                    if d.has_head("Plus") {
                        v.extend(d.args().iter().cloned());
                    } else {
                        v.push(d);
                    }
                } else if t.has_head("Times") && has_complex_coef(t) {
                    let (_, im) = num::parts(&t.args()[0]);
                    let mut f = vec![im, Expr::sym("I")];
                    f.extend(t.args()[1..].iter().cloned());
                    v.push(Expr::call("Times", f));
                } else {
                    v.push(t.clone());
                }
            }
            fmt(&Expr::call("Plus", v), ctx, st)
        }
        ("Times", l) if l >= 2 && matches!(&a[0], Expr::Complex(cc) if num::is_zero(&cc.0)) => {
            let (_, im) = num::parts(&a[0]);
            let mut v = vec![im, Expr::sym("I")];
            v.extend(a[1..].iter().cloned());
            fmt_times(&v, ctx, st)
        }
        ("Plus", l) if l >= 2 => {
            let mut s = fmt(&a[0], 311, st);
            for t in &a[1..] {
                if is_negative_term(t) {
                    s.push_str(" - ");
                    s.push_str(&fmt(&negate_term(t), 311, st));
                } else {
                    s.push_str(" + ");
                    s.push_str(&fmt(t, 311, st));
                }
            }
            paren(s, 310, ctx)
        }
        ("Times", l) if l >= 2 => fmt_times(a, ctx, st),
        ("Power", 2) => fmt_power(&a[0], &a[1], ctx, st),
        ("Rule", 2) => paren(format!("{} -> {}", fmt(&a[0], 121, st), fmt(&a[1], 120, st)), 120, ctx),
        ("RuleDelayed", 2) => paren(format!("{} :> {}", fmt(&a[0], 121, st), fmt(&a[1], 120, st)), 120, ctx),
        ("Set", 2) => paren(format!("{} = {}", fmt(&a[0], 41, st), fmt(&a[1], 40, st)), 40, ctx),
        ("SetDelayed", 2) => paren(format!("{} := {}", fmt(&a[0], 41, st), fmt(&a[1], 40, st)), 40, ctx),
        ("CompoundExpression", l) if l >= 1 => {
            let s: Vec<String> = a.iter().map(|x| if x.is_null() { String::new() } else { fmt(x, 11, st) }).collect();
            paren(s.join("; ").trim_end().to_string(), 10, ctx)
        }
        ("Condition", 2) => paren(format!("{} /; {}", fmt(&a[0], 131, st), fmt(&a[1], 131, st)), 130, ctx),
        ("ReplaceAll", 2) => paren(format!("{} /. {}", fmt(&a[0], 111, st), fmt(&a[1], 111, st)), 110, ctx),
        ("ReplaceRepeated", 2) => paren(format!("{} //. {}", fmt(&a[0], 111, st), fmt(&a[1], 111, st)), 110, ctx),
        ("Alternatives", l) if l >= 2 => binop(a, " | ", 160, ctx, st),
        ("StringExpression", l) if l >= 2 => binop(a, " ~~ ", 135, ctx, st),
        ("Or", l) if l >= 2 => binop(a, " || ", 214, ctx, st),
        ("And", l) if l >= 2 => binop(a, " && ", 215, ctx, st),
        ("Not", 1) => paren(format!("!{}", fmt(&a[0], 231, st)), 230, ctx),
        ("SameQ", l) if l >= 2 => binop(a, " === ", 290, ctx, st),
        ("UnsameQ", l) if l >= 2 => binop(a, " =!= ", 290, ctx, st),
        ("Equal", l) if l >= 2 => binop(a, " == ", 290, ctx, st),
        ("Unequal", l) if l >= 2 => binop(a, " != ", 290, ctx, st),
        ("Less", l) if l >= 2 => binop(a, " < ", 290, ctx, st),
        ("Greater", l) if l >= 2 => binop(a, " > ", 290, ctx, st),
        ("LessEqual", l) if l >= 2 => binop(a, " <= ", 290, ctx, st),
        ("GreaterEqual", l) if l >= 2 => binop(a, " >= ", 290, ctx, st),
        ("Span", 2) => paren(format!("{};;{}", fmt(&a[0], 306, st), fmt(&a[1], 306, st)), 305, ctx),
        ("Span", 3) => paren(format!("{};;{};;{}", fmt(&a[0], 306, st), fmt(&a[1], 306, st), fmt(&a[2], 306, st)), 305, ctx),
        ("Dot", l) if l >= 2 => binop(a, ".", 490, ctx, st),
        ("StringJoin", l) if l >= 2 => binop(a, " <> ", 600, ctx, st),
        ("Factorial", 1) => paren(format!("{}!", fmt(&a[0], 611, st)), 610, ctx),
        ("Function", 1) => paren(format!("{} &", fmt(&a[0], 91, st)), 90, ctx),
        ("Slot", 1) => match a[0].as_i64() {
            Some(i) => format!("#{}", i),
            None => default_call(&n.head, a, st),
        },
        ("SlotSequence", 1) => match a[0].as_i64() {
            Some(1) => "##".into(),
            Some(i) => format!("##{}", i),
            None => default_call(&n.head, a, st),
        },
        ("Part", l) if l >= 2 => {
            let idx: Vec<String> = a[1..].iter().map(|x| fmt(x, 0, st)).collect();
            format!("{}[[{}]]", fmt(&a[0], 1000, st), idx.join(", "))
        }
        ("Blank", 0) => "_".into(),
        ("Blank", 1) => format!("_{}", fmt(&a[0], 1000, st)),
        ("BlankSequence", 0) => "__".into(),
        ("BlankSequence", 1) => format!("__{}", fmt(&a[0], 1000, st)),
        ("BlankNullSequence", 0) => "___".into(),
        ("BlankNullSequence", 1) => format!("___{}", fmt(&a[0], 1000, st)),
        ("Pattern", 2) if matches!(a[0], Expr::Sym(_)) && a[1].head_name().is_some_and(|h| h.starts_with("Blank")) => {
            format!("{}{}", fmt(&a[0], 1000, st), fmt(&a[1], 1000, st))
        }
        ("Optional", 1) => format!("{}.", fmt(&a[0], 1000, st)),
        ("Optional", 2) => format!("{}:{}", fmt(&a[0], 1000, st), fmt(&a[1], 1000, st)),
        ("PatternTest", 2) => paren(format!("{}?{}", fmt(&a[0], 681, st), fmt(&a[1], 681, st)), 680, ctx),
        ("Increment", 1) => format!("{}++", fmt(&a[0], 661, st)),
        ("Decrement", 1) => format!("{}--", fmt(&a[0], 661, st)),
        ("Out", 0) => "%".into(),
        ("DateObject", 1) | ("DateObject", 2) if !st.quotes && crate::stats::dates::date_of(e).is_some() => {
            crate::stats::dates::show(&crate::stats::dates::date_of(e).unwrap())
        }
        ("MessageName", 2) if matches!(a[0], Expr::Sym(_)) && matches!(a[1], Expr::Str(_)) => {
            format!("{}::{}", fmt(&a[0], 1000, st), a[1].as_str().unwrap_or(""))
        }
        ("Repeated", 1) => paren(format!("{}..", fmt(&a[0], 171, st)), 170, ctx),
        ("RepeatedNull", 1) => paren(format!("{}...", fmt(&a[0], 171, st)), 170, ctx),
        ("HoldForm", 1) => fmt(&a[0], ctx, st),
        ("SeriesData", 6) => paren(fmt_series(a, st), 310, ctx),
        ("FullForm", 1) => full_form(&a[0]),
        ("InputForm", 1) => input_form(&a[0]),
        _ => default_call(&n.head, a, st),
    }
}

fn default_call(head: &Expr, a: &[Expr], st: Style) -> String {
    let s: Vec<String> = a.iter().map(|x| fmt(x, 0, st)).collect();
    format!("{}[{}]", fmt(head, 1000, st), s.join(", "))
}

fn fmt_power(b: &Expr, x: &Expr, ctx: u16, st: Style) -> String {
    if let Expr::Rat(r) = x {
        let half = r.denominator() == &dashu::integer::UBig::from(2u8);
        if half && r.numerator() == &IBig::ONE {
            return format!("Sqrt[{}]", fmt(b, 0, st));
        }
        if half && r.numerator() == &IBig::from(-1) {
            return paren(format!("1/Sqrt[{}]", fmt(b, 0, st)), 470, ctx);
        }
    }
    if num::is_neg(x) && x.is_number() {
        let pos = num::neg(x);
        let den = if num::is_exact_one(&pos) { fmt(b, 471, st) } else { fmt_power(b, &pos, 471, st) };
        return paren(format!("1/{}", den), 470, ctx);
    }
    paren(format!("{}^{}", fmt(b, 591, st), fmt(x, 590, st)), 590, ctx)
}

fn fmt_times(a: &[Expr], ctx: u16, st: Style) -> String {
    let mut coef: Option<Expr> = None;
    let mut rest = a;
    if a[0].is_number() {
        coef = Some(a[0].clone());
        rest = &a[1..];
    }
    let mut neg = false;
    let mut cnum: Option<String> = None;
    let mut cden: Option<String> = None;
    if let Some(c) = &coef {
        let c = if num::is_neg(c) {
            neg = true;
            num::neg(c)
        } else {
            c.clone()
        };
        match &c {
            Expr::Rat(r) => {
                if r.numerator() != &IBig::ONE {
                    cnum = Some(r.numerator().to_string());
                }
                cden = Some(r.denominator().to_string());
            }
            _ if num::is_exact_one(&c) => {}
            _ => cnum = Some(fmt(&c, 401, st)),
        }
    }
    let mut num_f: Vec<String> = cnum.into_iter().collect();
    let mut den_f: Vec<String> = cden.into_iter().collect();
    for f in rest {
        if f.has_head("Power") && f.args().len() == 2 && f.args()[1].is_number() && num::is_neg(&f.args()[1]) {
            let pos = num::neg(&f.args()[1]);
            if num::is_exact_one(&pos) {
                den_f.push(fmt(&f.args()[0], 401, st));
            } else {
                den_f.push(fmt_power(&f.args()[0], &pos, 401, st));
            }
        } else {
            num_f.push(fmt(f, 401, st));
        }
    }
    if den_f.is_empty() {
        let s = if num_f.is_empty() { "1".to_string() } else { num_f.join(" ") };
        if neg {
            // -((1 + x) (2 + x)) rather than the ambiguous -(1 + x) (2 + x)
            if num_f.len() > 1 && num_f[0].starts_with('(') {
                return paren(format!("-({})", s), 480, ctx);
            }
            return paren(format!("-{}", s), 480, ctx);
        }
        return paren(s, 400, ctx);
    }
    let n = if num_f.is_empty() {
        "1".to_string()
    } else if num_f.len() == 1 {
        num_f[0].clone()
    } else {
        format!("({})", num_f.join(" "))
    };
    let d = if den_f.len() == 1 { den_f[0].clone() } else { format!("({})", den_f.join(" ")) };
    let body = format!("{}/{}", n, d);
    if neg {
        paren(format!("-{}", body), 480, ctx)
    } else {
        paren(body, 470, ctx)
    }
}

/// MatrixForm / TableForm as aligned text.
pub fn grid(e: &Expr, brackets: bool) -> String {
    let rows: Vec<Vec<String>> = if e.is_list() && e.args().iter().all(|r| r.is_list()) {
        e.args().iter().map(|r| r.args().iter().map(standard).collect()).collect()
    } else if e.is_list() {
        e.args().iter().map(|x| vec![standard(x)]).collect()
    } else {
        return standard(e);
    };
    let ncol = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut w = vec![0usize; ncol];
    for r in &rows {
        for (i, c) in r.iter().enumerate() {
            w[i] = w[i].max(c.chars().count());
        }
    }
    let mut out = Vec::new();
    let nrows = rows.len();
    for (ri, r) in rows.iter().enumerate() {
        let cells: Vec<String> = (0..ncol)
            .map(|i| {
                let c = r.get(i).cloned().unwrap_or_default();
                let pad = w[i] - c.chars().count();
                if brackets {
                    format!("{}{}", " ".repeat(pad), c)
                } else {
                    format!("{}{}", c, " ".repeat(pad))
                }
            })
            .collect();
        let line = cells.join("   ");
        if brackets {
            let (l, rr) = if nrows == 1 {
                ("(", ")")
            } else if ri == 0 {
                ("\u{250c}", "\u{2510}")
            } else if ri == nrows - 1 {
                ("\u{2514}", "\u{2518}")
            } else {
                ("\u{2502}", "\u{2502}")
            };
            out.push(format!("{} {} {}", l, line, rr));
        } else {
            out.push(line.trim_end().to_string());
        }
    }
    out.join("\n")
}

/// SeriesData[x, x0, {c...}, nmin, nmax, 1] as c0 + c1 x + ... + O[x]^nmax.
/// The terms of a SeriesData, in increasing order, with the base of its O term
/// (None: O[1/x]) and the order of that term.
pub(crate) fn series_terms(a: &[Expr]) -> (Vec<Expr>, Option<Expr>, i64) {
    let (x, x0) = (&a[0], &a[1]);
    let nmin = a[3].as_i64().unwrap_or(0);
    let nmax = a[4].as_i64().unwrap_or(0);
    let infinite = x0.contains(&Expr::sym("Infinity"));
    let base = if infinite {
        Expr::call("Power", vec![x.clone(), Expr::int(-1)])
    } else if num::is_exact_zero(x0) {
        x.clone()
    } else {
        Expr::call("Plus", vec![x.clone(), Expr::call("Times", vec![Expr::int(-1), x0.clone()])])
    };
    let base = if !infinite && !num::is_exact_zero(x0) && x0.is_number() {
        // x - 1, as Mathematica writes the expansion point
        Expr::call("Plus", vec![x.clone(), num::neg(x0)])
    } else {
        base
    };
    let power = |k: i64| -> Option<Expr> {
        if k == 0 {
            return None;
        }
        Some(if infinite {
            if k == 1 { Expr::call("Power", vec![x.clone(), Expr::int(-1)]) } else { Expr::call("Power", vec![x.clone(), Expr::int(-k)]) }
        } else if k == 1 {
            base.clone()
        } else {
            Expr::call("Power", vec![base.clone(), Expr::int(k)])
        })
    };
    let mut terms: Vec<Expr> = Vec::new();
    for (i, ci) in a[2].args().iter().enumerate() {
        if num::is_exact_zero(ci) {
            continue;
        }
        let k = nmin + i as i64;
        let t = match power(k) {
            None => ci.clone(),
            Some(p) => {
                if num::is_exact_one(ci) {
                    p
                } else {
                    // canonical factor order: x Log[x], (a + b) x^2, x^2/2
                    let mut f = if ci.has_head("Times") { ci.args().to_vec() } else { vec![ci.clone()] };
                    f.push(p);
                    f.sort_by(crate::expr::order);
                    Expr::call("Times", f)
                }
            }
        };
        terms.push(t);
    }
    let obase = if infinite { None } else { Some(base) };
    (terms, obase, nmax)
}

fn fmt_series(a: &[Expr], st: Style) -> String {
    let x = &a[0];
    let (terms, obase, nmax) = series_terms(a);
    let infinite = obase.is_none();
    let mut s = String::new();
    for (j, t) in terms.iter().enumerate() {
        if j == 0 {
            s.push_str(&fmt(t, 311, st));
        } else if is_negative_term(t) {
            s.push_str(" - ");
            s.push_str(&fmt(&negate_term(t), 311, st));
        } else {
            s.push_str(" + ");
            s.push_str(&fmt(t, 311, st));
        }
    }
    let o = match &obase {
        None => "O[1/".to_string() + &fmt(x, 0, st) + "]",
        Some(base) => format!("O[{}]", fmt(base, 0, st)),
    };
    let _ = infinite;
    let o = if nmax == 1 { o } else { format!("{}^{}", o, nmax) };
    if s.is_empty() {
        o
    } else {
        format!("{} + {}", s, o)
    }
}

/// Rows of a dataset shown as a table (the first 20 rows).
pub fn dataset_rows(d: &Expr, max: usize) -> Option<(Vec<String>, Vec<Vec<String>>, usize)> {
    let rows: Vec<Expr> = if d.has_head("Association") {
        d.args().iter().map(|r| r.args()[1].clone()).collect()
    } else if d.is_list() {
        d.args().to_vec()
    } else {
        return None;
    };
    if rows.is_empty() || !rows.iter().all(|r| r.has_head("Association")) {
        return None;
    }
    let cell = |e: &Expr| -> String {
        match e {
            Expr::Str(s) => s.to_string(),
            _ if e.has_head("Missing") => "\u{2014}".to_string(),
            _ => standard(e),
        }
    };
    let mut keys: Vec<Expr> = rows[0].args().iter().map(|r| r.args()[0].clone()).collect();
    let row_keys: Option<Vec<String>> = if d.has_head("Association") { Some(d.args().iter().map(|r| cell(&r.args()[0])).collect()) } else { None };
    if row_keys.is_some() {
        keys.insert(0, Expr::string(""));
    }
    let header: Vec<String> = keys.iter().map(cell).collect();
    let mut body = Vec::new();
    for (i, r) in rows.iter().take(max).enumerate() {
        let mut line = Vec::new();
        if let Some(rk) = &row_keys {
            line.push(rk[i].clone());
        }
        let start = if row_keys.is_some() { 1 } else { 0 };
        for key in &keys[start..] {
            line.push(r.args().iter().find(|x| x.args()[0] == *key).map(|x| cell(&x.args()[1])).unwrap_or_default());
        }
        body.push(line);
    }
    Some((header, body, rows.len()))
}

fn dataset_text(d: &Expr) -> String {
    let (header, body, n) = match dataset_rows(d, 20) {
        Some(x) => x,
        None => return format!("Dataset[{}]", standard(d)),
    };
    let ncol = header.len();
    let mut w = vec![0usize; ncol];
    for r in std::iter::once(&header).chain(body.iter()) {
        for (i, c) in r.iter().enumerate() {
            w[i] = w[i].max(c.chars().count());
        }
    }
    let line = |r: &Vec<String>| -> String {
        r.iter().enumerate().map(|(i, c)| format!("{}{}", c, " ".repeat(w[i] - c.chars().count()))).collect::<Vec<_>>().join("  ").trim_end().to_string()
    };
    let mut out = vec![line(&header), w.iter().map(|x| "\u{2500}".repeat(*x)).collect::<Vec<_>>().join("  ")];
    out.extend(body.iter().map(line));
    if n > body.len() {
        out.push(format!("\u{22ee} {} rows in all", n));
    }
    out.join("\n")
}

/// The right side of a definition as input text: a compound expression in parentheses.
pub fn rhs_text(e: &Expr) -> String {
    if e.has_head("CompoundExpression") {
        format!("({})", input_form(e))
    } else {
        input_form(e)
    }
}
