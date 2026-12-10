//! Import and Export of delimited text (CSV, TSV), and the working directory.
//!
//! Import["file.csv"] gives a list of rows with numbers read as numbers;
//! Import["file.csv", "Dataset"] uses the first row as column names and gives
//! a Dataset of associations, with empty cells as Missing[].

use super::assoc::is_assoc;
use super::c;
use crate::eval::{Kernel, R};
use crate::expr::Expr;

/// Split delimited text into rows of fields (quotes as in RFC 4180).
pub fn parse_delimited(text: &str, sep: char) -> Vec<Vec<(String, bool)>> {
    let mut rows = Vec::new();
    let mut row: Vec<(String, bool)> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut in_quotes = false;
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
            continue;
        }
        match ch {
            '"' if field.is_empty() => {
                in_quotes = true;
                quoted = true;
            }
            c if c == sep => {
                row.push((std::mem::take(&mut field), quoted));
                quoted = false;
            }
            '\r' => {}
            '\n' => {
                row.push((std::mem::take(&mut field), quoted));
                quoted = false;
                rows.push(std::mem::take(&mut row));
            }
            _ => field.push(ch),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push((field, quoted));
        rows.push(row);
    }
    // drop blank lines
    rows.retain(|r| !(r.len() == 1 && r[0].0.is_empty() && !r[0].1));
    rows
}

/// A field as an integer, a real, or a string.
fn value(s: &str, quoted: bool) -> Expr {
    let t = s.trim();
    if quoted {
        return Expr::string(s);
    }
    if t.is_empty() {
        return Expr::string("");
    }
    let plain = t.strip_prefix('+').unwrap_or(t);
    if plain.bytes().enumerate().all(|(i, b)| b.is_ascii_digit() || (i == 0 && b == b'-')) && plain.bytes().any(|b| b.is_ascii_digit()) {
        if let Ok(i) = plain.parse::<i64>() {
            return Expr::int(i);
        }
        return crate::parse::parse_one(plain).unwrap_or_else(|_| Expr::string(t));
    }
    if crate::stats::dates::looks_like_iso_date(t) {
        if let Some(d) = crate::stats::dates::parse_date(t) {
            return d.to_expr();
        }
    }
    let numeric_chars = plain.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+' | b'e' | b'E'));
    if numeric_chars && plain.bytes().any(|b| b.is_ascii_digit()) {
        if let Ok(f) = plain.parse::<f64>() {
            return Expr::Real(f);
        }
    }
    Expr::string(t)
}

fn read_bytes(k: &mut Kernel, who: &str, name: &str) -> Option<Vec<u8>> {
    if let Some(bytes) = crate::vfs::get(name) {
        return Some(bytes);
    }
    match std::fs::read(k.resolve_path(name)) {
        Ok(b) => Some(b),
        Err(err) => {
            k.message(who, "nffil", &format!("File {} not found or cannot be read: {}.", crate::format::standard(&Expr::string(name)), err));
            None
        }
    }
}

fn read_file(k: &mut Kernel, who: &str, name: &str) -> Option<String> {
    if let Some(bytes) = crate::vfs::get(name) {
        return Some(String::from_utf8_lossy(&bytes).into_owned());
    }
    let path = k.resolve_path(name);
    match std::fs::read(&path) {
        Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
        Err(err) => {
            k.message(who, "nffil", &format!("File {} not found or cannot be read: {}.", crate::format::standard(&Expr::string(name)), err));
            None
        }
    }
}

pub fn import(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    let name = match a.first().and_then(|x| x.as_str()) {
        Some(n) => n.to_string(),
        None => return Ok(None),
    };
    let ext = std::path::Path::new(&name).extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
    if matches!(ext.as_str(), "xlsx" | "xlsm" | "xls" | "xlsb" | "ods") {
        let bytes = match read_bytes(k, "Import", &name) {
            Some(b) => b,
            None => return Ok(Some(Expr::sym("$Failed"))),
        };
        return crate::stats::excel::import(k, &name, bytes, a.get(1));
    }
    let elem = a.get(1).and_then(|x| x.as_str()).unwrap_or("Data").to_string();
    let text = match read_file(k, "Import", &name) {
        Some(t) => t,
        None => return Ok(Some(Expr::sym("$Failed"))),
    };
    let sep = match ext.as_str() {
        "csv" => ',',
        "tsv" | "tab" => '\t',
        "txt" | "m" | "wl" | "" => {
            return Ok(Some(match elem.as_str() {
                "Lines" => Expr::list(text.lines().map(Expr::string).collect()),
                _ => Expr::string(&text),
            }))
        }
        _ => {
            k.message("Import", "fmt", &format!("Cannot import \"{}\"; the formats are CSV, TSV, Excel and plain text.", name));
            return Ok(Some(Expr::sym("$Failed")));
        }
    };
    let rows = parse_delimited(&text, sep);
    match elem.as_str() {
        "Data" => Ok(Some(Expr::list(rows.iter().map(|r| Expr::list(r.iter().map(|(f, q)| value(f, *q)).collect())).collect()))),
        "Dataset" => {
            let (head, body) = match rows.split_first() {
                Some(x) => x,
                None => return Ok(Some(c("Dataset", vec![Expr::list(vec![])]))),
            };
            let keys: Vec<Expr> = head.iter().map(|(f, _)| Expr::string(f.trim())).collect();
            // repeated cells share one rule (see share.rs); a cell is known by
            // its text and whether it was quoted
            let mut rows = super::share::Rows::<(String, bool)>::new(keys);
            let mut out = Vec::with_capacity(body.len());
            for r in body {
                let rules = (0..rows.width())
                    .map(|i| match r.get(i) {
                        Some((f, q)) if !(f.trim().is_empty() && !q) => rows.rule(i, Some((f.clone(), *q)), || value(f, *q)),
                        _ => rows.rule(i, Some((String::new(), false)), || c("Missing", vec![])),
                    })
                    .collect();
                out.push(rows.row(rules));
            }
            Ok(Some(c("Dataset", vec![Expr::list(out)])))
        }
        "Header" => Ok(Some(Expr::list(rows.first().map(|r| r.iter().map(|(f, _)| Expr::string(f)).collect()).unwrap_or_default()))),
        _ => {
            k.message("Import", "noelem", &format!("The Import element \"{}\" is not present; use \"Data\" or \"Dataset\".", elem));
            Ok(Some(Expr::sym("$Failed")))
        }
    }
}

fn cell(e: &Expr, sep: char) -> String {
    let s = match e {
        Expr::Str(s) => s.to_string(),
        Expr::Real(f) => {
            if f.fract() == 0.0 && f.abs() < 1e15 {
                format!("{:.1}", f)
            } else {
                format!("{}", f)
            }
        }
        _ if e.has_head("Missing") => String::new(),
        _ if e.has_head("DateObject") => match crate::stats::dates::date_of(e) {
            Some(d) => crate::stats::dates::iso(&d),
            None => crate::format::input_form(e),
        },
        _ => crate::format::input_form(e),
    };
    if s.contains(sep) || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// Rows of a table (list of lists, list of values, list of associations,
/// Dataset) as delimited text.
pub fn to_delimited(e: &Expr, sep: char) -> Option<String> {
    let d = if e.has_head("Dataset") { e.args().first()?.clone() } else { e.clone() };
    if !d.is_list() {
        return None;
    }
    let s = sep.to_string();
    let mut lines = Vec::new();
    if !d.args().is_empty() && d.args().iter().all(is_assoc) {
        let keys: Vec<Expr> = d.args()[0].args().iter().map(|r| r.args()[0].clone()).collect();
        lines.push(keys.iter().map(|k| cell(k, sep)).collect::<Vec<_>>().join(&s));
        for row in d.args() {
            let vals: Vec<String> = keys
                .iter()
                .map(|key| row.args().iter().find(|r| r.args()[0] == *key).map(|r| cell(&r.args()[1], sep)).unwrap_or_default())
                .collect();
            lines.push(vals.join(&s));
        }
    } else {
        for row in d.args() {
            if row.is_list() {
                lines.push(row.args().iter().map(|x| cell(x, sep)).collect::<Vec<_>>().join(&s));
            } else {
                lines.push(cell(row, sep));
            }
        }
    }
    Some(lines.join("\n") + "\n")
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    let a = e.args();
    Some(match name {
        "Import" => import(k, e),
        "Directory" if a.is_empty() => {
            let d = k.dir.clone().or_else(|| std::env::current_dir().ok()).map(|p| p.display().to_string()).unwrap_or_default();
            Ok(Some(Expr::string(&d)))
        }
        "SetDirectory" if a.len() == 1 => match a[0].as_str() {
            Some(d) => {
                let p = k.resolve_path(d);
                if p.is_dir() {
                    k.dir = Some(p.clone());
                    Ok(Some(Expr::string(&p.display().to_string())))
                } else {
                    k.message("SetDirectory", "cdir", &format!("Cannot set current directory to {}.", d));
                    Ok(Some(Expr::sym("$Failed")))
                }
            }
            None => Ok(None),
        },
        "FileNames" if a.len() <= 2 => {
            // FileNames[patt, dir]: names in another folder come with the folder in front, as in Mathematica
            let base = k.dir.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_default();
            let sub = match a.get(1) {
                None => None,
                Some(d) => match d.as_str() {
                    Some(d) => Some(d.to_string()),
                    None => return Some(Ok(None)),
                },
            };
            let dir = match &sub {
                Some(d) => base.join(d),
                None => base,
            };
            let pat = a.first().and_then(|p| p.as_str()).unwrap_or("*").to_string();
            let mut names: Vec<String> = std::fs::read_dir(&dir)
                .map(|it| it.filter_map(|en| en.ok()).map(|en| en.file_name().to_string_lossy().into_owned()).collect())
                .unwrap_or_default();
            if crate::vfs::memory_only() && sub.is_none() {
                names.extend(crate::vfs::names());
            }
            names.retain(|n| wildcard(&pat, n));
            names.sort();
            let full = |n: &String| match &sub {
                Some(d) => format!("{}/{}", d.trim_end_matches(['/', '\\']), n),
                None => n.clone(),
            };
            Ok(Some(Expr::list(names.iter().map(|n| Expr::string(&full(n))).collect())))
        }
        _ => return None,
    })
}

/// A file pattern with * and ? wildcards.
fn wildcard(p: &str, s: &str) -> bool {
    let (p, s): (Vec<char>, Vec<char>) = (p.chars().collect(), s.chars().collect());
    fn go(p: &[char], s: &[char]) -> bool {
        match p.first() {
            None => s.is_empty(),
            Some('*') => (0..=s.len()).any(|i| go(&p[1..], &s[i..])),
            Some('?') => !s.is_empty() && go(&p[1..], &s[1..]),
            Some(c) => s.first() == Some(c) && go(&p[1..], &s[1..]),
        }
    }
    go(&p, &s)
}
