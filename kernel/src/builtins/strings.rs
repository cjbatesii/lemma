//! String functions.

use super::{argc, argr};
use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::format;
use crate::parse;

fn none() -> R<Option<Expr>> {
    Ok(None)
}

fn s0(e: &Expr) -> Option<&str> {
    e.args().first().and_then(|x| x.as_str())
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    let a = e.args();
    Some(match name {
        "StringJoin" => {
            let mut out = String::new();
            for x in a {
                if let Some(s) = x.as_str() {
                    out.push_str(s);
                } else if x.is_list() && x.args().iter().all(|y| y.as_str().is_some()) {
                    for y in x.args() {
                        out.push_str(y.as_str().unwrap());
                    }
                } else {
                    k.message("StringJoin", "string", &format!("String expected in {}.", format::input_form(e)));
                    return Some(none());
                }
            }
            Ok(Some(Expr::string(&out)))
        }
        "StringLength" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            Ok(s0(e).map(|s| Expr::int(s.chars().count() as i64)))
        }
        "StringReverse" => Ok(s0(e).map(|s| Expr::string(&s.chars().rev().collect::<String>()))),
        "Characters" => Ok(s0(e).map(|s| Expr::list(s.chars().map(|c| Expr::string(&c.to_string())).collect()))),
        "ToUpperCase" => Ok(s0(e).map(|s| Expr::string(&s.to_uppercase()))),
        "ToLowerCase" => Ok(s0(e).map(|s| Expr::string(&s.to_lowercase()))),
        "StringTake" | "StringDrop" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            let s: Vec<char> = match s0(e) {
                Some(s) => s.chars().collect(),
                None => return Some(none()),
            };
            let len = s.len() as i64;
            let (f, t) = match &a[1] {
                x if x.as_i64().is_some() => {
                    let n = x.as_i64().unwrap();
                    if n >= 0 {
                        (1, n)
                    } else {
                        (len + n + 1, len)
                    }
                }
                x if x.is_list() && !x.args().is_empty() => {
                    let p = |y: &Expr| y.as_i64().map(|i| if i < 0 { len + i + 1 } else { i });
                    match (p(&x.args()[0]), p(x.args().last().unwrap())) {
                        (Some(f), Some(t)) => (f, t),
                        _ => return Some(none()),
                    }
                }
                _ => return Some(none()),
            };
            if f < 1 || t > len || t < f - 1 {
                k.message(name, "take", "Cannot take those characters.");
                return Some(none());
            }
            let (f, t) = (f as usize - 1, t as usize);
            let out: String = if name == "StringTake" { s[f..t].iter().collect() } else { s[..f].iter().chain(s[t..].iter()).collect() };
            Ok(Some(Expr::string(&out)))
        }
        "StringSplit" => {
            if !argr(k, e, 1, 2) {
                return Some(none());
            }
            let s = match s0(e) {
                Some(s) => s,
                None => return Some(none()),
            };
            let parts: Vec<Expr> = match a.get(1).and_then(|x| x.as_str()) {
                Some(sep) if !sep.is_empty() => s.split(sep).filter(|p| !p.is_empty()).map(Expr::string).collect(),
                _ => s.split_whitespace().map(Expr::string).collect(),
            };
            Ok(Some(Expr::list(parts)))
        }
        "StringReplace" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            let s = match s0(e) {
                Some(s) => s.to_string(),
                None => return Some(none()),
            };
            let rules: Vec<Expr> = if a[1].is_list() { a[1].args().to_vec() } else { vec![a[1].clone()] };
            let mut pairs = Vec::new();
            for r in &rules {
                match (r.args().first().and_then(|x| x.as_str()), r.args().get(1).and_then(|x| x.as_str())) {
                    (Some(f), Some(t)) if (r.has_head("Rule") || r.has_head("RuleDelayed")) && !f.is_empty() => {
                        pairs.push((f.to_string(), t.to_string()))
                    }
                    _ => {
                        k.message("StringReplace", "srep", "Only string rules of the form \"a\" -> \"b\" are supported so far.");
                        return Some(none());
                    }
                }
            }
            // scan left to right; the first rule that matches at a position wins
            let mut out = String::new();
            let mut i = 0;
            'outer: while i < s.len() {
                for (f, t) in &pairs {
                    if s[i..].starts_with(f.as_str()) {
                        out.push_str(t);
                        i += f.len();
                        continue 'outer;
                    }
                }
                let ch = s[i..].chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
            }
            Ok(Some(Expr::string(&out)))
        }
        "ToString" => {
            if !argr(k, e, 1, 2) {
                return Some(none());
            }
            let s = match a.get(1).and_then(|x| x.sym_name()) {
                Some("InputForm") => format::input_form(&a[0]),
                Some("FullForm") => format::full_form(&a[0]),
                _ => format::output(&a[0]),
            };
            Ok(Some(Expr::string(&s)))
        }
        "ToExpression" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            match s0(e) {
                Some(s) => match parse::parse_one(s) {
                    Ok(x) => Ok(Some(x)),
                    Err(err) => {
                        k.message("ToExpression", "sntx", &format!("Invalid syntax: {}.", err.msg));
                        Ok(Some(Expr::sym("$Failed")))
                    }
                },
                None => none(),
            }
        }
        "ToCharacterCode" => Ok(s0(e).map(|s| Expr::list(s.chars().map(|c| Expr::int(c as i64)).collect()))),
        "FromCharacterCode" => {
            let codes: Vec<i64> = match a.first() {
                Some(x) if x.is_list() => x.args().iter().filter_map(|y| y.as_i64()).collect(),
                Some(x) => x.as_i64().into_iter().collect(),
                None => return Some(none()),
            };
            Ok(Some(Expr::string(&codes.into_iter().filter_map(|c| char::from_u32(c as u32)).collect::<String>())))
        }
        _ => return None,
    })
}
