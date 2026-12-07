//! Excel workbooks: Import of .xlsx, .xlsm, .xls and .ods files, and Export of .xlsx.

use crate::builtins::c;
use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::stats::dates::{self, D};
use calamine::Reader;
use std::io::Cursor;

/// Excel stores dates as days since 30 December 1899.
fn from_serial(serial: f64) -> Expr {
    let days = serial.floor();
    let secs = ((serial - days) * 86400.0).round();
    let (y, m, d) = dates::civil_from_days(days as i64 + dates::days_from_civil(1899, 12, 30));
    let has_time = secs > 0.0;
    let mut dt = D { y, mo: m, d, h: (secs / 3600.0).floor() as i64, mi: ((secs % 3600.0) / 60.0).floor() as i64, s: secs % 60.0, n: if has_time { 6 } else { 3 } };
    if !has_time {
        dt.h = 0;
        dt.mi = 0;
        dt.s = 0.0;
    }
    dt.to_expr()
}

fn to_serial(d: &D) -> f64 {
    (dates::days_from_civil(d.y, d.mo, d.d) - dates::days_from_civil(1899, 12, 30)) as f64 + (d.h as f64 * 3600.0 + d.mi as f64 * 60.0 + d.s) / 86400.0
}

fn cell(v: &calamine::Data, missing: bool) -> Expr {
    use calamine::Data;
    match v {
        Data::Int(i) => Expr::int(*i),
        Data::Float(f) => {
            if f.fract() == 0.0 && f.abs() < 1e15 {
                Expr::int(*f as i64)
            } else {
                Expr::Real(*f)
            }
        }
        Data::String(s) => Expr::string(s),
        Data::Bool(b) => Expr::boolean(*b),
        Data::DateTime(t) => from_serial(t.as_f64()),
        Data::DateTimeIso(s) => dates::parse_date(s).map(|d| d.to_expr()).unwrap_or_else(|| Expr::string(s)),
        Data::DurationIso(s) => Expr::string(s),
        Data::Error(_) => c("Missing", vec![Expr::string("Error")]),
        Data::Empty => {
            if missing {
                c("Missing", vec![])
            } else {
                Expr::string("")
            }
        }
    }
}

/// What a cell holds, for sharing repeated cells on import.
#[derive(Hash, PartialEq, Eq)]
enum CellId {
    Int(i64),
    Bits(u64),
    Date(u64),
    Text(String),
    Bool(bool),
    Empty,
}

fn cell_id(v: &calamine::Data) -> Option<CellId> {
    use calamine::Data;
    Some(match v {
        Data::Int(i) => CellId::Int(*i),
        Data::Float(f) => CellId::Bits(f.to_bits()),
        Data::String(s) => CellId::Text(s.clone()),
        Data::Bool(b) => CellId::Bool(*b),
        Data::DateTime(t) => CellId::Date(t.as_f64().to_bits()),
        Data::Empty => CellId::Empty,
        _ => return None,
    })
}

/// Import an Excel file. Elements: "Data" (every sheet), {"Data", n} (sheet n),
/// "Sheets" (their names), "Dataset" or {"Dataset", n} (a sheet whose first row
/// names the columns).
pub fn import(k: &mut Kernel, name: &str, bytes: Vec<u8>, elem: Option<&Expr>) -> R<Option<Expr>> {
    let mut wb = match calamine::open_workbook_auto_from_rs(Cursor::new(bytes)) {
        Ok(w) => w,
        Err(e) => {
            k.message("Import", "fmterr", &format!("Cannot read {} as a workbook: {}.", name, e));
            return Ok(Some(Expr::sym("$Failed")));
        }
    };
    let names = wb.sheet_names();
    let (what, which) = match elem {
        None => ("Data", None),
        Some(Expr::Str(s)) => (&**s, None),
        Some(l) if l.is_list() && l.args().len() == 2 => (l.args()[0].as_str().unwrap_or(""), Some(l.args()[1].clone())),
        _ => ("", None),
    };
    let what = what.to_string();
    if what == "Sheets" || what == "SheetNames" {
        return Ok(Some(Expr::list(names.iter().map(|n| Expr::string(n)).collect())));
    }
    if what != "Data" && what != "Dataset" {
        k.message("Import", "noelem", &format!("The Import element \"{}\" is not present; use \"Data\", \"Dataset\" or \"Sheets\".", what));
        return Ok(Some(Expr::sym("$Failed")));
    }
    let pick: Vec<String> = match &which {
        None if what == "Dataset" => names.iter().take(1).cloned().collect(),
        None => names.clone(),
        Some(Expr::Str(s)) => vec![s.to_string()],
        Some(n) => match crate::num::num_f64(n).map(|x| x as i64) {
            Some(i) if i >= 1 && (i as usize) <= names.len() => vec![names[i as usize - 1].clone()],
            Some(i) if i < 0 && ((-i) as usize) <= names.len() => vec![names[names.len() - (-i) as usize].clone()],
            _ => {
                k.message("Import", "nosheet", &format!("{} has {} sheet(s).", name, names.len()));
                return Ok(Some(Expr::sym("$Failed")));
            }
        },
    };
    let mut sheets = Vec::new();
    for s in &pick {
        let range = match wb.worksheet_range(s) {
            Ok(r) => r,
            Err(e) => {
                k.message("Import", "nosheet", &format!("Cannot read sheet {}: {}.", s, e));
                return Ok(Some(Expr::sym("$Failed")));
            }
        };
        let rows: Vec<Vec<&calamine::Data>> = range.rows().map(|r| r.iter().collect()).collect();
        if what == "Dataset" {
            let (head, body) = match rows.split_first() {
                Some(x) => x,
                None => {
                    sheets.push(c("Dataset", vec![Expr::list(vec![])]));
                    continue;
                }
            };
            let keys: Vec<Expr> = head.iter().map(|h| match h {
                calamine::Data::String(s) => Expr::string(s.trim()),
                other => Expr::string(&crate::format::standard(&cell(other, false))),
            }).collect();
            // repeated cells share one rule (see share.rs)
            let mut rows = super::share::Rows::<CellId>::new(keys);
            let mut out = Vec::with_capacity(body.len());
            for r in body {
                if r.iter().all(|v| matches!(v, calamine::Data::Empty)) {
                    continue;
                }
                let rules = (0..rows.width())
                    .map(|i| match r.get(i) {
                        Some(v) => rows.rule(i, cell_id(v), || cell(v, true)),
                        None => rows.rule(i, Some(CellId::Empty), || c("Missing", vec![])),
                    })
                    .collect();
                out.push(rows.row(rules));
            }
            sheets.push(c("Dataset", vec![Expr::list(out)]));
        } else {
            sheets.push(Expr::list(rows.iter().map(|r| Expr::list(r.iter().map(|v| cell(v, false)).collect())).collect()));
        }
    }
    Ok(Some(if which.is_some() || what == "Dataset" { sheets.into_iter().next().unwrap_or_else(|| Expr::list(vec![])) } else { Expr::list(sheets) }))
}

/// The rows to write for one sheet: a header row (for associations and Datasets)
/// and the values. None if `e` isn't table-shaped.
/// A sheet's header row (for a Dataset) and its rows.
type SheetRows = (Option<Vec<Expr>>, Vec<Vec<Expr>>);

fn sheet_rows(e: &Expr) -> Option<SheetRows> {
    let d = if e.has_head("Dataset") { e.args().first()?.clone() } else { e.clone() };
    if !d.is_list() {
        return None;
    }
    let rows = d.args();
    if !rows.is_empty() && rows.iter().all(|r| r.has_head("Association")) {
        let mut keys: Vec<Expr> = Vec::new();
        for r in rows {
            for rule in r.args() {
                if !keys.contains(&rule.args()[0]) {
                    keys.push(rule.args()[0].clone());
                }
            }
        }
        let body = rows
            .iter()
            .map(|r| keys.iter().map(|k| r.args().iter().find(|rule| &rule.args()[0] == k).map(|rule| rule.args()[1].clone()).unwrap_or_else(|| c("Missing", vec![]))).collect())
            .collect();
        return Some((Some(keys), body));
    }
    if rows.iter().all(|r| r.is_list()) {
        return Some((None, rows.iter().map(|r| r.args().to_vec()).collect()));
    }
    Some((None, rows.iter().map(|r| vec![r.clone()]).collect()))
}

/// Export to .xlsx: a table, a Dataset, or {"Sheet" -> table, ...} for several sheets.
pub fn export(k: &mut Kernel, e: &Expr) -> R<Option<Vec<u8>>> {
    use rust_xlsxwriter::{Format, Workbook};
    let sheets: Vec<(Option<String>, Expr)> = if e.is_list() && !e.args().is_empty() && e.args().iter().all(|r| r.has_head("Rule") && r.args().len() == 2) {
        e.args().iter().map(|r| (Some(crate::format::standard(&r.args()[0]).trim_matches('"').to_string()), r.args()[1].clone())).collect()
    } else {
        vec![(None, e.clone())]
    };
    let mut wb = Workbook::new();
    let bold = Format::new().set_bold();
    let date_fmt = Format::new().set_num_format("yyyy-mm-dd");
    let time_fmt = Format::new().set_num_format("yyyy-mm-dd hh:mm:ss");
    for (name, data) in sheets {
        let (head, rows) = match sheet_rows(&data) {
            Some(x) => x,
            None => {
                k.message("Export", "type", "Only a list of rows, a list of values, a Dataset, or rules \"Sheet\" -> table can be exported to Excel.");
                return Ok(None);
            }
        };
        let ws = wb.add_worksheet();
        if let Some(n) = name {
            if let Err(e) = ws.set_name(&n) {
                k.message("Export", "sheet", &format!("Bad sheet name {}: {}.", n, e));
                return Ok(None);
            }
        }
        let mut r0 = 0u32;
        if let Some(h) = head {
            for (j, key) in h.iter().enumerate() {
                let t = key.as_str().map(str::to_string).unwrap_or_else(|| crate::format::standard(key));
                let _ = ws.write_string_with_format(0, j as u16, t, &bold);
            }
            r0 = 1;
            let _ = ws.set_freeze_panes(1, 0);
        }
        for (i, row) in rows.iter().enumerate() {
            let r = r0 + i as u32;
            for (j, v) in row.iter().enumerate() {
                let col = j as u16;
                let res = if let Some(x) = crate::num::num_f64(v).filter(|_| v.is_number()) {
                    ws.write_number(r, col, x).map(|_| ())
                } else if v.has_head("DateObject") {
                    match dates::date_of(v) {
                        Some(d) => ws.write_number_with_format(r, col, to_serial(&d), if d.n > 3 { &time_fmt } else { &date_fmt }).map(|_| ()),
                        None => Ok(()),
                    }
                } else if v.is_sym("True") || v.is_sym("False") {
                    ws.write_boolean(r, col, v.is_sym("True")).map(|_| ())
                } else if v.has_head("Missing") || v.is_null() {
                    Ok(())
                } else if let Some(s) = v.as_str() {
                    ws.write_string(r, col, s).map(|_| ())
                } else {
                    ws.write_string(r, col, crate::format::input_form(v)).map(|_| ())
                };
                if let Err(err) = res {
                    k.message("Export", "write", &format!("Cannot write a cell: {}.", err));
                    return Ok(None);
                }
            }
        }
        ws.autofit();
    }
    match wb.save_to_buffer() {
        Ok(b) => Ok(Some(b)),
        Err(err) => {
            k.message("Export", "write", &format!("Cannot build the workbook: {}.", err));
            Ok(None)
        }
    }
}
