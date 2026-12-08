//! Typeset output. Results are turned into a tree of boxes (fractions,
//! superscripts, radicals, matrices, big operators) that the notebook lays
//! out and draws as two-dimensional mathematics; `layout` does the placing,
//! given a way to measure text, and `tex` writes the same boxes as LaTeX.
//!
//! The default style follows Mathematica's StandardForm (function brackets,
//! capitalized names) with 2D fractions, powers and radicals;
//! TraditionalForm uses textbook conventions such as sin(x) and |x|.

pub mod layout;
pub mod tex;

use crate::expr::Expr;
use crate::format;
use crate::num;
use serde::{Deserialize, Serialize};

/// Kind of a text atom, which decides its font.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum St {
    /// upright: numbers, names, punctuation
    Up,
    /// italic: one-letter variables
    It,
    /// a string, shown as it is
    Str,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum B {
    T(String, St),
    /// a binary operator, spaced; lines may break before it
    Op(String),
    /// a separator such as ", "; lines may break after it
    Sep(String),
    Row(Vec<B>),
    Frac(Box<B>, Box<B>),
    Sup(Box<B>, Box<B>),
    Sub(Box<B>, Box<B>),
    Sqrt(Box<B>),
    /// radicand, index
    Root(Box<B>, Box<B>),
    /// stretchy delimiters around a box; ' ' for none
    Fence(char, Box<B>, char),
    Grid(Vec<Vec<B>>),
    /// a big operator (∑, ∏, ∫, lim) with lower and upper limits
    Big(String, Option<Box<B>>, Option<Box<B>>),
    /// a bar over a box (complex conjugate)
    Bar(Box<B>),
    Space(f32),
}

fn t(s: &str) -> B {
    B::T(s.to_string(), St::Up)
}

fn row(v: Vec<B>) -> B {
    if v.len() == 1 {
        v.into_iter().next().unwrap()
    } else {
        B::Row(v)
    }
}

fn paren(b: B) -> B {
    B::Fence('(', Box::new(b), ')')
}

const MINUS: &str = "\u{2212}";

#[derive(Clone, Copy)]
struct Cx {
    trad: bool,
    /// inside a superscript or subscript: fractions are written inline
    script: bool,
    depth: usize,
}

/// Boxes for an expression; None when it should be shown as plain text.
pub fn boxes(e: &Expr) -> Option<B> {
    match e.head_name() {
        Some("FullForm") | Some("InputForm") | Some("TeXForm") | Some("OutputForm") => return None,
        Some("TraditionalForm") if e.args().len() == 1 => return Some(conv(&e.args()[0], Cx { trad: true, script: false, depth: 0 })),
        Some("StandardForm") if e.args().len() == 1 => return Some(conv(&e.args()[0], Cx { trad: false, script: false, depth: 0 })),
        _ => {}
    }
    // strings are shown as they are; everything else in the math fonts,
    // so that a column of results looks alike
    if matches!(e, Expr::Str(_)) {
        return None;
    }
    Some(conv(e, Cx { trad: false, script: false, depth: 0 }))
}

/// Boxes in TraditionalForm, for TeXForm.
pub fn boxes_traditional(e: &Expr) -> B {
    conv(e, Cx { trad: true, script: false, depth: 0 })
}


// precedences, as in the text formatter
const P_REL: u32 = 290;
const P_PLUS: u32 = 310;
const P_TIMES: u32 = 400;
const P_POWER: u32 = 590;
const P_ATOM: u32 = 1000;

fn prec(e: &Expr) -> u32 {
    match e {
        Expr::Int(_) => {
            if num::is_neg(e) {
                P_TIMES
            } else {
                P_ATOM
            }
        }
        Expr::Rat(_) => P_TIMES,
        Expr::Real(_) => {
            if num::is_neg(e) {
                P_TIMES
            } else {
                P_ATOM
            }
        }
        Expr::Complex(c) => {
            if num::is_zero(&c.0) {
                P_TIMES
            } else {
                P_PLUS
            }
        }
        Expr::Fn(n) => match n.head.sym_name() {
            Some("Plus") => P_PLUS,
            Some("Times") => P_TIMES,
            Some("Power") => {
                // x^-1 shows as a fraction, Sqrt as a radical
                match &n.args[1] {
                    x if num::is_neg(x) => P_TIMES,
                    _ => P_POWER,
                }
            }
            Some("Equal" | "Unequal" | "Less" | "LessEqual" | "Greater" | "GreaterEqual") => P_REL,
            Some("Rule" | "RuleDelayed") => 120,
            Some("And") => 215,
            Some("Or") => 210,
            Some("Not") => 230,
            // ∫ f dx is closed off by its dx
            Some("Integrate") => 500,
            Some("Sum" | "Product" | "Limit") => P_PLUS,
            _ => P_ATOM,
        },
        _ => P_ATOM,
    }
}

fn wrap(e: &Expr, min: u32, cx: Cx) -> B {
    let b = conv(e, cx);
    if prec(e) < min {
        paren(b)
    } else {
        b
    }
}

fn symbol(name: &str, cx: Cx) -> B {
    let special = match name {
        "Pi" => Some("π"),
        "E" => Some("e"),
        "I" => Some("i"),
        "Infinity" => Some("∞"),
        "Degree" => Some("°"),
        "GoldenRatio" => Some("φ"),
        "EulerGamma" => Some("γ"),
        "ComplexInfinity" => Some("ComplexInfinity"),
        _ => None,
    };
    if let Some(s) = special {
        return t(s);
    }
    let _ = cx;
    if name.chars().count() == 1 && name.chars().all(|c| c.is_alphabetic()) {
        B::T(name.to_string(), St::It)
    } else {
        t(name)
    }
}

/// A machine real: mantissa × 10^e for the scientific forms.
fn real(e: &Expr) -> B {
    let s = format::standard(e);
    if let Some(i) = s.find("*10^") {
        let (m, x) = (&s[..i], &s[i + 4..]);
        let m = m.replace('-', MINUS);
        let x = x.replace('-', MINUS);
        return row(vec![t(&m), B::Op("×".into()), B::Sup(Box::new(t("10")), Box::new(t(&x)))]);
    }
    t(&s.replace('-', MINUS))
}

fn number(e: &Expr, cx: Cx) -> B {
    match e {
        Expr::Int(_) => t(&format::standard(e).replace('-', MINUS)),
        Expr::Rat(_) => {
            let neg = num::is_neg(e);
            let a = num::abs(e);
            let s = format::standard(&a);
            let (p, q) = s.split_once('/').unwrap_or((&s, "1"));
            let f = if cx.script { row(vec![t(p), t("/"), t(q)]) } else { B::Frac(Box::new(t(p)), Box::new(t(q))) };
            if neg {
                row(vec![t(MINUS), f])
            } else {
                f
            }
        }
        Expr::Real(_) => real(e),
        Expr::Complex(c) => {
            let (re, im) = (&c.0, &c.1);
            let imag = |im: &Expr| -> B {
                if num::is_exact_one(im) {
                    t("i")
                } else {
                    row(vec![number(&num::abs(im), cx), B::Space(0.12), t("i")])
                }
            };
            if num::is_zero(re) && !matches!(re, Expr::Real(_)) {
                return if num::is_neg(im) { row(vec![t(MINUS), imag(&num::abs(im))]) } else { imag(im) };
            }
            let sign = if num::is_neg(im) { MINUS } else { "+" };
            row(vec![number(re, cx), B::Op(sign.into()), imag(&num::abs(im))])
        }
        _ => t(&format::standard(e)),
    }
}

fn args_row(a: &[Expr], cx: Cx) -> B {
    let mut v = Vec::new();
    for (i, x) in a.iter().enumerate() {
        if i > 0 {
            v.push(B::Sep(",".into()));
        }
        v.push(conv(x, cx));
    }
    row(v)
}

fn call_box(head: B, a: &[Expr], cx: Cx) -> B {
    let (o, c) = if cx.trad { ('(', ')') } else { ('[', ']') };
    row(vec![head, B::Fence(o, Box::new(args_row(a, cx)), c)])
}

fn is_matrix(e: &Expr) -> bool {
    e.is_list() && !e.args().is_empty() && {
        let w = e.args()[0].args().len();
        w > 0 && e.args().iter().all(|r| r.is_list() && r.args().len() == w && r.args().iter().all(|x| !x.is_list()))
    }
}

fn grid(e: &Expr, cx: Cx) -> B {
    if is_matrix(e) {
        let rows = e.args().iter().map(|r| r.args().iter().map(|x| conv(x, cx)).collect()).collect();
        return B::Fence('(', Box::new(B::Grid(rows)), ')');
    }
    if e.is_list() && !e.args().is_empty() && e.args().iter().all(|x| !x.is_list()) {
        // a vector as a column
        let rows = e.args().iter().map(|x| vec![conv(x, cx)]).collect();
        return B::Fence('(', Box::new(B::Grid(rows)), ')');
    }
    conv(e, cx)
}

/// Product of factors with spacing; parenthesized when needed.
fn product(factors: &[Expr], cx: Cx, alone: bool) -> B {
    if alone && factors.len() == 1 && !cx.script {
        // alone in a numerator or denominator: no parentheses needed
        let f = &factors[0];
        return if prec(f) >= P_PLUS { conv(f, cx) } else { paren(conv(f, cx)) };
    }
    let mut v = Vec::new();
    for (i, f) in factors.iter().enumerate() {
        if i > 0 {
            v.push(B::Space(0.17));
        }
        v.push(wrap(f, P_TIMES + 1, cx));
    }
    if v.is_empty() {
        t("1")
    } else {
        row(v)
    }
}

fn times(a: &[Expr], cx: Cx) -> B {
    // split into numerator and denominator
    let mut coef: Option<Expr> = None;
    let mut num_f: Vec<Expr> = Vec::new();
    let mut den_f: Vec<Expr> = Vec::new();
    for (i, f) in a.iter().enumerate() {
        if i == 0 && f.is_numeric_atom() {
            // a purely imaginary coefficient: its size leads, the i joins the factors
            if let Expr::Complex(z) = f {
                if num::is_zero(&z.0) && !matches!(z.0, Expr::Real(_)) {
                    if !num::is_exact_one(&z.1) {
                        coef = Some(z.1.clone());
                    }
                    num_f.push(Expr::sym("I"));
                    continue;
                }
            }
            coef = Some(f.clone());
            continue;
        }
        if f.has_head("Power") && f.args().len() == 2 && num::is_neg(&f.args()[1]) && f.args()[1].is_number() {
            let x = num::neg(&f.args()[1]);
            den_f.push(if num::is_exact_one(&x) { f.args()[0].clone() } else { Expr::call("Power", vec![f.args()[0].clone(), x]) });
        } else {
            num_f.push(f.clone());
        }
    }
    let mut neg = false;
    let mut den_num: Option<Expr> = None;
    let mut lead: Option<B> = None;
    if let Some(c) = &coef {
        match c {
            Expr::Int(_) | Expr::Rat(_) | Expr::Real(_) if num::is_neg(c) => {
                neg = true;
                let a = num::abs(c);
                coef = Some(a);
            }
            _ => {}
        }
        let c = coef.clone().unwrap();
        match &c {
            Expr::Rat(_) => {
                let s = format::standard(&c);
                let (p, q) = s.split_once('/').unwrap();
                if p != "1" {
                    lead = Some(t(p));
                }
                den_num = Some(Expr::Int(num::to_rat(&c).unwrap().denominator().clone().into()));
                let _ = q;
            }
            Expr::Complex(z) if !num::is_zero(&z.0) => lead = Some(paren(number(&c, cx))),
            _ if num::is_exact_one(&c) => {}
            _ => lead = Some(number(&c, cx)),
        }
    }
    let mut top = Vec::new();
    if let Some(l) = lead {
        top.push(l);
    }
    let has_den = !den_f.is_empty() || den_num.is_some();
    let top_b = if num_f.is_empty() {
        if top.is_empty() {
            t("1")
        } else {
            row(top)
        }
    } else {
        let p = product(&num_f, cx, top.is_empty() && has_den);
        if top.is_empty() {
            p
        } else {
            top.push(B::Space(0.17));
            top.push(p);
            row(top)
        }
    };
    let result = if den_f.is_empty() && den_num.is_none() {
        top_b
    } else {
        let mut d = Vec::new();
        if let Some(q) = &den_num {
            d.push(q.clone());
        }
        d.extend(den_f);
        let bottom = product(&d, cx, true);
        if cx.script {
            let wrap_top = num_f.len() + usize::from(coef.as_ref().is_some_and(|c| !num::is_exact_one(c) && !matches!(c, Expr::Rat(_)))) > 1;
            let top_b = if wrap_top { paren(top_b) } else { top_b };
            let bottom = if d.len() > 1 || (d.len() == 1 && prec(&d[0]) <= P_TIMES) { paren(bottom) } else { bottom };
            row(vec![top_b, t("/"), bottom])
        } else {
            B::Frac(Box::new(top_b), Box::new(bottom))
        }
    };
    if neg {
        row(vec![t(MINUS), result])
    } else {
        result
    }
}

fn plus(a: &[Expr], cx: Cx) -> B {
    let mut v = Vec::new();
    for (i, term) in a.iter().enumerate() {
        let (neg, tm) = split_sign(term);
        // complex numbers with a negative imaginary part read as a subtraction
        let b = wrap(&tm, P_PLUS + 1, cx);
        if i == 0 {
            if neg {
                v.push(t(MINUS));
            }
            v.push(b);
        } else {
            v.push(B::Op(if neg { MINUS.into() } else { "+".into() }));
            v.push(b);
        }
    }
    row(v)
}

fn power(base: &Expr, x: &Expr, cx: Cx) -> B {
    if let Expr::Rat(_) = x {
        let v = num::num_f64(x).unwrap_or(0.0);
        if v == 0.5 {
            return B::Sqrt(Box::new(conv(base, Cx { script: false, ..cx })));
        }
        let q = num::to_rat(x).unwrap();
        if *q.numerator() == num::ib(1) {
            let n = num::IBig::from(q.denominator().clone());
            return B::Root(Box::new(conv(base, cx)), Box::new(t(&n.to_string())));
        }
    }
    if num::is_neg(x) && x.is_number() {
        return times(&[Expr::call("Power", vec![base.clone(), x.clone()])], cx);
    }
    // TraditionalForm writes sin(x)^2 as sin²(x)
    if cx.trad && base.args().len() == 1 && matches!(x, Expr::Int(_)) && !num::is_neg(x) {
        if let Some(name) = base.head_name().and_then(trad_name) {
            return row(vec![B::Sup(Box::new(t(name)), Box::new(conv(x, Cx { script: true, ..cx }))), B::Fence('(', Box::new(conv(&base.args()[0], cx)), ')')]);
        }
    }
    let b = if base.is_sym("E") {
        t("e")
    } else {
        let needs = prec(base) <= P_POWER || matches!(base, Expr::Rat(_)) || (base.is_number() && num::is_neg(base)) || base.has_head("Power");
        let bb = conv(base, cx);
        if needs {
            paren(bb)
        } else {
            bb
        }
    };
    B::Sup(Box::new(b), Box::new(conv(x, Cx { script: true, ..cx })))
}

fn relation(op: &str, a: &[Expr], cx: Cx) -> B {
    let mut v = Vec::new();
    for (i, x) in a.iter().enumerate() {
        if i > 0 {
            v.push(B::Op(op.into()));
        }
        v.push(wrap(x, P_REL + 1, cx));
    }
    row(v)
}

fn trad_name(h: &str) -> Option<&'static str> {
    Some(match h {
        "Sin" => "sin",
        "Cos" => "cos",
        "Tan" => "tan",
        "Cot" => "cot",
        "Sec" => "sec",
        "Csc" => "csc",
        "Sinh" => "sinh",
        "Cosh" => "cosh",
        "Tanh" => "tanh",
        "Coth" => "coth",
        "Sech" => "sech",
        "Csch" => "csch",
        "Log" => "log",
        "Gamma" => "Γ",
        "Zeta" => "ζ",
        "Re" => "Re",
        "Im" => "Im",
        "Arg" => "arg",
        "Max" => "max",
        "Min" => "min",
        "GCD" => "gcd",
        "Det" => "det",
        "Tr" => "tr",
        "Exp" => "exp",
        _ => return None,
    })
}

fn derivative_head(e: &Expr, cx: Cx) -> Option<B> {
    // Derivative[n][f]
    let h = e.head();
    if !h.has_head("Derivative") || e.args().len() != 1 {
        return None;
    }
    let ns: Vec<i64> = h.args().iter().map(|x| x.as_i64().unwrap_or(0)).collect();
    let f = conv(&e.args()[0], cx);
    if ns.len() == 1 && (1..=3).contains(&ns[0]) {
        let primes = "′".repeat(ns[0] as usize);
        return Some(row(vec![f, t(&primes)]));
    }
    let order = Expr::list(ns.into_iter().map(Expr::int).collect());
    Some(B::Sup(Box::new(f), Box::new(paren(args_row(order.args(), Cx { script: true, ..cx })))))
}

fn iterator_parts(it: &Expr) -> Option<(&Expr, Option<&Expr>, Option<&Expr>)> {
    if it.is_list() {
        let a = it.args();
        return match a.len() {
            2 => Some((&a[0], None, Some(&a[1]))),
            3 => Some((&a[0], Some(&a[1]), Some(&a[2]))),
            _ => None,
        };
    }
    Some((it, None, None))
}

fn conv(e: &Expr, cx: Cx) -> B {
    let cx = Cx { depth: cx.depth + 1, ..cx };
    if cx.depth > 120 {
        return t(&format::standard(e));
    }
    match e {
        Expr::Int(_) | Expr::Rat(_) | Expr::Real(_) | Expr::Complex(_) => number(e, cx),
        Expr::Str(s) => B::T(s.to_string(), St::Str),
        Expr::Sym(s) => symbol(s, cx),
        Expr::Fn(n) => {
            let a = &n.args;
            if let Some(b) = derivative_head(e, cx) {
                return b;
            }
            if let Expr::Fn(hn) = &n.head {
                if hn.head.has_head("Derivative") || n.head.has_head("Derivative") {
                    // f'[x]
                    let hb = conv(&n.head, cx);
                    return call_box(hb, a, cx);
                }
            }
            let h = match n.head.sym_name() {
                Some(h) => h,
                None => return call_box(conv(&n.head, cx), a, cx),
            };
            match (h, a.len()) {
                ("Plus", _) => plus(a, cx),
                ("Times", _) => times(a, cx),
                ("Power", 2) => power(&a[0], &a[1], cx),
                ("Sqrt", 1) => B::Sqrt(Box::new(conv(&a[0], cx))),
                // the constants of DSolve, C[1], C[2], ..., as c with a subscript
                ("C", 1) if matches!(a[0], Expr::Int(_)) => B::Sub(Box::new(B::T("c".into(), St::It)), Box::new(conv(&a[0], Cx { script: true, ..cx }))),
                ("List", _) => B::Fence('{', Box::new(args_row(a, cx)), '}'),
                ("MatrixForm", 1) => grid(&a[0], cx),
                ("TableForm", 1) if a[0].is_list() && a[0].args().iter().all(|r| r.is_list()) => {
                    B::Grid(a[0].args().iter().map(|r| r.args().iter().map(|x| conv(x, cx)).collect()).collect())
                }
                ("Association", _) => {
                    let mut v = vec![t("<|")];
                    v.push(args_row(a, cx));
                    v.push(t("|>"));
                    row(v)
                }
                ("ClassifierFunction" | "ClassifierMeasurementsObject", 1) if crate::stats::learn::summary(e).is_some() => t(&crate::stats::learn::summary(e).unwrap()),
                ("TimeSeriesModel" | "TimeSeriesPredictionLimits", 1) if crate::stats::ts::summary(e).is_some() => t(&crate::stats::ts::summary(e).unwrap()),
                ("FittedModel", 1) => match a[0].args().iter().find(|r| r.args().len() == 2 && r.args()[0].as_str() == Some("BestFit")) {
                    Some(r) => row(vec![t("FittedModel"), B::Fence('[', Box::new(conv(&r.args()[1], cx)), ']')]),
                    None => t(&format::standard(e)),
                },
                ("DateObject", 1 | 2) if crate::stats::dates::date_of(e).is_some() => B::T(crate::stats::dates::show(&crate::stats::dates::date_of(e).unwrap()), St::Up),
                ("Dataset", 1) => match format::dataset_rows(&a[0], 20) {
                    Some((header, body, n)) => {
                        let mut rows: Vec<Vec<B>> = vec![header.iter().map(|h| B::T(h.clone(), St::Up)).collect()];
                        for r in body.iter() {
                            rows.push(r.iter().map(|x| B::T(x.clone(), St::Up)).collect());
                        }
                        if n > body.len() {
                            let mut last = vec![B::T(format!("\u{22ee} {} rows", n), St::Up)];
                            last.extend((1..header.len()).map(|_| B::T(String::new(), St::Up)));
                            rows.push(last);
                        }
                        B::Grid(rows)
                    }
                    None => t(&format::standard(e)),
                },
                ("TraditionalForm", 1) => conv(&a[0], Cx { trad: true, ..cx }),
                ("HoldForm", 1) => conv(&a[0], cx),
                ("Rule", 2) => row(vec![wrap(&a[0], 121, cx), B::Op("→".into()), wrap(&a[1], 120, cx)]),
                ("RuleDelayed", 2) => row(vec![wrap(&a[0], 121, cx), B::Op(":→".into()), wrap(&a[1], 120, cx)]),
                ("Equal", _) if a.len() >= 2 => relation(if cx.trad { "=" } else { "==" }, a, cx),
                ("Unequal", _) if a.len() >= 2 => relation("≠", a, cx),
                ("Less", _) if a.len() >= 2 => relation("<", a, cx),
                ("LessEqual", _) if a.len() >= 2 => relation("≤", a, cx),
                ("Greater", _) if a.len() >= 2 => relation(">", a, cx),
                ("GreaterEqual", _) if a.len() >= 2 => relation("≥", a, cx),
                ("And", _) if a.len() >= 2 => relation("∧", a, cx),
                ("Or", _) if a.len() >= 2 => relation("∨", a, cx),
                ("Not", 1) => row(vec![t("¬"), wrap(&a[0], 231, cx)]),
                ("Factorial", 1) => row(vec![wrap(&a[0], P_ATOM, cx), t("!")]),
                ("Graphics" | "Graphics3D", _) => t(&format!("-{}-", h)),
                ("SeriesData", 6) => series(a, cx),
                ("Integrate", 2) => {
                    let body = wrap(&a[0], P_PLUS + 1, cx);
                    let (var, lo, hi) = match iterator_parts(&a[1]) {
                        Some(p) => p,
                        None => return call_box(t(h), a, cx),
                    };
                    let sc = Cx { script: true, ..cx };
                    row(vec![
                        B::Big("∫".into(), lo.map(|x| Box::new(conv(x, sc))), hi.map(|x| Box::new(conv(x, sc)))),
                        body,
                        B::Space(0.17),
                        t("d"),
                        conv(var, cx),
                    ])
                }
                ("Sum" | "Product", 2) => {
                    let (var, lo, hi) = match iterator_parts(&a[1]) {
                        Some(p) => p,
                        None => return call_box(t(h), a, cx),
                    };
                    let sc = Cx { script: true, ..cx };
                    let under = match lo {
                        Some(l) => row(vec![conv(var, sc), t("="), conv(l, sc)]),
                        None => conv(var, sc),
                    };
                    let op = if h == "Sum" { "∑" } else { "∏" };
                    row(vec![B::Big(op.into(), Some(Box::new(under)), hi.map(|x| Box::new(conv(x, sc)))), wrap(&a[0], P_PLUS + 1, cx)])
                }
                ("Limit", _) if a.len() >= 2 && a[1].has_head("Rule") => {
                    let sc = Cx { script: true, ..cx };
                    let r = a[1].args();
                    let under = row(vec![conv(&r[0], sc), t("→"), conv(&r[1], sc)]);
                    row(vec![B::Big("lim".into(), Some(Box::new(under)), None), B::Space(0.17), wrap(&a[0], P_PLUS + 1, cx)])
                }
                ("D", _) if a.len() >= 2 => {
                    let mut v = Vec::new();
                    for x in &a[1..] {
                        v.push(B::Sub(Box::new(t("∂")), Box::new(conv(x, Cx { script: true, ..cx }))));
                    }
                    v.push(wrap(&a[0], P_TIMES + 1, cx));
                    row(v)
                }
                ("Abs", 1) if cx.trad => B::Fence('|', Box::new(conv(&a[0], cx)), '|'),
                ("Floor", 1) if cx.trad => B::Fence('⌊', Box::new(conv(&a[0], cx)), '⌋'),
                ("Ceiling", 1) if cx.trad => B::Fence('⌈', Box::new(conv(&a[0], cx)), '⌉'),
                ("Conjugate", 1) if cx.trad => B::Bar(Box::new(conv(&a[0], cx))),
                ("Exp", 1) => B::Sup(Box::new(t("e")), Box::new(conv(&a[0], Cx { script: true, ..cx }))),
                ("Binomial", 2) if cx.trad => B::Fence('(', Box::new(B::Grid(vec![vec![conv(&a[0], cx)], vec![conv(&a[1], cx)]])), ')'),
                ("ArcSin" | "ArcCos" | "ArcTan" | "ArcSinh" | "ArcCosh" | "ArcTanh", 1) if cx.trad => {
                    let base = trad_name(&h[3..]).unwrap_or("?");
                    row(vec![B::Sup(Box::new(t(base)), Box::new(t("−1"))), B::Fence('(', Box::new(conv(&a[0], cx)), ')')])
                }
                ("Root" | "Function" | "Slot" | "Pattern" | "Blank" | "Condition" | "CompoundExpression" | "Set" | "SetDelayed" | "InterpolatingFunction", _) => t(&format::standard(e)),
                _ => {
                    if cx.trad {
                        if let Some(name) = trad_name(h) {
                            // sin x without brackets would be ambiguous; keep parentheses
                            return call_box(t(name), a, cx);
                        }
                    }
                    call_box(symbol(h, cx), a, cx)
                }
            }
        }
    }
}

fn series(a: &[Expr], cx: Cx) -> B {
    let (terms, obase, nmax) = format::series_terms(a);
    let mut v = Vec::new();
    for (i, term) in terms.iter().enumerate() {
        let (neg, tm) = split_sign(term);
        let b = wrap(&tm, P_PLUS + 1, cx);
        if i == 0 {
            if neg {
                v.push(t(MINUS));
            }
        } else {
            v.push(B::Op(if neg { MINUS.into() } else { "+".into() }));
        }
        v.push(b);
    }
    let inner = match &obase {
        Some(b) => conv(b, cx),
        None => row(vec![t("1"), t("/"), conv(&a[0], cx)]),
    };
    let o = row(vec![t("O"), B::Fence(if cx.trad { '(' } else { '[' }, Box::new(inner), if cx.trad { ')' } else { ']' })]);
    let o = if nmax == 1 { o } else { B::Sup(Box::new(o), Box::new(t(&nmax.to_string()))) };
    if !v.is_empty() {
        v.push(B::Op("+".into()));
    }
    v.push(o);
    row(v)
}

/// (true, -t) when a term reads as a subtraction, including terms with a
/// negative imaginary coefficient such as -I x.
fn split_sign(term: &Expr) -> (bool, Expr) {
    if format::is_negative_term(term) {
        return (true, format::negate_term(term));
    }
    let neg_imag = |z: &Expr| matches!(z, Expr::Complex(c) if num::is_zero(&c.0) && !matches!(c.0, Expr::Real(_)) && num::is_neg(&c.1));
    if neg_imag(term) {
        return (true, num::neg(term));
    }
    if term.has_head("Times") && neg_imag(&term.args()[0]) {
        let mut a = term.args().to_vec();
        a[0] = num::neg(&a[0]);
        return (true, Expr::call("Times", a));
    }
    (false, term.clone())
}
