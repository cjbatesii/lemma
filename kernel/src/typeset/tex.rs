//! Boxes as LaTeX, for TeXForm and "Copy as LaTeX".

use super::{St, B};

fn text(s: &str, st: St) -> String {
    let mapped = match s {
        "π" => return "\\pi ".into(),
        "∞" => return "\\infty ".into(),
        "φ" => return "\\phi ".into(),
        "γ" => return "\\gamma ".into(),
        "Γ" => return "\\Gamma ".into(),
        "ζ" => return "\\zeta ".into(),
        "°" => return "^{\\circ}".into(),
        "e" | "i" => return s.into(),
        "′" => return "'".into(),
        "″" | "′′" => return "''".into(),
        "′′′" => return "'''".into(),
        "∂" => return "\\partial ".into(),
        "→" => return "\\to ".into(),
        "¬" => return "\\neg ".into(),
        "{" => return "\\{".into(),
        "}" => return "\\}".into(),
        _ => s,
    };
    let m = mapped.replace('\u{2212}', "-").replace('×', "\\times ");
    match st {
        St::It => m,
        St::Str => format!("\\text{{{}}}", m.replace('\\', "\\textbackslash{}").replace('{', "\\{").replace('}', "\\}")),
        St::Up => {
            if m.chars().count() > 1 && m.chars().all(|c| c.is_alphabetic()) {
                let known = ["sin", "cos", "tan", "cot", "sec", "csc", "sinh", "cosh", "tanh", "coth", "log", "exp", "max", "min", "gcd", "det", "arg", "lim"];
                if known.contains(&m.as_str()) {
                    format!("\\{} ", m)
                } else {
                    format!("\\text{{{}}}", m)
                }
            } else {
                m
            }
        }
    }
}

fn op(s: &str) -> String {
    match s {
        "→" => "\\to ".into(),
        ":→" => ":\\to ".into(),
        "≠" => "\\neq ".into(),
        "≤" => "\\leq ".into(),
        "≥" => "\\geq ".into(),
        "∧" => "\\land ".into(),
        "∨" => "\\lor ".into(),
        "×" => "\\times ".into(),
        "==" => "==".into(),
        "\u{2212}" => "-".into(),
        other => other.into(),
    }
}

fn delim(c: char, left: bool) -> String {
    let s = match c {
        '(' | ')' | '[' | ']' | '|' => c.to_string(),
        '{' => "\\{".into(),
        '}' => "\\}".into(),
        '⌊' => "\\lfloor ".into(),
        '⌋' => "\\rfloor ".into(),
        '⌈' => "\\lceil ".into(),
        '⌉' => "\\rceil ".into(),
        _ => ".".into(),
    };
    if left {
        format!("\\left{}", s)
    } else {
        format!("\\right{}", s)
    }
}

pub fn tex(b: &B) -> String {
    match b {
        B::T(s, st) => text(s, *st),
        B::Op(s) => op(s),
        B::Sep(s) => format!("{} ", s),
        B::Space(w) => {
            if *w < 0.2 {
                "\\,".into()
            } else {
                "\\ ".into()
            }
        }
        B::Row(v) => v.iter().map(tex).collect(),
        B::Frac(n, d) => format!("\\frac{{{}}}{{{}}}", tex(n), tex(d)),
        B::Sup(base, x) => format!("{}^{{{}}}", group(base), tex(x)),
        B::Sub(base, x) => format!("{}_{{{}}}", group(base), tex(x)),
        B::Sqrt(r) => format!("\\sqrt{{{}}}", tex(r)),
        B::Root(r, i) => format!("\\sqrt[{}]{{{}}}", tex(i), tex(r)),
        B::Fence('(', inner, ')') if matches!(**inner, B::Grid(_)) => {
            if let B::Grid(rows) = &**inner {
                return format!("\\begin{{pmatrix}}{}\\end{{pmatrix}}", grid(rows));
            }
            unreachable!()
        }
        B::Fence(o, inner, c) => format!("{}{}{}", delim(*o, true), tex(inner), delim(*c, false)),
        B::Grid(rows) => format!("\\begin{{matrix}}{}\\end{{matrix}}", grid(rows)),
        B::Big(o, lo, hi) => {
            let name = match o.as_str() {
                "∑" => "\\sum",
                "∏" => "\\prod",
                "∫" => "\\int",
                "lim" => "\\lim",
                other => other,
            };
            let mut s = name.to_string();
            if let Some(l) = lo {
                s.push_str(&format!("_{{{}}}", tex(l)));
            }
            if let Some(h) = hi {
                s.push_str(&format!("^{{{}}}", tex(h)));
            }
            s + " "
        }
        B::Bar(inner) => format!("\\overline{{{}}}", tex(inner)),
    }
}

fn group(b: &B) -> String {
    let s = tex(b);
    if s.chars().count() == 1 {
        s
    } else {
        format!("{{{}}}", s)
    }
}

fn grid(rows: &[Vec<B>]) -> String {
    rows.iter().map(|r| r.iter().map(tex).collect::<Vec<_>>().join(" & ")).collect::<Vec<_>>().join(" \\\\ ")
}
