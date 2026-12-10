//! String patterns, for cleaning text: StringMatchQ, StringCases, StringCount,
//! StringReplace, StringSplit, StringContainsQ, StringStartsQ, StringEndsQ,
//! and character tests and padding (DigitQ, LetterQ, UpperCaseQ, LowerCaseQ,
//! StringTrim, StringPadLeft, StringPadRight, StringRiffle).
//!
//! A Mathematica string pattern is translated to a regular expression:
//!
//!   "abc"                    the text itself        _       one character
//!   __ / ___                 one or more / any      x_      a named part
//!   p ~~ q                   p then q               p | q   either
//!   p.. / p...               repeated               {p, q}  either
//!   DigitCharacter, LetterCharacter, WhitespaceCharacter, WordCharacter,
//!   StartOfString, EndOfString, StartOfLine, EndOfLine, WordBoundary,
//!   NumberString, CharacterRange["a", "z"], Except[class], Shortest[p],
//!   RegularExpression["..."]
//!
//! Named parts (x_, x:p) can be used on the right of a rule:
//! StringReplace[s, x : DigitCharacter.. :> ToString[2 ToExpression[x]]].

use crate::eval::{Kernel, R};
use crate::expr::{Expr, FxHashMap};
use regex::Regex;
use std::cell::RefCell;

pub const NAMES: &[&str] = &[
    "StringMatchQ", "StringCases", "StringCount", "StringExpression", "RegularExpression", "DigitCharacter",
    "LetterCharacter", "WhitespaceCharacter", "WordCharacter", "StartOfString", "EndOfString", "StartOfLine",
    "EndOfLine", "WordBoundary", "NumberString", "CharacterRange", "Shortest", "DigitQ", "LetterQ", "UpperCaseQ",
    "LowerCaseQ", "StringTrim", "StringPadLeft", "StringPadRight", "StringRiffle",
];

thread_local! {
    /// Compiled patterns, so a filter over a million rows compiles once.
    static CACHE: RefCell<FxHashMap<String, Regex>> = RefCell::new(FxHashMap::default());
}

fn compile(re: &str) -> Option<Regex> {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(r) = c.get(re) {
            return Some(r.clone());
        }
        let r = Regex::new(re).ok()?;
        if c.len() >= 256 {
            c.clear();
        }
        c.insert(re.to_string(), r.clone());
        Some(r)
    })
}

/// A translated pattern: the regular expression and its named parts, in order.
struct Pat {
    re: String,
    names: Vec<String>,
}

/// Group names must be identifiers; Lemma names may hold $ and digits.
fn group_name(i: usize) -> String {
    format!("n{}", i)
}

fn class(e: &Expr) -> Option<&'static str> {
    Some(match e.sym_name()? {
        "DigitCharacter" => "[0-9]",
        "LetterCharacter" => r"\p{L}",
        "WhitespaceCharacter" => r"\s",
        "WordCharacter" => r"[\p{L}\p{N}]",
        _ => return None,
    })
}

/// The body of a negatable character class: Except[DigitCharacter] and the like.
fn class_body(e: &Expr) -> Option<String> {
    if let Some(cl) = class(e) {
        return Some(cl.trim_start_matches('[').trim_end_matches(']').to_string());
    }
    if let Some(s) = e.as_str() {
        if s.chars().count() == 1 {
            return Some(regex::escape(s));
        }
    }
    if e.has_head("CharacterRange") && e.args().len() == 2 {
        let (a, b) = (e.args()[0].as_str()?, e.args()[1].as_str()?);
        if a.chars().count() == 1 && b.chars().count() == 1 {
            return Some(format!("{}-{}", regex::escape(a), regex::escape(b)));
        }
    }
    if (e.is_list() || e.has_head("Alternatives")) && !e.args().is_empty() {
        let parts: Option<Vec<String>> = e.args().iter().map(class_body).collect();
        return Some(parts?.concat());
    }
    None
}

fn tr(e: &Expr, lazy: bool, names: &mut Vec<String>, wild: bool) -> Option<String> {
    let q = if lazy { "?" } else { "" };
    if let Some(s) = e.as_str() {
        if wild {
            // StringMatchQ's own wildcard: * is any run of characters
            return Some(s.split('*').map(regex::escape).collect::<Vec<_>>().join(&format!("(?s:.*{})", q)));
        }
        return Some(regex::escape(s));
    }
    if let Some(cl) = class(e) {
        return Some(cl.to_string());
    }
    if let Some(n) = e.sym_name() {
        return Some(match n {
            "StartOfString" => r"\A".to_string(),
            "EndOfString" => r"\z".to_string(),
            "StartOfLine" => "(?m:^)".to_string(),
            "EndOfLine" => "(?m:$)".to_string(),
            "WordBoundary" => r"\b".to_string(),
            "NumberString" => r"(?:[+-]?(?:[0-9]+\.?[0-9]*|\.[0-9]+))".to_string(),
            _ => return None,
        });
    }
    let a = e.args();
    match e.head_name()? {
        "Blank" if a.is_empty() => Some("(?s:.)".to_string()),
        "BlankSequence" if a.is_empty() => Some(format!("(?s:.+{})", q)),
        "BlankNullSequence" if a.is_empty() => Some(format!("(?s:.*{})", q)),
        "StringExpression" => {
            let parts: Option<Vec<String>> = a.iter().map(|x| tr(x, lazy, names, wild)).collect();
            Some(parts?.concat())
        }
        "Alternatives" | "List" if !a.is_empty() => {
            let parts: Option<Vec<String>> = a.iter().map(|x| tr(x, lazy, names, wild)).collect();
            Some(format!("(?:{})", parts?.join("|")))
        }
        "Pattern" if a.len() == 2 => {
            let name = a[0].sym_name()?.to_string();
            if names.contains(&name) {
                // the same name twice needs a back-reference, which these
                // regular expressions don't have
                return None;
            }
            names.push(name);
            let g = group_name(names.len() - 1);
            let inner = tr(&a[1], lazy, names, wild)?;
            Some(format!("(?P<{}>{})", g, inner))
        }
        "Repeated" | "RepeatedNull" => {
            let inner = tr(a.first()?, lazy, names, wild)?;
            let quant = match a.get(1) {
                None => (if e.has_head("Repeated") { "+" } else { "*" }).to_string(),
                Some(n) if n.as_i64().is_some() => format!("{{{},{}}}", if e.has_head("Repeated") { 1 } else { 0 }, n.as_i64()?.max(0)),
                Some(r) if r.is_list() && r.args().len() == 1 => format!("{{{}}}", r.args()[0].as_i64()?.max(0)),
                Some(r) if r.is_list() && r.args().len() == 2 => format!("{{{},{}}}", r.args()[0].as_i64()?.max(0), r.args()[1].as_i64()?.max(0)),
                _ => return None,
            };
            Some(format!("(?:{}){}{}", inner, quant, q))
        }
        "Shortest" if a.len() == 1 => tr(&a[0], true, names, wild),
        "Longest" if a.len() == 1 => tr(&a[0], false, names, wild),
        "Except" if a.len() == 1 => Some(format!("[^{}]", class_body(&a[0])?)),
        "CharacterRange" if a.len() == 2 => Some(format!("[{}]", class_body(e)?)),
        "RegularExpression" if a.len() == 1 => {
            let re = a[0].as_str()?.to_string();
            Regex::new(&re).ok()?;
            Some(format!("(?:{})", re))
        }
        _ => None,
    }
}

fn translate(k: &mut Kernel, who: &str, p: &Expr, wild: bool, ignore_case: bool) -> Option<Pat> {
    let mut names = Vec::new();
    match tr(p, false, &mut names, wild) {
        Some(re) => Some(Pat { re: if ignore_case { format!("(?i:{})", re) } else { re }, names }),
        None => {
            k.message(who, "patt", &format!("{} is not a string pattern Lemma can match (Condition, PatternTest and repeated names are not supported).", crate::format::input_form(p)));
            None
        }
    }
}

fn ignore_case(opts: &[Expr]) -> bool {
    opts.iter().any(|o| o.has_head("Rule") && o.args().len() == 2 && o.args()[0].is_sym("IgnoreCase") && o.args()[1].is_true())
}

/// Split positional arguments from options (rules whose left side is a symbol).
fn split(args: &[Expr]) -> (Vec<Expr>, Vec<Expr>) {
    let mut pos = Vec::new();
    let mut opts = Vec::new();
    for a in args {
        if a.has_head("Rule") && a.args().len() == 2 && a.args()[0].sym_name().is_some() && pos.len() >= 2 {
            opts.push(a.clone());
        } else {
            pos.push(a.clone());
        }
    }
    (pos, opts)
}

/// The value of a rule's right side for one match: named parts replaced by
/// the text they matched, then evaluated.
fn rhs(k: &mut Kernel, rule: &Expr, names: &[String], caps: &regex::Captures, prefix: &str) -> R<Expr> {
    let r = &rule.args()[1];
    if names.is_empty() {
        return if rule.has_head("RuleDelayed") { k.eval(r) } else { Ok(r.clone()) };
    }
    let reps: Vec<(Expr, Expr)> = names
        .iter()
        .enumerate()
        .map(|(i, n)| (Expr::sym(n), Expr::string(caps.name(&format!("{}{}", prefix, group_name(i))).map_or("", |m| m.as_str()))))
        .collect();
    // the matched text goes in before the right side is evaluated
    k.eval(&substitute(r, &reps))
}

fn substitute(e: &Expr, reps: &[(Expr, Expr)]) -> Expr {
    if let Some((_, v)) = reps.iter().find(|(s, _)| s == e) {
        return v.clone();
    }
    match e {
        Expr::Fn(n) => Expr::new(substitute(&n.head, reps), n.args.iter().map(|a| substitute(a, reps)).collect()),
        _ => e.clone(),
    }
}

fn as_text(e: &Expr) -> String {
    match e.as_str() {
        Some(s) => s.to_string(),
        None if e.has_head("StringExpression") => e.args().iter().map(as_text).collect(),
        None => crate::format::standard(e),
    }
}

/// Threads a string function over a list of strings in its first argument.
fn over<F: FnMut(&mut Kernel, &str) -> R<Option<Expr>>>(k: &mut Kernel, x: &Expr, mut f: F) -> R<Option<Expr>> {
    if let Some(s) = x.as_str() {
        return f(k, s);
    }
    if x.is_list() && x.args().iter().all(|y| y.as_str().is_some()) {
        let mut out = Vec::with_capacity(x.args().len());
        for y in x.args() {
            match f(k, y.as_str().unwrap())? {
                Some(v) => out.push(v),
                None => return Ok(None),
            }
        }
        return Ok(Some(Expr::list(out)));
    }
    Ok(None)
}

fn pad(s: &str, n: usize, with: &str, left: bool) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() >= n {
        // longer: cut down to n, from the other end
        return if left { chars[chars.len() - n..].iter().collect() } else { chars[..n].iter().collect() };
    }
    let fill: Vec<char> = if with.is_empty() { vec![' '] } else { with.chars().collect() };
    let need = n - chars.len();
    let padding: String = (0..need).map(|i| fill[i % fill.len()]).collect();
    if left { padding + s } else { s.to_string() + &padding }
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    if !(NAMES.contains(&name) || matches!(name, "StringReplace" | "StringSplit" | "StringContainsQ" | "StringStartsQ" | "StringEndsQ")) {
        return None;
    }
    let (pos, opts) = split(e.args());
    let ic = ignore_case(&opts);
    Some((|| -> R<Option<Expr>> {
        match name {
            // CharacterRange["a", "f"] is the list of characters, as in Mathematica
            "CharacterRange" if pos.len() == 2 => {
                let code = |x: &Expr| -> Option<u32> {
                    match x {
                        Expr::Str(s) if s.chars().count() == 1 => s.chars().next().map(|c| c as u32),
                        _ => x.as_i64().filter(|&n| (0..=0x10FFFF).contains(&n)).map(|n| n as u32),
                    }
                };
                match (code(&pos[0]), code(&pos[1])) {
                    (Some(a), Some(b)) if b >= a && b - a <= 100_000 => {
                        Ok(Some(Expr::list((a..=b).filter_map(char::from_u32).map(|c| Expr::string(&c.to_string())).collect())))
                    }
                    (Some(_), Some(_)) => Ok(Some(Expr::list(vec![]))),
                    _ => Ok(None),
                }
            }
            "StringMatchQ" | "StringContainsQ" | "StringStartsQ" | "StringEndsQ" if pos.len() == 2 => {
                // a list of strings gives a list; anything else not a string is
                // left unevaluated, as in Mathematica (quietly: a filter may
                // try it on a million cells)
                let pat = match translate(k, name, &pos[1], name == "StringMatchQ", ic) {
                    Some(p) => p,
                    None => return Ok(None),
                };
                let full = match name {
                    "StringMatchQ" => format!(r"\A(?:{})\z", pat.re),
                    "StringStartsQ" => format!(r"\A(?:{})", pat.re),
                    "StringEndsQ" => format!(r"(?:{})\z", pat.re),
                    _ => pat.re,
                };
                let re = match compile(&full) {
                    Some(r) => r,
                    None => return Ok(None),
                };
                over(k, &pos[0], |_, s| Ok(Some(Expr::boolean(re.is_match(s)))))
            }
            "StringCount" if pos.len() == 2 => {
                let pat = match translate(k, name, &pos[1], false, ic) {
                    Some(p) => p,
                    None => return Ok(None),
                };
                let re = match compile(&pat.re) {
                    Some(r) => r,
                    None => return Ok(None),
                };
                over(k, &pos[0], |_, s| Ok(Some(Expr::int(re.find_iter(s).count() as i64))))
            }
            "StringCases" if pos.len() == 2 || pos.len() == 3 => {
                // StringCases[s, p], StringCases[s, p -> rhs], optional limit
                let rule = (pos[1].has_head("Rule") || pos[1].has_head("RuleDelayed")) && pos[1].args().len() == 2;
                let p = if rule { pos[1].args()[0].clone() } else { pos[1].clone() };
                let limit = match pos.get(2) {
                    Some(n) => match n.as_i64() {
                        Some(n) if n >= 0 => n as usize,
                        _ => return Ok(None),
                    },
                    None => usize::MAX,
                };
                let pat = match translate(k, name, &p, false, ic) {
                    Some(p) => p,
                    None => return Ok(None),
                };
                let re = match compile(&pat.re) {
                    Some(r) => r,
                    None => return Ok(None),
                };
                let r1 = pos[1].clone();
                over(k, &pos[0], |k, s| {
                    let mut out = Vec::new();
                    for caps in re.captures_iter(s).take(limit) {
                        out.push(if rule { rhs(k, &r1, &pat.names, &caps, "")? } else { Expr::string(caps.get(0).map_or("", |m| m.as_str())) });
                    }
                    Ok(Some(Expr::list(out)))
                })
            }
            "StringReplace" if pos.len() == 2 || pos.len() == 3 => {
                // rules tried in order at each position, left to right
                let rules: Vec<Expr> = if pos[1].is_list() { pos[1].args().to_vec() } else { vec![pos[1].clone()] };
                if rules.is_empty() || !rules.iter().all(|r| (r.has_head("Rule") || r.has_head("RuleDelayed")) && r.args().len() == 2) {
                    return Ok(None);
                }
                let limit = match pos.get(2) {
                    Some(n) => match n.as_i64() {
                        Some(n) if n >= 0 => n as usize,
                        _ => return Ok(None),
                    },
                    None => usize::MAX,
                };
                let mut alts = Vec::new();
                let mut pats = Vec::new();
                for (i, r) in rules.iter().enumerate() {
                    let pat = match translate(k, name, &r.args()[0], false, ic) {
                        Some(p) => p,
                        None => return Ok(None),
                    };
                    // each rule's groups get the rule's own prefix
                    let mut re = pat.re.clone();
                    for j in 0..pat.names.len() {
                        re = re.replace(&format!("(?P<{}>", group_name(j)), &format!("(?P<r{}{}>", i, group_name(j)));
                    }
                    alts.push(format!("(?P<rule{}>{})", i, re));
                    pats.push(pat);
                }
                let re = match compile(&alts.join("|")) {
                    Some(r) => r,
                    None => return Ok(None),
                };
                over(k, &pos[0], |k, s| {
                    let mut out = String::new();
                    let mut last = 0;
                    for caps in re.captures_iter(s).take(limit) {
                        let m = caps.get(0).unwrap();
                        if m.as_str().is_empty() {
                            continue;
                        }
                        let i = (0..rules.len()).find(|i| caps.name(&format!("rule{}", i)).is_some()).unwrap_or(0);
                        out.push_str(&s[last..m.start()]);
                        out.push_str(&as_text(&rhs(k, &rules[i], &pats[i].names, &caps, &format!("r{}", i))?));
                        last = m.end();
                    }
                    out.push_str(&s[last..]);
                    Ok(Some(Expr::string(&out)))
                })
            }
            "StringSplit" if pos.len() == 1 || pos.len() == 2 => {
                // whitespace by default; empty pieces at the ends are dropped,
                // those in between kept, as in Mathematica
                let re = match pos.get(1) {
                    None => compile(r"\s+"),
                    Some(p) => match translate(k, name, p, false, ic) {
                        Some(pat) => compile(&pat.re),
                        None => return Ok(None),
                    },
                };
                let re = match re {
                    Some(r) => r,
                    None => return Ok(None),
                };
                over(k, &pos[0], |_, s| {
                    let mut parts: Vec<&str> = re.split(s).collect();
                    while parts.first() == Some(&"") {
                        parts.remove(0);
                    }
                    while parts.last() == Some(&"") {
                        parts.pop();
                    }
                    Ok(Some(Expr::list(parts.into_iter().map(Expr::string).collect())))
                })
            }
            "DigitQ" | "LetterQ" | "UpperCaseQ" | "LowerCaseQ" if pos.len() == 1 => over(k, &pos[0], |_, s| {
                let f: fn(char) -> bool = match name {
                    "DigitQ" => |ch| ch.is_ascii_digit(),
                    "LetterQ" => char::is_alphabetic,
                    "UpperCaseQ" => char::is_uppercase,
                    _ => char::is_lowercase,
                };
                Ok(Some(Expr::boolean(s.chars().all(f))))
            }),
            "StringTrim" if pos.len() == 1 || pos.len() == 2 => {
                let re = match pos.get(1) {
                    None => compile(r"\A\s+|\s+\z"),
                    Some(p) => match translate(k, name, p, false, ic) {
                        Some(pat) => compile(&format!(r"\A(?:{0})|(?:{0})\z", pat.re)),
                        None => return Ok(None),
                    },
                };
                let re = match re {
                    Some(r) => r,
                    None => return Ok(None),
                };
                over(k, &pos[0], |_, s| Ok(Some(Expr::string(&re.replace_all(s, "")))))
            }
            "StringPadLeft" | "StringPadRight" if pos.len() == 2 || pos.len() == 3 => {
                let n = match pos[1].as_i64() {
                    Some(n) if n >= 0 => n as usize,
                    _ => return Ok(None),
                };
                let with = match pos.get(2) {
                    Some(w) => match w.as_str() {
                        Some(w) => w.to_string(),
                        None => return Ok(None),
                    },
                    None => " ".to_string(),
                };
                over(k, &pos[0], |_, s| Ok(Some(Expr::string(&pad(s, n, &with, name == "StringPadLeft")))))
            }
            "StringRiffle" if (pos.len() == 1 || pos.len() == 2) && pos[0].is_list() => {
                let (l, sep, r) = match pos.get(1) {
                    None => (String::new(), " ".to_string(), String::new()),
                    Some(s) if s.as_str().is_some() => (String::new(), s.as_str().unwrap().to_string(), String::new()),
                    Some(s) if s.is_list() && s.args().len() == 3 && s.args().iter().all(|x| x.as_str().is_some()) => {
                        let t: Vec<String> = s.args().iter().map(|x| x.as_str().unwrap().to_string()).collect();
                        (t[0].clone(), t[1].clone(), t[2].clone())
                    }
                    _ => return Ok(None),
                };
                let parts: Vec<String> = pos[0].args().iter().map(as_text).collect();
                Ok(Some(Expr::string(&format!("{}{}{}", l, parts.join(&sep), r))))
            }
            _ => Ok(None),
        }
    })())
}
