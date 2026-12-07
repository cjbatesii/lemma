//! SQL databases (SQLite), with Mathematica's DatabaseLink functions:
//!
//!   conn = OpenSQLConnection[JDBC["SQLite", "sales.db"]]   (or JDBC["SQLite(Memory)"])
//!   SQLExecute[conn, "SELECT region, SUM(units) FROM sales GROUP BY region"]
//!   SQLExecute[conn, "SELECT * FROM sales WHERE units > `1`", {10}]
//!   SQLInsert[conn, "sales", {"region", "units"}, {{"West", 12}, {"East", 7}}]
//!   SQLTableNames[conn], SQLColumnNames[conn, "sales"], CloseSQLConnection[conn]
//!
//! Lemma extras: SQLExecute[conn, query, "Dataset"] gives a Dataset with the
//! column names as keys, and SQLInsert[conn, "table", dataset] inserts a Dataset.
//! The browser version has no SQL.

use crate::builtins::c;
use crate::eval::{Kernel, R};
use crate::expr::Expr;

pub const NAMES: &[&str] = &["OpenSQLConnection", "SQLConnection", "JDBC", "SQLExecute", "SQLInsert", "SQLTableNames", "SQLColumnNames", "CloseSQLConnection", "SQLConnections"];

#[cfg(target_arch = "wasm32")]
pub fn call(k: &mut Kernel, name: &str, _e: &Expr) -> Option<R<Option<Expr>>> {
    match name {
        "OpenSQLConnection" | "SQLExecute" | "SQLInsert" | "SQLTableNames" | "SQLColumnNames" | "CloseSQLConnection" => {
            k.message(name, "web", "SQL databases need the desktop version of Lemma.");
            Some(Ok(Some(Expr::sym("$Failed"))))
        }
        "SQLConnections" => Some(Ok(Some(Expr::list(vec![])))),
        _ => None,
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::call;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::*;
    use rusqlite::types::{Value, ValueRef};
    use rusqlite::Connection;
    use std::cell::RefCell;

    thread_local! {
        /// open connections: index = id - 1; None once closed
        static CONNS: RefCell<Vec<Option<(Connection, String)>>> = const { RefCell::new(Vec::new()) };
    }

    fn conn_id(e: &Expr) -> Option<usize> {
        if e.has_head("SQLConnection") {
            crate::num::num_f64(e.args().first()?).map(|x| x as usize)
        } else {
            None
        }
    }

    fn with_conn<T>(k: &mut Kernel, who: &str, e: &Expr, f: impl FnOnce(&Connection) -> Result<T, String>) -> Option<Result<T, ()>> {
        let id = conn_id(e)?;
        let r = CONNS.with(|cs| match cs.borrow().get(id.wrapping_sub(1)) {
            Some(Some((conn, _))) => Some(f(conn)),
            _ => None,
        });
        match r {
            None => {
                k.message(who, "conn", "The connection is not open.");
                Some(Err(()))
            }
            Some(Err(msg)) => {
                k.message(who, "error", &msg);
                Some(Err(()))
            }
            Some(Ok(v)) => Some(Ok(v)),
        }
    }

    fn to_sql(e: &Expr) -> Value {
        match e {
            Expr::Int(_) => match crate::num::ib_to_i64(match e {
                Expr::Int(i) => i,
                _ => unreachable!(),
            }) {
                Some(i) => Value::Integer(i),
                None => Value::Text(crate::format::input_form(e)),
            },
            Expr::Real(f) => Value::Real(*f),
            Expr::Rat(_) => Value::Real(crate::num::num_f64(e).unwrap_or(f64::NAN)),
            Expr::Str(s) => Value::Text(s.to_string()),
            _ if e.is_sym("True") => Value::Integer(1),
            _ if e.is_sym("False") => Value::Integer(0),
            _ if e.is_null() || e.has_head("Missing") => Value::Null,
            _ if e.has_head("DateObject") => match crate::stats::dates::date_of(e) {
                Some(d) => Value::Text(crate::stats::dates::iso(&d)),
                None => Value::Null,
            },
            _ => Value::Text(crate::format::input_form(e)),
        }
    }

    fn from_sql(v: ValueRef) -> Expr {
        match v {
            ValueRef::Null => Expr::null(),
            ValueRef::Integer(i) => Expr::int(i),
            ValueRef::Real(f) => Expr::Real(f),
            ValueRef::Text(t) => {
                let s = String::from_utf8_lossy(t);
                // ISO dates come back as dates, as they do from CSV files
                if crate::stats::dates::looks_like_iso_date(&s) {
                    if let Some(d) = crate::stats::dates::parse_date(&s) {
                        return d.to_expr();
                    }
                }
                Expr::string(&s)
            }
            ValueRef::Blob(b) => Expr::string(&format!("<{} bytes>", b.len())),
        }
    }

    /// Mathematica writes parameters as `1`, `2`, ...; SQLite as ?1, ?2, ...
    fn placeholders(sql: &str) -> String {
        let mut out = String::new();
        let mut chars = sql.chars().peekable();
        let mut quote: Option<char> = None;
        while let Some(ch) = chars.next() {
            match quote {
                Some(q) => {
                    out.push(ch);
                    if ch == q {
                        quote = None;
                    }
                }
                None if ch == '\'' || ch == '"' => {
                    quote = Some(ch);
                    out.push(ch);
                }
                None if ch == '`' => {
                    let mut n = String::new();
                    while let Some(d) = chars.peek().filter(|d| d.is_ascii_digit()) {
                        n.push(*d);
                        chars.next();
                    }
                    if !n.is_empty() && chars.peek() == Some(&'`') {
                        chars.next();
                        out.push('?');
                        out.push_str(&n);
                    } else {
                        out.push('`');
                        out.push_str(&n);
                    }
                }
                None => out.push(ch),
            }
        }
        out
    }

    /// Rows (and column names) of a query, or the number of rows it changed.
    enum Res {
        Rows(Vec<String>, Vec<Vec<Expr>>),
        Changed(usize),
    }

    fn execute(conn: &Connection, sql: &str, params: &[Value]) -> Result<Res, String> {
        let sql = placeholders(sql);
        let mut stmt = match conn.prepare(&sql) {
            Ok(s) => s,
            Err(rusqlite::Error::MultipleStatement) if params.is_empty() => {
                conn.execute_batch(&sql).map_err(|e| e.to_string())?;
                return Ok(Res::Changed(conn.changes() as usize));
            }
            Err(e) => return Err(e.to_string()),
        };
        let cols: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
        let p = rusqlite::params_from_iter(params.iter());
        if cols.is_empty() {
            return stmt.execute(p).map(Res::Changed).map_err(|e| e.to_string());
        }
        let n = cols.len();
        let mut rows = Vec::new();
        let mut q = stmt.query(p).map_err(|e| e.to_string())?;
        while let Some(row) = q.next().map_err(|e| e.to_string())? {
            let mut r = Vec::with_capacity(n);
            for i in 0..n {
                r.push(from_sql(row.get_ref(i).map_err(|e| e.to_string())?));
            }
            rows.push(r);
        }
        Ok(Res::Rows(cols, rows))
    }

    fn opt_true(args: &[Expr], name: &str) -> bool {
        args.iter().any(|o| o.has_head("Rule") && o.args().len() == 2 && o.args()[0].as_str() == Some(name) && o.args()[1].is_sym("True"))
    }

    pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
        let a = e.args();
        let failed = || Some(Ok(Some(Expr::sym("$Failed"))));
        Some(Ok(match name {
            "OpenSQLConnection" => {
                // JDBC["SQLite", file], JDBC["SQLite(Memory)"], or just a file name
                let (memory, file) = match a.first() {
                    Some(j) if j.has_head("JDBC") => match (j.args().first().and_then(|x| x.as_str()), j.args().get(1).and_then(|x| x.as_str())) {
                        (Some("SQLite(Memory)"), _) => (true, String::new()),
                        (Some("SQLite"), Some(f)) => (false, f.to_string()),
                        (Some(drv), _) => {
                            k.message(name, "driver", &format!("Lemma connects to SQLite databases; \"{}\" is not available.", drv));
                            return failed();
                        }
                        _ => return Some(Ok(None)),
                    },
                    Some(Expr::Str(f)) => (false, f.to_string()),
                    _ => return Some(Ok(None)),
                };
                let opened = if memory { Connection::open_in_memory() } else { Connection::open(k.resolve_path(&file)) };
                match opened {
                    Ok(conn) => {
                        let label = if memory { "(memory)".to_string() } else { file };
                        let id = CONNS.with(|cs| {
                            let mut cs = cs.borrow_mut();
                            cs.push(Some((conn, label.clone())));
                            cs.len()
                        });
                        Some(c("SQLConnection", vec![Expr::int(id as i64), Expr::string(&label)]))
                    }
                    Err(err) => {
                        k.message(name, "open", &format!("Cannot open {}: {}.", file, err));
                        return failed();
                    }
                }
            }
            "CloseSQLConnection" => {
                let id = match a.first().and_then(conn_id) {
                    Some(i) => i,
                    None => return Some(Ok(None)),
                };
                CONNS.with(|cs| {
                    if let Some(slot) = cs.borrow_mut().get_mut(id.wrapping_sub(1)) {
                        *slot = None;
                    }
                });
                Some(Expr::null())
            }
            "SQLConnections" => Some(Expr::list(CONNS.with(|cs| {
                cs.borrow().iter().enumerate().filter_map(|(i, s)| s.as_ref().map(|(_, l)| c("SQLConnection", vec![Expr::int(i as i64 + 1), Expr::string(l)]))).collect()
            }))),
            "SQLExecute" => {
                if a.len() < 2 {
                    return Some(Ok(None));
                }
                let sql = match a[1].as_str() {
                    Some(s) => s.to_string(),
                    None => return Some(Ok(None)),
                };
                let rest = &a[2..];
                let params: Vec<Value> = rest.iter().find(|x| x.is_list()).map(|l| l.args().iter().map(to_sql).collect()).unwrap_or_default();
                let as_dataset = rest.iter().any(|x| x.as_str() == Some("Dataset"));
                let headings = opt_true(rest, "ShowColumnHeadings");
                match with_conn(k, name, &a[0], |conn| execute(conn, &sql, &params))? {
                    Err(()) => return failed(),
                    Ok(Res::Changed(n)) => Some(Expr::int(n as i64)),
                    Ok(Res::Rows(cols, rows)) => {
                        if as_dataset {
                            let assocs = rows
                                .into_iter()
                                .map(|r| c("Association", cols.iter().zip(r).map(|(k, v)| c("Rule", vec![Expr::string(k), if v.is_null() { c("Missing", vec![]) } else { v }])).collect()))
                                .collect();
                            Some(c("Dataset", vec![Expr::list(assocs)]))
                        } else {
                            let mut out: Vec<Expr> = rows.into_iter().map(Expr::list).collect();
                            if headings {
                                out.insert(0, Expr::list(cols.iter().map(|s| Expr::string(s)).collect()));
                            }
                            Some(Expr::list(out))
                        }
                    }
                }
            }
            "SQLInsert" => {
                // SQLInsert[conn, table, {cols}, rows] or SQLInsert[conn, table, dataset]
                if a.len() < 3 {
                    return Some(Ok(None));
                }
                let table = match a[1].as_str() {
                    Some(t) => t.to_string(),
                    None => return Some(Ok(None)),
                };
                let (cols, rows): (Vec<String>, Vec<Vec<Expr>>) = if a.len() == 3 {
                    let d = if a[2].has_head("Dataset") { a[2].args().first().cloned().unwrap_or_else(|| Expr::list(vec![])) } else { a[2].clone() };
                    if !d.is_list() || !d.args().iter().all(|r| r.has_head("Association")) || d.args().is_empty() {
                        return Some(Ok(None));
                    }
                    let keys: Vec<Expr> = d.args()[0].args().iter().map(|r| r.args()[0].clone()).collect();
                    let rows = d.args().iter().map(|r| keys.iter().map(|k| r.args().iter().find(|x| &x.args()[0] == k).map(|x| x.args()[1].clone()).unwrap_or_else(Expr::null)).collect()).collect();
                    (keys.iter().map(|k| k.as_str().map(str::to_string).unwrap_or_else(|| crate::format::standard(k))).collect(), rows)
                } else {
                    let cols: Option<Vec<String>> = a[2].args().iter().map(|x| x.as_str().map(str::to_string)).collect();
                    let cols = match cols {
                        Some(c) if a[2].is_list() => c,
                        _ => return Some(Ok(None)),
                    };
                    let rows = if a[3].is_list() && a[3].args().iter().all(|r| r.is_list()) { a[3].args().iter().map(|r| r.args().to_vec()).collect() } else { vec![a[3].args().to_vec()] };
                    (cols, rows)
                };
                let quoted: Vec<String> = cols.iter().map(|c| format!("\"{}\"", c.replace('"', "\"\""))).collect();
                let sql = format!("INSERT INTO \"{}\" ({}) VALUES ({})", table.replace('"', "\"\""), quoted.join(", "), vec!["?"; cols.len()].join(", "));
                let res = with_conn(k, name, &a[0], |conn| {
                    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
                    let mut n = 0;
                    {
                        let mut stmt = tx.prepare(&sql).map_err(|e| e.to_string())?;
                        for r in &rows {
                            if r.len() != cols.len() {
                                return Err(format!("A row has {} values for {} columns.", r.len(), cols.len()));
                            }
                            let vals: Vec<Value> = r.iter().map(to_sql).collect();
                            n += stmt.execute(rusqlite::params_from_iter(vals.iter())).map_err(|e| e.to_string())?;
                        }
                    }
                    tx.commit().map_err(|e| e.to_string())?;
                    Ok(n)
                })?;
                match res {
                    Ok(n) => Some(Expr::int(n as i64)),
                    Err(()) => return failed(),
                }
            }
            "SQLTableNames" => {
                let q = "SELECT name FROM sqlite_master WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%' ORDER BY name";
                match with_conn(k, name, a.first()?, |conn| execute(conn, q, &[]))? {
                    Ok(Res::Rows(_, rows)) => Some(Expr::list(rows.into_iter().filter_map(|r| r.into_iter().next()).collect())),
                    _ => return failed(),
                }
            }
            "SQLColumnNames" => {
                let table = a.get(1).and_then(|t| t.as_str()).map(str::to_string)?;
                let q = format!("PRAGMA table_info(\"{}\")", table.replace('"', "\"\""));
                match with_conn(k, name, a.first()?, |conn| execute(conn, &q, &[]))? {
                    Ok(Res::Rows(_, rows)) => Some(Expr::list(rows.into_iter().map(|r| Expr::list(vec![Expr::string(&table), r[1].clone()])).collect())),
                    _ => return failed(),
                }
            }
            _ => return None,
        }))
    }
}
