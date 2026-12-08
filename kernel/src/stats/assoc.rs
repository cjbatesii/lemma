//! Associations (<|key -> value, ...|>), grouping and counting, and
//! Dataset: a list of associations shown as a table and queried with
//! ds[op1, op2, ...].

use super::{c, rule};
use crate::eval::{Kernel, R};
use crate::expr::Expr;

pub fn is_assoc(e: &Expr) -> bool {
    e.has_head("Association")
}

/// The rules of an association, or of a list of rules.
fn rules_of(e: &Expr) -> Option<Vec<(Expr, Expr)>> {
    if is_assoc(e) || (e.is_list() && e.args().iter().all(|r| r.has_head("Rule") || r.has_head("RuleDelayed"))) {
        return Some(e.args().iter().filter(|r| r.args().len() == 2).map(|r| (r.args()[0].clone(), r.args()[1].clone())).collect());
    }
    None
}

pub fn make(pairs: Vec<(Expr, Expr)>) -> Expr {
    c("Association", pairs.into_iter().map(|(k, v)| rule(k, v)).collect())
}

/// Values of a list or an association.
pub fn values(e: &Expr) -> Option<Vec<Expr>> {
    if is_assoc(e) {
        return Some(e.args().iter().map(|r| r.args()[1].clone()).collect());
    }
    if e.is_list() {
        return Some(e.args().to_vec());
    }
    None
}

fn lookup(a: &Expr, key: &Expr) -> Option<Expr> {
    // Key[k] names the key k itself, even when k is a list
    let key = if key.has_head("Key") && key.args().len() == 1 { &key.args()[0] } else { key };
    a.args().iter().find(|r| r.args()[0] == *key).map(|r| r.args()[1].clone())
}

fn missing(key: &Expr) -> Expr {
    c("Missing", vec![Expr::string("KeyAbsent"), key.clone()])
}

/// Association[...]: rules (also inside lists and other associations), the
/// last value of a repeated key winning, in order of first appearance.
fn normalize(e: &Expr) -> Option<Expr> {
    let mut pairs: Vec<(Expr, Expr)> = Vec::new();
    let mut index: crate::expr::FxHashMap<Expr, usize> = Default::default();
    // a later rule for a key replaces the earlier one, in the earlier place
    fn add(x: &Expr, pairs: &mut Vec<(Expr, Expr)>, index: &mut crate::expr::FxHashMap<Expr, usize>) -> bool {
        if (x.has_head("Rule") || x.has_head("RuleDelayed")) && x.args().len() == 2 {
            let (k, v) = (x.args()[0].clone(), x.args()[1].clone());
            match index.get(&k) {
                Some(&i) => pairs[i].1 = v,
                None => {
                    index.insert(k.clone(), pairs.len());
                    pairs.push((k, v));
                }
            }
            true
        } else if x.is_list() || is_assoc(x) {
            x.args().iter().all(|y| add(y, pairs, index))
        } else {
            false
        }
    }
    for a in e.args() {
        if !add(a, &mut pairs, &mut index) {
            return None;
        }
    }
    let out = make(pairs);
    if out == *e {
        None
    } else {
        Some(out)
    }
}

fn map_values(k: &mut Kernel, f: &Expr, a: &Expr) -> R<Expr> {
    let mut out = Vec::new();
    for r in a.args() {
        let v = k.apply(f, vec![r.args()[1].clone()])?;
        out.push((r.args()[0].clone(), v));
    }
    Ok(make(out))
}

/// Apply f (a function, or a key / Key[k] for associations) to x.
pub(crate) fn apply_key_or_fn(k: &mut Kernel, f: &Expr, x: &Expr) -> R<Expr> {
    if let Expr::Str(_) = f {
        return k.apply(x, vec![f.clone()]);
    }
    k.apply(f, vec![x.clone()])
}

/// Elements grouped by key, keys in order of first appearance.
/// Items grouped by f, groups in order of first appearance. Keys are found
/// by hashing, so 37,000 groups cost no more per item than 3.
fn group(k: &mut Kernel, items: &[Expr], f: &Expr) -> R<Vec<(Expr, Vec<Expr>)>> {
    let mut groups: Vec<(Expr, Vec<Expr>)> = Vec::new();
    let mut index: crate::expr::FxHashMap<Expr, usize> = Default::default();
    let identity = *f == c("Function", vec![c("Slot", vec![Expr::int(1)])]);
    for x in items {
        let key = if identity { x.clone() } else { apply_key_or_fn(k, f, x)? };
        match index.get(&key) {
            Some(&i) => groups[i].1.push(x.clone()),
            None => {
                index.insert(key.clone(), groups.len());
                groups.push((key, vec![x.clone()]));
            }
        }
    }
    Ok(groups)
}

/// Application of an association, Key, Dataset or FittedModel as a head.
pub fn apply(k: &mut Kernel, head: &Expr, args: &[Expr]) -> R<Option<Expr>> {
    if is_assoc(head) && args.len() == 1 {
        let key = if args[0].has_head("Key") && args[0].args().len() == 1 { &args[0].args()[0] } else { &args[0] };
        return Ok(Some(lookup(head, key).unwrap_or_else(|| missing(key))));
    }
    if head.has_head("Key") && head.args().len() == 1 && args.len() == 1 {
        if is_assoc(&args[0]) {
            let key = &head.args()[0];
            return Ok(Some(lookup(&args[0], key).unwrap_or_else(|| missing(key))));
        }
        return Ok(None);
    }
    if let Some(h) = head.head_name() {
        if super::OPERATOR_FORMS.contains(&h) && head.args().len() == 1 && args.len() == 1 {
            // Select[crit][list] = Select[list, crit]; Map[f][list] = Map[f, list]
            let call = if matches!(h, "Map" | "Apply") {
                c(h, vec![head.args()[0].clone(), args[0].clone()])
            } else {
                c(h, vec![args[0].clone(), head.args()[0].clone()])
            };
            return Ok(Some(call));
        }
    }
    if head.has_head("Dataset") && head.args().len() == 1 && !args.is_empty() {
        let r = query(k, &head.args()[0], args)?;
        return Ok(Some(wrap_dataset(r)));
    }
    if head.has_head("FittedModel") && head.args().len() == 1 {
        return super::fit::apply_model(k, &head.args()[0], args);
    }
    if head.has_head("TimeSeriesModel") && head.args().len() == 1 && head.args()[0].has_head("Association") {
        return super::ts::apply_model(&head.args()[0], args);
    }
    if head.has_head("TimeSeriesPredictionLimits") && head.args().len() == 1 {
        return Ok(super::ts::apply_limits(&head.args()[0], args));
    }
    if head.has_head("ClassifierFunction") && head.args().len() == 1 {
        return super::learn::apply_classifier(k, &head.args()[0], args);
    }
    if head.has_head("ClassifierMeasurementsObject") && head.args().len() == 1 {
        return super::learn::apply_measurements(k, &head.args()[0], args);
    }
    Ok(None)
}

/// Results that are tables (lists or associations of associations) stay datasets.
pub(crate) fn wrap_dataset(r: Expr) -> Expr {
    let rows = r.is_list() || is_assoc(&r);
    if rows && !r.args().is_empty() && values(&r).is_some_and(|v| v.iter().all(is_assoc)) {
        c("Dataset", vec![r])
    } else {
        r
    }
}

fn is_part_spec(op: &Expr) -> bool {
    matches!(op, Expr::Int(_) | Expr::Str(_)) || op.is_sym("All") || op.has_head("Key") || op.has_head("Span") || (op.is_list() && op.args().iter().all(|x| matches!(x, Expr::Str(_) | Expr::Int(_))))
}

/// Operators applied on the way down, before the deeper parts of a query.
fn descending(op: &Expr) -> bool {
    matches!(op.head_name(), Some("Select" | "SortBy" | "GroupBy" | "TakeLargestBy" | "TakeSmallestBy" | "MaximalBy" | "MinimalBy" | "DeleteDuplicatesBy" | "Take" | "KeySortBy" | "KeySort" | "Reverse")) && !op.args().is_empty()
        || op.is_sym("Reverse")
        || op.is_sym("KeySort")
}

fn map_parts(k: &mut Kernel, d: &Expr, f: &mut dyn FnMut(&mut Kernel, &Expr) -> R<Expr>) -> R<Expr> {
    if is_assoc(d) {
        let mut out = Vec::new();
        for r in d.args() {
            out.push((r.args()[0].clone(), f(k, &r.args()[1])?));
        }
        return Ok(make(out));
    }
    if d.is_list() {
        let mut out = Vec::new();
        for x in d.args() {
            out.push(f(k, x)?);
        }
        return Ok(Expr::list(out));
    }
    f(k, d)
}

fn part(k: &mut Kernel, d: &Expr, op: &Expr) -> R<Expr> {
    if op.is_list() {
        // several keys or positions
        if is_assoc(d) {
            let pairs = op.args().iter().map(|key| (key.clone(), lookup(d, key).unwrap_or_else(|| missing(key)))).collect();
            return Ok(make(pairs));
        }
        let mut out = Vec::new();
        for i in op.args() {
            out.push(part(k, d, i)?);
        }
        return Ok(Expr::list(out));
    }
    if let Expr::Str(_) = op {
        return Ok(if is_assoc(d) { lookup(d, op).unwrap_or_else(|| missing(op)) } else { c("Missing", vec![Expr::string("PartAbsent"), op.clone()]) });
    }
    if op.has_head("Key") {
        return Ok(lookup(d, &op.args()[0]).unwrap_or_else(|| missing(&op.args()[0])));
    }
    if let Some(i) = op.as_i64() {
        let v = values(d).unwrap_or_default();
        let n = v.len() as i64;
        let j = if i < 0 { n + i } else { i - 1 };
        if j >= 0 && j < n {
            if is_assoc(d) {
                return Ok(make(vec![(d.args()[j as usize].args()[0].clone(), v[j as usize].clone())]));
            }
            return Ok(v[j as usize].clone());
        }
        return Ok(c("Missing", vec![Expr::string("PartAbsent"), op.clone()]));
    }
    k.eval(&c("Part", vec![d.clone(), op.clone()]))
}

/// ds[op1, op2, ...]: op1 applies at the top level, op2 to each part, ...
/// Filters and sorts act before the deeper operators; functions such as
/// Mean or Length act on what the deeper operators return.
fn query(k: &mut Kernel, d: &Expr, ops: &[Expr]) -> R<Expr> {
    k.check_abort()?;
    let (op, rest) = match ops.split_first() {
        Some(x) => x,
        None => return Ok(d.clone()),
    };
    if op.is_sym("All") {
        return map_parts(k, d, &mut |k, x| query(k, x, rest));
    }
    if is_part_spec(op) {
        let p = part(k, d, op)?;
        let collection = op.is_list() || op.has_head("Span");
        return if collection { map_parts(k, &p, &mut |k, x| query(k, x, rest)) } else { query(k, &p, rest) };
    }
    if descending(op) {
        // operator forms: Select[crit] applied to d is Select[d, crit]
        let applied = if op.is_sym("Reverse") || op.is_sym("KeySort") { c(op.sym_name().unwrap(), vec![d.clone()]) } else {
            let mut a = vec![d.clone()];
            a.extend(op.args().iter().cloned());
            Expr::new(op.head(), a)
        };
        let d2 = k.eval(&applied)?;
        if rest.is_empty() {
            return Ok(d2);
        }
        return map_parts(k, &d2, &mut |k, x| query(k, x, rest));
    }
    let inner = if rest.is_empty() { d.clone() } else { map_parts(k, d, &mut |k, x| query(k, x, rest))? };
    k.apply(op, vec![inner])
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    let a = e.args();
    Some((|| -> R<Option<Expr>> {
        match name {
            "Association" => Ok(normalize(e)),
            "AssociationQ" => Ok(Some(Expr::boolean(a.len() == 1 && is_assoc(&a[0])))),
            "Keys" | "Values" if a.len() == 1 => {
                let want_keys = name == "Keys";
                if let Some(rs) = rules_of(&a[0]) {
                    if !(a[0].is_list() && a[0].args().is_empty()) {
                        return Ok(Some(Expr::list(rs.into_iter().map(|(k_, v)| if want_keys { k_ } else { v }).collect())));
                    }
                }
                if a[0].is_list() {
                    // threads over lists of associations
                    return Ok(Some(Expr::list(a[0].args().iter().map(|x| c(name, vec![x.clone()])).collect())));
                }
                if a[0].has_head("Dataset") {
                    return Ok(Some(c(name, vec![a[0].args()[0].clone()])));
                }
                Ok(None)
            }
            "Lookup" if a.len() == 2 || a.len() == 3 => {
                if a[0].is_list() && !a[0].args().is_empty() && a[0].args().iter().all(is_assoc) {
                    return Ok(Some(Expr::list(a[0].args().iter().map(|x| {
                        let mut v = vec![x.clone()];
                        v.extend(a[1..].iter().cloned());
                        c("Lookup", v)
                    }).collect())));
                }
                if !is_assoc(&a[0]) {
                    return Ok(None);
                }
                if a[1].is_list() {
                    return Ok(Some(Expr::list(a[1].args().iter().map(|key| lookup(&a[0], key).or_else(|| a.get(2).cloned()).unwrap_or_else(|| missing(key))).collect())));
                }
                Ok(Some(lookup(&a[0], &a[1]).or_else(|| a.get(2).cloned()).unwrap_or_else(|| missing(&a[1]))))
            }
            "KeyExistsQ" if a.len() == 2 && is_assoc(&a[0]) => Ok(Some(Expr::boolean(lookup(&a[0], &a[1]).is_some()))),
            "KeySort" if a.len() == 1 && is_assoc(&a[0]) => {
                let mut rs = a[0].args().to_vec();
                rs.sort_by(|x, y| crate::expr::order(&x.args()[0], &y.args()[0]));
                Ok(Some(c("Association", rs)))
            }
            "KeyTake" | "KeyDrop" if a.len() == 2 && is_assoc(&a[0]) => {
                let keys: Vec<Expr> = if a[1].is_list() { a[1].args().to_vec() } else { vec![a[1].clone()] };
                if name == "KeyTake" {
                    Ok(Some(make(keys.iter().filter_map(|key| lookup(&a[0], key).map(|v| (key.clone(), v))).collect())))
                } else {
                    Ok(Some(c("Association", a[0].args().iter().filter(|r| !keys.contains(&r.args()[0])).cloned().collect())))
                }
            }
            "AssociationThread" => {
                let (ks, vs) = match a {
                    [r] if r.has_head("Rule") && r.args().len() == 2 => (r.args()[0].clone(), r.args()[1].clone()),
                    [x, y] => (x.clone(), y.clone()),
                    _ => return Ok(None),
                };
                if !ks.is_list() || !vs.is_list() || ks.args().len() != vs.args().len() {
                    return Ok(None);
                }
                Ok(Some(make(ks.args().iter().cloned().zip(vs.args().iter().cloned()).collect())))
            }
            "KeyValueMap" if a.len() == 2 && is_assoc(&a[1]) => {
                let mut out = Vec::new();
                for r in a[1].args() {
                    out.push(k.apply(&a[0], vec![r.args()[0].clone(), r.args()[1].clone()])?);
                }
                Ok(Some(Expr::list(out)))
            }
            "Tally" if a.len() == 1 && a[0].is_list() => {
                let g = group(k, a[0].args(), &c("Function", vec![c("Slot", vec![Expr::int(1)])]))?;
                Ok(Some(Expr::list(g.into_iter().map(|(x, v)| Expr::list(vec![x, Expr::int(v.len() as i64)])).collect())))
            }
            "JoinAcross" if a.len() == 3 || a.len() == 4 => Ok(join_across(k, a)),
            "Counts" if a.len() == 1 && a[0].is_list() => {
                let g = group(k, a[0].args(), &c("Function", vec![c("Slot", vec![Expr::int(1)])]))?;
                Ok(Some(make(g.into_iter().map(|(x, v)| (x, Expr::int(v.len() as i64))).collect())))
            }
            "CountsBy" if a.len() == 2 && a[0].is_list() => {
                let g = group(k, a[0].args(), &a[1])?;
                Ok(Some(make(g.into_iter().map(|(x, v)| (x, Expr::int(v.len() as i64))).collect())))
            }
            "Gather" if a.len() == 1 && a[0].is_list() => {
                let g = group(k, a[0].args(), &c("Function", vec![c("Slot", vec![Expr::int(1)])]))?;
                Ok(Some(Expr::list(g.into_iter().map(|(_, v)| Expr::list(v)).collect())))
            }
            "GatherBy" if a.len() == 2 && a[0].is_list() => {
                let g = group(k, a[0].args(), &a[1])?;
                Ok(Some(Expr::list(g.into_iter().map(|(_, v)| Expr::list(v)).collect())))
            }
            "GroupBy" if (a.len() == 2 || a.len() == 3) && (a[0].is_list() || a[0].has_head("Dataset")) => {
                let (data, ds) = if a[0].has_head("Dataset") { (a[0].args()[0].clone(), true) } else { (a[0].clone(), false) };
                // f, or f -> g (g applied to each element of a group)
                let (f, g) = if a[1].has_head("Rule") && a[1].args().len() == 2 { (a[1].args()[0].clone(), Some(a[1].args()[1].clone())) } else { (a[1].clone(), None) };
                let groups = group(k, data.args(), &f)?;
                let mut out = Vec::new();
                for (key, items) in groups {
                    let mut items2 = Vec::new();
                    for x in items {
                        items2.push(match &g {
                            Some(g) => apply_key_or_fn(k, g, &x)?,
                            None => x,
                        });
                    }
                    let mut v = Expr::list(items2);
                    if let Some(red) = a.get(2) {
                        v = k.apply(red, vec![v])?;
                    }
                    out.push((key, v));
                }
                let r = make(out);
                Ok(Some(if ds { wrap_dataset(r) } else { r }))
            }
            "Commonest" if (a.len() == 1 || a.len() == 2) && a[0].is_list() => {
                let g = group(k, a[0].args(), &c("Function", vec![c("Slot", vec![Expr::int(1)])]))?;
                let mut counted: Vec<(Expr, usize)> = g.into_iter().map(|(x, v)| (x, v.len())).collect();
                if let Some(n) = a.get(1).and_then(|n| n.as_i64()) {
                    counted.sort_by_key(|x| std::cmp::Reverse(x.1));
                    return Ok(Some(Expr::list(counted.into_iter().take(n.max(0) as usize).map(|x| x.0).collect())));
                }
                let top = counted.iter().map(|x| x.1).max().unwrap_or(0);
                Ok(Some(Expr::list(counted.into_iter().filter(|x| x.1 == top).map(|x| x.0).collect())))
            }
            "DeleteMissing" if a.len() == 1 => match values(&a[0]) {
                Some(_) if is_assoc(&a[0]) => Ok(Some(c("Association", a[0].args().iter().filter(|r| !r.args()[1].has_head("Missing")).cloned().collect()))),
                Some(v) => Ok(Some(Expr::list(v.into_iter().filter(|x| !x.has_head("Missing")).collect()))),
                None => Ok(None),
            },
            "Symbol" if a.len() == 1 => match a[0].as_str() {
                Some(name) if !name.is_empty() && name.chars().next().unwrap().is_alphabetic() && name.chars().all(|ch| ch.is_alphanumeric() || ch == '$') => Ok(Some(Expr::sym(name))),
                _ => Ok(None),
            },
            "MissingQ" if a.len() == 1 => Ok(Some(Expr::boolean(a[0].has_head("Missing")))),
            "Dataset" => Ok(None),
            _ => Ok(None),
        }
    })())
}

/// Rows of a list of associations or a Dataset.
fn table_rows(e: &Expr) -> Option<Vec<Expr>> {
    let d = if e.has_head("Dataset") { e.args().first()?.clone() } else { e.clone() };
    let rows = values(&d)?;
    rows.iter().all(is_assoc).then_some(rows)
}

/// JoinAcross[a, b, key] joins two tables (lists of associations or datasets)
/// on the rows whose key values agree; the key may be "k", Key[k], {"k1", "k2"}
/// or "ka" -> "kb". A fourth argument "Left", "Right" or "Outer" keeps the
/// unmatched rows too, with Missing[] in the columns of the other table.
fn join_across(_k: &mut Kernel, a: &[Expr]) -> Option<Expr> {
    let (ra, rb) = (table_rows(&a[0])?, table_rows(&a[1])?);
    let ds = a[0].has_head("Dataset") || a[1].has_head("Dataset");
    let key_list = |x: &Expr| -> Vec<Expr> {
        let x = if x.has_head("Key") && x.args().len() == 1 { x.args()[0].clone() } else { x.clone() };
        if x.is_list() { x.args().to_vec() } else { vec![x] }
    };
    let (ka, kb) = if a[2].has_head("Rule") && a[2].args().len() == 2 { (key_list(&a[2].args()[0]), key_list(&a[2].args()[1])) } else { (key_list(&a[2]), key_list(&a[2])) };
    if ka.len() != kb.len() || ka.is_empty() {
        return None;
    }
    let mode = match a.get(3).map(|m| m.as_str()) {
        None => "Inner",
        Some(Some(m @ ("Inner" | "Left" | "Right" | "Outer"))) => m,
        _ => return None,
    };
    let keys_of = |r: &Expr, ks: &[Expr]| -> Option<Vec<Expr>> { ks.iter().map(|k| lookup(r, k)).collect() };
    // every column, in order of first appearance: a's, then b's new ones
    let mut cols: Vec<Expr> = Vec::new();
    let renamed = |k0: &Expr| kb.iter().zip(&ka).any(|(b, a2)| b != a2 && b == k0);
    for (r, from_b) in ra.iter().map(|r| (r, false)).chain(rb.iter().map(|r| (r, true))) {
        for x in r.args() {
            let k0 = &x.args()[0];
            if !cols.contains(k0) && !(from_b && renamed(k0)) {
                cols.push(k0.clone());
            }
        }
    }
    let fill = |pairs: Vec<(Expr, Expr)>| -> Expr {
        make(cols.iter().map(|c0| (c0.clone(), pairs.iter().rev().find(|p| p.0 == *c0).map(|p| p.1.clone()).unwrap_or_else(|| c("Missing", vec![])))).collect())
    };
    let pairs_of = |r: &Expr| -> Vec<(Expr, Expr)> { r.args().iter().map(|x| (x.args()[0].clone(), x.args()[1].clone())).collect() };
    // b's rows by key, so a join of two big tables is not quadratic
    let text = |key: &[Expr]| key.iter().map(crate::format::input_form).collect::<Vec<_>>().join("\u{1}");
    let mut index: std::collections::HashMap<String, Vec<usize>> = std::collections::HashMap::new();
    for (j, s) in rb.iter().enumerate() {
        if let Some(key) = keys_of(s, &kb) {
            index.entry(text(&key)).or_default().push(j);
        }
    }
    let mut out = Vec::new();
    let mut b_used = vec![false; rb.len()];
    for r in &ra {
        let key = keys_of(r, &ka);
        let mut matched = false;
        if let Some(key) = &key {
            for &j in index.get(&text(key)).map(|v| v.as_slice()).unwrap_or(&[]) {
                let s = &rb[j];
                if keys_of(s, &kb).as_ref() == Some(key) {
                    matched = true;
                    b_used[j] = true;
                    let mut p = pairs_of(r);
                    // b's key columns under a different name are the same values
                    p.extend(pairs_of(s).into_iter().filter(|(k0, _)| !renamed(k0)));
                    out.push(fill(p));
                }
            }
        }
        if !matched && (mode == "Left" || mode == "Outer") {
            out.push(fill(pairs_of(r)));
        }
    }
    if mode == "Right" || mode == "Outer" {
        for (j, s) in rb.iter().enumerate() {
            if !b_used[j] {
                // the key goes in a's key columns
                let mut p: Vec<(Expr, Expr)> = pairs_of(s).into_iter().filter(|(k0, _)| !renamed(k0)).collect();
                if let Some(key) = keys_of(s, &kb) {
                    p.extend(ka.iter().cloned().zip(key));
                }
                out.push(fill(p));
            }
        }
    }
    let r = Expr::list(out);
    Some(if ds { c("Dataset", vec![r]) } else { r })
}

/// Map, Select, Total, Mean, Length, Normal and Part for associations and datasets.
pub fn list_like(k: &mut Kernel, name: &str, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    match name {
        "Map" if a.len() == 2 && is_assoc(&a[1]) => Ok(Some(map_values(k, &a[0], &a[1])?)),
        "Map" if a.len() == 2 && a[1].has_head("Dataset") => {
            let r = map_parts(k, &a[1].args()[0], &mut |k, x| k.apply(&a[0], vec![x.clone()]))?;
            Ok(Some(wrap_dataset(r)))
        }
        "Select" if a.len() == 2 && is_assoc(&a[0]) => {
            let mut out = Vec::new();
            for r in a[0].args() {
                if k.apply(&a[1], vec![r.args()[1].clone()])?.is_true() {
                    out.push(r.clone());
                }
            }
            Ok(Some(c("Association", out)))
        }
        "Select" | "SortBy" if a.len() == 2 && a[0].has_head("Dataset") => {
            let r = k.eval(&c(name, vec![a[0].args()[0].clone(), a[1].clone()]))?;
            Ok(Some(wrap_dataset(r)))
        }
        "Sort" | "ReverseSort" if a.len() == 1 && is_assoc(&a[0]) => {
            // by value, as Mathematica sorts associations
            let mut rs = a[0].args().to_vec();
            rs.sort_by(|x, y| crate::expr::order(&x.args()[1], &y.args()[1]));
            if name == "ReverseSort" {
                rs.reverse();
            }
            Ok(Some(c("Association", rs)))
        }
        "ReverseSort" if a.len() == 1 && a[0].is_list() => {
            let s = k.eval(&c("Sort", vec![a[0].clone()]))?;
            let mut v = s.args().to_vec();
            v.reverse();
            Ok(Some(Expr::list(v)))
        }
        "SortBy" if a.len() == 2 && is_assoc(&a[0]) => {
            let mut keyed = Vec::new();
            for r in a[0].args() {
                keyed.push((k.apply(&a[1], vec![r.args()[1].clone()])?, r.clone()));
            }
            keyed.sort_by(|x, y| crate::expr::order(&x.0, &y.0));
            Ok(Some(c("Association", keyed.into_iter().map(|p| p.1).collect())))
        }
        "Round" if a.len() == 2 => {
            // Round[x, a]: the nearest multiple of a
            let step = &a[1];
            if a[0].is_list() {
                return Ok(Some(Expr::list(a[0].args().iter().map(|x| c("Round", vec![x.clone(), step.clone()])).collect())));
            }
            match (crate::builtins::arith::nvalue(k, &a[0])?, crate::builtins::arith::nvalue(k, step)?) {
                (Some(x), Some(st)) if st > 0.0 => {
                    let m = (x / st).round();
                    if let Expr::Real(_) = step {
                        // decimals: round the printed digits too
                        let digits = (-st.log10().floor()).max(0.0) as i32;
                        let p = 10f64.powi(digits);
                        Ok(Some(Expr::Real(((m * st) * p).round() / p)))
                    } else {
                        Ok(Some(k.eval(&c("Times", vec![Expr::int(m as i64), step.clone()]))?))
                    }
                }
                _ => Ok(None),
            }
        }
        "Total" | "Mean" | "Max" | "Min" if a.len() == 1 && is_assoc(&a[0]) => Ok(Some(c(name, vec![Expr::list(values(&a[0]).unwrap())]))),
        "Length" if a.len() == 1 && a[0].has_head("Dataset") => Ok(Some(Expr::int(values(&a[0].args()[0]).map_or(0, |v| v.len()) as i64))),
        "Normal" if a.len() == 1 && (a[0].has_head("Dataset") || a[0].has_head("FittedModel")) => {
            if a[0].has_head("Dataset") {
                return Ok(Some(a[0].args()[0].clone()));
            }
            Ok(Some(super::fit::apply_model(k, &a[0].args()[0], &[Expr::string("BestFit")])?.unwrap_or(Expr::null())))
        }
        "Normal" if a.len() == 1 && is_assoc(&a[0]) => Ok(Some(Expr::list(a[0].args().to_vec()))),
        // the general Part knows associations; a Dataset's part is a Dataset
        // again when it is still a table
        "Part" if a.len() >= 2 && is_assoc(&a[0]) => Ok(crate::builtins::lists::get_part(&a[0], &a[1..])),
        "Part" if a.len() >= 2 && a[0].has_head("Dataset") => Ok(crate::builtins::lists::get_part(&a[0].args()[0], &a[1..]).map(wrap_dataset)),
        _ => Ok(None),
    }
}
