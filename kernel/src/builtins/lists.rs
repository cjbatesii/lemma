//! Lists and structural operations.

use super::{argc, argr, c};
use crate::eval::{Kernel, R};
use crate::expr::{order, Expr};
use crate::format;
use crate::num;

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

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    let a = e.args();
    Some(match name {
        "Length" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            Ok(Some(Expr::int(a[0].args().len() as i64)))
        }
        "Part" => part(k, e),
        "First" | "Last" | "Rest" | "Most" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            let x = &a[0];
            let v = x.args();
            if x.is_atom() || v.is_empty() {
                k.message(name, "nofirst", &format!("{} has zero length and no {} element.", format::standard(x), name.to_lowercase()));
                return Some(none());
            }
            // the first and last of an association are values, as in Mathematica
            let value = |r: &Expr| if x.has_head("Association") && r.args().len() == 2 { r.args()[1].clone() } else { r.clone() };
            Ok(Some(match name {
                "First" => value(&v[0]),
                "Last" => value(&v[v.len() - 1]),
                "Rest" => x.with_args(v[1..].to_vec()),
                _ => x.with_args(v[..v.len() - 1].to_vec()),
            }))
        }
        "Take" | "Drop" => take_drop(k, name == "Take", e),
        "Append" | "Prepend" => {
            if !argc(k, e, 2) || a[0].is_atom() {
                return Some(none());
            }
            let mut v = a[0].args().to_vec();
            if name == "Append" {
                v.push(a[1].clone());
            } else {
                v.insert(0, a[1].clone());
            }
            Ok(Some(a[0].with_args(v)))
        }
        "Join" => {
            if a.is_empty() {
                return Some(Ok(Some(Expr::list(vec![]))));
            }
            if a.iter().any(|x| x.is_atom()) {
                return Some(none());
            }
            let h = a[0].head();
            if a.iter().any(|x| x.head() != h) {
                k.message("Join", "heads", "Heads are expected to be the same.");
                return Some(none());
            }
            let v: Vec<Expr> = a.iter().flat_map(|x| x.args().iter().cloned()).collect();
            Ok(Some(Expr::new(h, v)))
        }
        "Reverse" => {
            if !argc(k, e, 1) || a[0].is_atom() {
                return Some(none());
            }
            let mut v = a[0].args().to_vec();
            v.reverse();
            Ok(Some(a[0].with_args(v)))
        }
        "Sort" => {
            if !argr(k, e, 1, 2) || a[0].is_atom() {
                return Some(none());
            }
            let mut v = a[0].args().to_vec();
            if a.len() == 1 {
                v.sort_by(order);
            } else {
                tri!(sort_with(k, &mut v, &a[1]));
            }
            Ok(Some(a[0].with_args(v)))
        }
        "SortBy" => {
            if !argc(k, e, 2) || a[0].is_atom() {
                return Some(none());
            }
            let mut keyed = Vec::new();
            for x in a[0].args() {
                keyed.push((tri!(k.apply(&a[1], vec![x.clone()])), x.clone()));
            }
            keyed.sort_by(|p, q| order(&p.0, &q.0).then_with(|| order(&p.1, &q.1)));
            Ok(Some(a[0].with_args(keyed.into_iter().map(|p| p.1).collect())))
        }
        "Union" | "Intersection" | "Complement" => set_ops(name, e),
        "DeleteDuplicates" => {
            if !argc(k, e, 1) || a[0].is_atom() {
                return Some(none());
            }
            let mut v: Vec<Expr> = Vec::new();
            let mut seen: std::collections::HashSet<Expr, crate::expr::FxBuild> = Default::default();
            for x in a[0].args() {
                if seen.insert(x.clone()) {
                    v.push(x.clone());
                }
            }
            Ok(Some(a[0].with_args(v)))
        }
        "Flatten" => {
            if !argr(k, e, 1, 2) || a[0].is_atom() {
                return Some(none());
            }
            let depth = match a.get(1) {
                Some(x) => match x.as_i64() {
                    Some(n) => n.max(0) as usize,
                    None if x.is_sym("Infinity") => usize::MAX,
                    None => return Some(none()),
                },
                None => usize::MAX,
            };
            let h = a[0].head();
            let mut out = Vec::new();
            flatten(&a[0], &h, depth, &mut out);
            Ok(Some(Expr::new(h, out)))
        }
        "Range" => range(k, e),
        "Array" => array(k, e),
        "ConstantArray" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            let dims: Vec<i64> = if a[1].is_list() { a[1].args().iter().filter_map(|x| x.as_i64()).collect() } else { a[1].as_i64().into_iter().collect() };
            if super::too_many(k, "ConstantArray", &dims) {
                return Some(none());
            }
            fn build(v: &Expr, d: &[i64]) -> Expr {
                if d.is_empty() {
                    return v.clone();
                }
                Expr::list((0..d[0].max(0)).map(|_| build(v, &d[1..])).collect())
            }
            Ok(Some(build(&a[0], &dims)))
        }
        "Map" => {
            if !argr(k, e, 2, 3) {
                return Some(none());
            }
            if a.len() == 3 {
                return Some(Ok(map_level(&a[0], &a[1], &a[2])));
            }
            if a[1].is_atom() {
                return Some(Ok(Some(a[1].clone())));
            }
            let v = a[1].args().iter().map(|x| Expr::new(a[0].clone(), vec![x.clone()])).collect();
            Ok(Some(a[1].with_args(v)))
        }
        "TakeDrop" => {
            // TakeDrop[list, n] = {Take[list, n], Drop[list, n]}
            if !argc(k, e, 2) || !a[0].is_list() {
                return Some(none());
            }
            let v = a[0].args();
            let n = match a[1].as_i64() {
                Some(n) if n.unsigned_abs() as usize <= v.len() => n,
                _ => {
                    k.message("TakeDrop", "take", "Cannot take that many elements.");
                    return Some(none());
                }
            };
            let cut = if n >= 0 { n as usize } else { v.len() - n.unsigned_abs() as usize };
            let (t, d) = if n >= 0 { (v[..cut].to_vec(), v[cut..].to_vec()) } else { (v[cut..].to_vec(), v[..cut].to_vec()) };
            Ok(Some(Expr::list(vec![Expr::list(t), Expr::list(d)])))
        }
        "MapThread" => {
            // MapThread[f, {{a1, a2}, {b1, b2}}] = {f[a1, b1], f[a2, b2]}
            if !argc(k, e, 2) || !a[1].is_list() || a[1].args().is_empty() || !a[1].args().iter().all(|l| l.is_list()) {
                return Some(none());
            }
            let lists = a[1].args();
            let n = lists[0].args().len();
            if lists.iter().any(|l| l.args().len() != n) {
                k.message("MapThread", "mptc", "The lists to thread over must all have the same length.");
                return Some(none());
            }
            Ok(Some(Expr::list((0..n).map(|i| Expr::new(a[0].clone(), lists.iter().map(|l| l.args()[i].clone()).collect())).collect())))
        }
        "Inner" => {
            // Inner[f, {a1, a2}, {b1, b2}, g] = g[f[a1, b1], f[a2, b2]]
            if !argr(k, e, 3, 4) || !a[1].is_list() || !a[2].is_list() || a[1].args().len() != a[2].args().len() {
                return Some(none());
            }
            let g = a.get(3).cloned().unwrap_or_else(|| Expr::sym("Plus"));
            Ok(Some(Expr::new(g, a[1].args().iter().zip(a[2].args()).map(|(x, y)| Expr::new(a[0].clone(), vec![x.clone(), y.clone()])).collect())))
        }
        "Split" | "SplitBy" => {
            // runs of neighbours that are the same (Split), pass a test
            // (Split[list, test]), or have the same f (SplitBy)
            if !argr(k, e, 1, 2) || !a[0].is_list() || (name == "SplitBy" && a.len() != 2) {
                return Some(none());
            }
            let items = a[0].args();
            let keys: Vec<Expr> = if name == "SplitBy" {
                let mut v = Vec::with_capacity(items.len());
                for x in items {
                    v.push(tri!(k.apply(&a[1], vec![x.clone()])));
                }
                v
            } else {
                items.to_vec()
            };
            let mut out: Vec<Vec<Expr>> = Vec::new();
            for (i, x) in items.iter().enumerate() {
                let same = if i == 0 {
                    false
                } else if name == "Split" && a.len() == 2 {
                    tri!(k.apply(&a[1], vec![items[i - 1].clone(), x.clone()])).is_true()
                } else {
                    keys[i - 1] == keys[i]
                };
                if same {
                    out.last_mut().unwrap().push(x.clone());
                } else {
                    out.push(vec![x.clone()]);
                }
            }
            Ok(Some(Expr::list(out.into_iter().map(Expr::list).collect())))
        }
        "MapIndexed" => {
            if !argc(k, e, 2) || a[1].is_atom() {
                return Some(none());
            }
            let v = a[1]
                .args()
                .iter()
                .enumerate()
                .map(|(i, x)| Expr::new(a[0].clone(), vec![x.clone(), Expr::list(vec![Expr::int(i as i64 + 1)])]))
                .collect();
            Ok(Some(a[1].with_args(v)))
        }
        "Apply" => {
            if !argr(k, e, 2, 3) {
                return Some(none());
            }
            if a[1].is_atom() {
                return Some(Ok(Some(a[1].clone())));
            }
            if a.len() == 3 {
                // f @@@ list: apply at level 1
                let v = a[1]
                    .args()
                    .iter()
                    .map(|x| if x.is_atom() { x.clone() } else { Expr::new(a[0].clone(), x.args().to_vec()) })
                    .collect();
                return Some(Ok(Some(a[1].with_args(v))));
            }
            Ok(Some(Expr::new(a[0].clone(), a[1].args().to_vec())))
        }
        "Pick" => {
            // Pick[list, sel] keeps the elements where sel is True; Pick[list, sel, patt]
            // where sel matches patt. Nested lists are picked in step.
            if !argr(k, e, 2, 3) {
                return Some(Ok(None));
            }
            let patt = a.get(2).cloned().unwrap_or_else(|| Expr::sym("True"));
            match pick(k, &a[0], &a[1], &patt) {
                Ok(Some(v)) => Ok(Some(v)),
                Ok(None) => {
                    k.message("Pick", "incomp", "The list and the selector do not have the same shape.");
                    Ok(None)
                }
                Err(f) => Err(f),
            }
        }
        "Select" => {
            if !argr(k, e, 2, 3) || a[0].is_atom() {
                return Some(none());
            }
            let limit = a.get(2).and_then(|x| x.as_i64()).map(|n| n.max(0) as usize).unwrap_or(usize::MAX);
            let mut out = Vec::new();
            for x in a[0].args() {
                if out.len() >= limit {
                    break;
                }
                if tri!(k.apply(&a[1], vec![x.clone()])).is_true() {
                    out.push(x.clone());
                }
            }
            Ok(Some(a[0].with_args(out)))
        }
        "Cases" | "DeleteCases" | "Count" => cases(k, name, e),
        "MemberQ" | "FreeQ" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            let found = if name == "MemberQ" {
                let mut f = false;
                for x in a[0].args() {
                    if tri!(k.matches(&a[1], x)) {
                        f = true;
                        break;
                    }
                }
                f
            } else {
                tri!(contains_match(k, &a[0], &a[1]))
            };
            Ok(Some(Expr::boolean(if name == "MemberQ" { found } else { !found })))
        }
        "Position" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            let mut out = Vec::new();
            tri!(positions(k, &a[0], &a[1], &mut Vec::new(), &mut out));
            Ok(Some(Expr::list(out)))
        }
        "Total" => {
            if !argr(k, e, 1, 2) || a[0].is_atom() {
                return Some(none());
            }
            if a.len() == 2 {
                // Total[list, n]: down n levels; Total[list, Infinity]: everything
                let n = if a[1].is_sym("Infinity") { i64::MAX } else { match a[1].as_i64() { Some(n) if n >= 1 => n, _ => return Some(none()) } };
                if n > 1 {
                    let flat = tri!(k.eval(&c("Flatten", vec![a[0].clone(), Expr::int(1)])));
                    if flat == a[0] {
                        return Some(Ok(Some(c("Plus", a[0].args().to_vec()))));
                    }
                    let rest = if n == i64::MAX { a[1].clone() } else { Expr::int(n - 1) };
                    return Some(Ok(Some(c("Total", vec![flat, rest]))));
                }
            }
            Ok(Some(c("Plus", a[0].args().to_vec())))
        }
        "Mean" => {
            if !argc(k, e, 1) || a[0].is_atom() || a[0].args().is_empty() {
                return Some(none());
            }
            let n = a[0].args().len() as i64;
            Ok(Some(c("Times", vec![c("Plus", a[0].args().to_vec()), c("Power", vec![Expr::int(n), Expr::int(-1)])])))
        }
        "Accumulate" => {
            if !argc(k, e, 1) || a[0].is_atom() {
                return Some(none());
            }
            let mut acc: Option<Expr> = None;
            let mut out = Vec::new();
            for x in a[0].args() {
                let v = match acc {
                    None => x.clone(),
                    Some(p) => tri!(k.eval(&c("Plus", vec![p, x.clone()]))),
                };
                out.push(v.clone());
                acc = Some(v);
            }
            Ok(Some(a[0].with_args(out)))
        }
        "Differences" => {
            if !argr(k, e, 1, 2) || a[0].is_atom() {
                return Some(none());
            }
            if a.len() == 2 {
                // Differences[list, n]: the n-th differences
                return Some(match a[1].as_i64() {
                    Some(0) => Ok(Some(a[0].clone())),
                    Some(n) if n >= 1 => {
                        let once = tri!(k.eval(&c("Differences", vec![a[0].clone()])));
                        Ok(Some(c("Differences", vec![once, Expr::int(n - 1)])))
                    }
                    _ => return Some(none()),
                });
            }
            let v = a[0].args();
            let out = v.windows(2).map(|w| c("Plus", vec![w[1].clone(), c("Times", vec![Expr::int(-1), w[0].clone()])])).collect();
            Ok(Some(a[0].with_args(out)))
        }
        "Fold" | "FoldList" => {
            if !argr(k, e, 2, 3) {
                return Some(none());
            }
            let (mut acc, list) = if a.len() == 3 {
                (a[1].clone(), a[2].clone())
            } else {
                if a[1].is_atom() || a[1].args().is_empty() {
                    return Some(none());
                }
                (a[1].args()[0].clone(), a[1].with_args(a[1].args()[1..].to_vec()))
            };
            let mut out = vec![acc.clone()];
            for x in list.args() {
                acc = tri!(k.apply(&a[0], vec![acc, x.clone()]));
                if name == "FoldList" {
                    out.push(acc.clone());
                }
            }
            Ok(Some(if name == "Fold" { acc } else { Expr::list(out) }))
        }
        "Nest" | "NestList" => {
            if !argc(k, e, 3) {
                return Some(none());
            }
            let n = match a[2].as_i64() {
                Some(n) if n >= 0 => n,
                _ => return Some(none()),
            };
            let mut x = a[1].clone();
            let mut out = vec![x.clone()];
            for _ in 0..n {
                tri!(k.check_abort());
                x = tri!(k.apply(&a[0], vec![x]));
                if name == "NestList" {
                    out.push(x.clone());
                }
            }
            Ok(Some(if name == "Nest" { x } else { Expr::list(out) }))
        }
        "NestWhile" | "NestWhileList" => {
            if !argr(k, e, 3, 4) {
                return Some(none());
            }
            let max = a.get(3).and_then(|x| x.as_i64()).unwrap_or(i64::MAX);
            let mut x = a[1].clone();
            let mut out = vec![x.clone()];
            let mut i = 0;
            while i < max && tri!(k.apply(&a[2], vec![x.clone()])).is_true() {
                tri!(k.check_abort());
                x = tri!(k.apply(&a[0], vec![x]));
                i += 1;
                if name == "NestWhileList" {
                    if super::too_many(k, name, &[out.len() as i64 + 1]) {
                        return Some(none());
                    }
                    out.push(x.clone());
                }
            }
            Ok(Some(if name == "NestWhileList" { Expr::list(out) } else { x }))
        }
        "FixedPoint" | "FixedPointList" => {
            if !argr(k, e, 2, 3) {
                return Some(none());
            }
            let max = a.get(2).and_then(|x| x.as_i64()).unwrap_or(65536);
            let mut x = a[1].clone();
            let mut out = vec![x.clone()];
            for _ in 0..max {
                tri!(k.check_abort());
                let y = tri!(k.apply(&a[0], vec![x.clone()]));
                let same = y == x;
                out.push(y.clone());
                x = y;
                if same {
                    break;
                }
            }
            Ok(Some(if name == "FixedPoint" { x } else { Expr::list(out) }))
        }
        "Partition" => {
            if !argr(k, e, 2, 3) || a[0].is_atom() {
                return Some(none());
            }
            let n = match a[1].as_i64() {
                Some(n) if n > 0 => n as usize,
                _ => return Some(none()),
            };
            let d = a.get(2).and_then(|x| x.as_i64()).map(|x| x.max(1) as usize).unwrap_or(n);
            let v = a[0].args();
            let mut out = Vec::new();
            let mut i = 0;
            while i + n <= v.len() {
                out.push(a[0].with_args(v[i..i + n].to_vec()));
                i += d;
            }
            Ok(Some(Expr::list(out)))
        }
        "Transpose" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            let m = &a[0];
            if !m.is_list() || m.args().is_empty() || !m.args().iter().all(|r| r.is_list()) {
                return Some(none());
            }
            let cols = m.args()[0].args().len();
            if m.args().iter().any(|r| r.args().len() != cols) {
                k.message("Transpose", "nmtx", "The rows of the matrix have different lengths.");
                return Some(none());
            }
            let out = (0..cols).map(|j| Expr::list(m.args().iter().map(|r| r.args()[j].clone()).collect())).collect();
            Ok(Some(Expr::list(out)))
        }
        "Dot" => dot(k, e),
        "Outer" => {
            if a.len() != 3 || !a[1].is_list() || !a[2].is_list() {
                return Some(none());
            }
            let out = a[1]
                .args()
                .iter()
                .map(|x| Expr::list(a[2].args().iter().map(|y| Expr::new(a[0].clone(), vec![x.clone(), y.clone()])).collect()))
                .collect();
            Ok(Some(Expr::list(out)))
        }
        "Thread" => {
            if !argc(k, e, 1) || a[0].is_atom() {
                return Some(none());
            }
            let f = &a[0];
            match f.args().iter().filter(|x| x.is_list()).map(|x| x.args().len()).next() {
                None => Ok(Some(f.clone())),
                Some(l) => {
                    if f.args().iter().any(|x| x.is_list() && x.args().len() != l) {
                        k.message("Thread", "tdlen", "Objects of unequal length cannot be combined.");
                        return Some(none());
                    }
                    let out = (0..l)
                        .map(|i| f.with_args(f.args().iter().map(|x| if x.is_list() { x.args()[i].clone() } else { x.clone() }).collect()))
                        .collect();
                    Ok(Some(Expr::list(out)))
                }
            }
        }
        "Riffle" => {
            if !argc(k, e, 2) || a[0].is_atom() {
                return Some(none());
            }
            let v = a[0].args();
            let mut out = Vec::new();
            for (i, x) in v.iter().enumerate() {
                out.push(x.clone());
                if i + 1 < v.len() {
                    let sep = if a[1].is_list() { a[1].args().get(i).cloned().unwrap_or_else(Expr::null) } else { a[1].clone() };
                    out.push(sep);
                }
            }
            Ok(Some(a[0].with_args(out)))
        }
        "Tuples" if a.len() == 1 && a[0].is_list() && a[0].args().iter().all(|l| l.is_list()) => {
            // Tuples[{{a, b}, {c, d}}]: one element from each list
            let total: f64 = a[0].args().iter().map(|l| l.args().len() as f64).product();
            if total > 5_000_000.0 {
                k.message("Tuples", "toomany", "Too many tuples.");
                return Some(none());
            }
            let mut out: Vec<Vec<Expr>> = vec![vec![]];
            for l in a[0].args() {
                let mut next = Vec::with_capacity(out.len() * l.args().len());
                for t in &out {
                    for x in l.args() {
                        let mut t2 = t.clone();
                        t2.push(x.clone());
                        next.push(t2);
                    }
                }
                out = next;
            }
            Ok(Some(Expr::list(out.into_iter().map(Expr::list).collect())))
        }
        "Tuples" => {
            if !argc(k, e, 2) || a[0].is_atom() {
                return Some(none());
            }
            let n = match a[1].as_i64() {
                Some(n) if n >= 0 => n as usize,
                _ => return Some(none()),
            };
            let items = a[0].args();
            let total = (items.len() as f64).powi(n as i32);
            if total > 5_000_000.0 {
                k.message("Tuples", "toomany", "Too many tuples.");
                return Some(none());
            }
            let mut out: Vec<Vec<Expr>> = vec![vec![]];
            for _ in 0..n {
                let mut next = Vec::new();
                for t in &out {
                    for x in items {
                        let mut t2 = t.clone();
                        t2.push(x.clone());
                        next.push(t2);
                    }
                }
                out = next;
            }
            Ok(Some(Expr::list(out.into_iter().map(Expr::list).collect())))
        }
        "Subsets" => {
            if !argr(k, e, 1, 2) || a[0].is_atom() {
                return Some(none());
            }
            let items = a[0].args();
            let n = items.len();
            // sizes: all; Subsets[s, k] up to k; {k} exactly k; {kmin, kmax}
            let (lo, hi) = match a.get(1) {
                None => (0, n),
                Some(x) if x.is_sym("All") => (0, n),
                Some(x) => match (x.as_i64(), x.is_list().then(|| x.args().iter().map(|t| t.as_i64()).collect::<Option<Vec<_>>>()).flatten()) {
                    (Some(m), _) if m >= 0 => (0, (m as usize).min(n)),
                    (_, Some(v)) if v.len() == 1 && v[0] >= 0 => (v[0] as usize, v[0] as usize),
                    (_, Some(v)) if v.len() == 2 && v[0] >= 0 && v[1] >= 0 => (v[0] as usize, v[1] as usize),
                    _ => return Some(none()),
                },
            };
            // count first, so a huge request gives a message
            let mut total: f64 = 0.0;
            for size in lo..=hi.min(n) {
                total += (0..size).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64);
            }
            if total > 5_000_000.0 {
                k.message("Subsets", "toomany", "Too many subsets.");
                return Some(none());
            }
            let mut out = Vec::new();
            for size in lo..=hi.min(n) {
                // combinations of this size in lexicographic order of positions
                let mut idx: Vec<usize> = (0..size).collect();
                loop {
                    out.push(Expr::list(idx.iter().map(|&j| items[j].clone()).collect()));
                    let mut i = size;
                    while i > 0 && idx[i - 1] == n - size + i - 1 {
                        i -= 1;
                    }
                    if i == 0 {
                        break;
                    }
                    idx[i - 1] += 1;
                    for j in i..size {
                        idx[j] = idx[j - 1] + 1;
                    }
                }
            }
            Ok(Some(Expr::list(out)))
        }
        "Permutations" => {
            if !argc(k, e, 1) || a[0].is_atom() {
                return Some(none());
            }
            let items = a[0].args().to_vec();
            if items.len() > 9 {
                k.message("Permutations", "toomany", "Too many permutations.");
                return Some(none());
            }
            let mut out = Vec::new();
            let mut seen = std::collections::HashSet::new();
            permute(&items, &mut vec![], &mut vec![false; items.len()], &mut out, &mut seen);
            Ok(Some(Expr::list(out)))
        }
        "LeafCount" => {
            fn lc(e: &Expr) -> i64 {
                match e {
                    Expr::Fn(n) => lc(&n.head) + n.args.iter().map(lc).sum::<i64>(),
                    Expr::Rat(_) => 3,
                    _ => 1,
                }
            }
            if !argc(k, e, 1) {
                return Some(none());
            }
            Ok(Some(Expr::int(lc(&a[0]))))
        }
        "Depth" => {
            fn d(e: &Expr) -> i64 {
                match e {
                    Expr::Fn(n) => 1 + n.args.iter().map(d).max().unwrap_or(0),
                    _ => 1,
                }
            }
            if !argc(k, e, 1) {
                return Some(none());
            }
            Ok(Some(Expr::int(d(&a[0]))))
        }
        _ => return None,
    })
}

fn permute(items: &[Expr], cur: &mut Vec<Expr>, used: &mut Vec<bool>, out: &mut Vec<Expr>, seen: &mut std::collections::HashSet<Expr>) {
    if cur.len() == items.len() {
        let l = Expr::list(cur.clone());
        if seen.insert(l.clone()) {
            out.push(l);
        }
        return;
    }
    for i in 0..items.len() {
        if !used[i] {
            used[i] = true;
            cur.push(items[i].clone());
            permute(items, cur, used, out, seen);
            cur.pop();
            used[i] = false;
        }
    }
}

fn flatten(e: &Expr, h: &Expr, depth: usize, out: &mut Vec<Expr>) {
    for x in e.args() {
        if depth > 0 && matches!(x, Expr::Fn(n) if n.head == *h) {
            flatten(x, h, depth - 1, out);
        } else {
            out.push(x.clone());
        }
    }
}

/// Stable merge sort with a user ordering function (Sort[list, p]).
fn sort_with(k: &mut Kernel, v: &mut Vec<Expr>, p: &Expr) -> R<()> {
    if v.len() <= 1 {
        return Ok(());
    }
    let mid = v.len() / 2;
    let mut right = v.split_off(mid);
    sort_with(k, v, p)?;
    sort_with(k, &mut right, p)?;
    let left = std::mem::take(v);
    let (mut i, mut j) = (0, 0);
    while i < left.len() && j < right.len() {
        // take from the right only when p[left, right] says they are out of order
        if k.apply(p, vec![left[i].clone(), right[j].clone()])?.is_false() {
            v.push(right[j].clone());
            j += 1;
        } else {
            v.push(left[i].clone());
            i += 1;
        }
    }
    v.extend_from_slice(&left[i..]);
    v.extend_from_slice(&right[j..]);
    Ok(())
}

fn set_ops(name: &str, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.is_empty() || a.iter().any(|x| x.is_atom()) {
        return Ok(None);
    }
    let h = a[0].head();
    let mut v: Vec<Expr> = match name {
        "Union" => a.iter().flat_map(|x| x.args().iter().cloned()).collect(),
        "Intersection" => a[0].args().iter().filter(|x| a[1..].iter().all(|l| l.args().contains(x))).cloned().collect(),
        _ => a[0].args().iter().filter(|x| !a[1..].iter().any(|l| l.args().contains(x))).cloned().collect(),
    };
    v.sort_by(order);
    v.dedup();
    Ok(Some(Expr::new(h, v)))
}

fn cases(k: &mut Kernel, name: &str, e: &Expr) -> R<Option<Expr>> {
    if !argr(k, e, 2, 3) {
        return Ok(None);
    }
    let a = e.args();
    if a[0].is_atom() {
        return Ok(None);
    }
    let pat = &a[1];
    let is_rule = (pat.has_head("Rule") || pat.has_head("RuleDelayed")) && pat.args().len() == 2 && name == "Cases";
    let mut out = Vec::new();
    let mut count = 0i64;
    // a level specification: n, {n}, {m, n}, Infinity
    if a.len() == 3 && name != "DeleteCases" {
        let lv = |x: &Expr| -> Option<usize> {
            if x.is_sym("Infinity") {
                Some(usize::MAX)
            } else {
                x.as_i64().filter(|&v| v >= 0).map(|v| v as usize)
            }
        };
        let (lo, hi) = match (lv(&a[2]), a[2].is_list()) {
            (Some(n), _) => (1, n),
            (None, true) if a[2].args().len() == 1 => match lv(&a[2].args()[0]) {
                Some(n) => (n, n),
                None => return Ok(None),
            },
            (None, true) if a[2].args().len() == 2 => match (lv(&a[2].args()[0]), lv(&a[2].args()[1])) {
                (Some(m), Some(n)) => (m, n),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        fn walk(k: &mut Kernel, e: &Expr, depth: usize, lo: usize, hi: usize, f: &mut dyn FnMut(&mut Kernel, &Expr) -> R<()>) -> R<()> {
            if depth < hi {
                for x in e.args() {
                    walk(k, x, depth + 1, lo, hi, f)?;
                }
            }
            if depth >= lo && depth <= hi {
                f(k, e)?;
            }
            Ok(())
        }
        let mut visit = |k: &mut Kernel, x: &Expr| -> R<()> {
            if is_rule {
                if let Some(v) = k.apply_rule(pat, x)? {
                    out.push(v);
                }
            } else if k.matches(pat, x)? {
                if name == "Cases" {
                    out.push(x.clone());
                } else {
                    count += 1;
                }
            }
            Ok(())
        };
        walk(k, &a[0], 0, lo, hi, &mut visit)?;
        return Ok(Some(if name == "Count" { Expr::int(count) } else { Expr::list(out) }));
    }
    for x in a[0].args() {
        if is_rule {
            if let Some(v) = k.apply_rule(pat, x)? {
                out.push(v);
            }
            continue;
        }
        let m = k.matches(pat, x)?;
        match name {
            "Cases" if m => out.push(x.clone()),
            "DeleteCases" if !m => out.push(x.clone()),
            "Count" if m => count += 1,
            _ => {}
        }
    }
    if name == "Count" {
        return Ok(Some(Expr::int(count)));
    }
    Ok(Some(if name == "DeleteCases" { a[0].with_args(out) } else { Expr::list(out) }))
}

fn contains_match(k: &mut Kernel, e: &Expr, p: &Expr) -> R<bool> {
    if k.matches(p, e)? {
        return Ok(true);
    }
    if let Expr::Fn(n) = e {
        if contains_match(k, &n.head, p)? {
            return Ok(true);
        }
        for a in &n.args {
            if contains_match(k, a, p)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn positions(k: &mut Kernel, e: &Expr, p: &Expr, path: &mut Vec<i64>, out: &mut Vec<Expr>) -> R<()> {
    if k.matches(p, e)? {
        out.push(Expr::list(path.iter().map(|&i| Expr::int(i)).collect()));
    }
    if let Expr::Fn(n) = e {
        for (i, a) in n.args.iter().enumerate() {
            path.push(i as i64 + 1);
            positions(k, a, p, path, out)?;
            path.pop();
        }
    }
    Ok(())
}

/// Map[f, expr, {n}] maps at exactly level n.
fn map_level(f: &Expr, e: &Expr, level: &Expr) -> Option<Expr> {
    let n = if level.is_list() && level.args().len() == 1 { level.args()[0].as_i64() } else { level.as_i64() };
    let n = match n {
        Some(n) if n >= 0 => n as usize,
        _ => return None,
    };
    fn go(f: &Expr, e: &Expr, n: usize) -> Expr {
        if n == 0 {
            return Expr::new(f.clone(), vec![e.clone()]);
        }
        match e {
            Expr::Fn(x) => Expr::new(x.head.clone(), x.args.iter().map(|a| go(f, a, n - 1)).collect()),
            _ => e.clone(),
        }
    }
    Some(go(f, e, n))
}

fn range(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    if !argr(k, e, 1, 3) {
        return Ok(None);
    }
    let a = e.args();
    if !a.iter().all(|x| x.is_number()) {
        return Ok(None);
    }
    let (min, max, step) = match a.len() {
        1 => (Expr::int(1), a[0].clone(), Expr::int(1)),
        2 => (a[0].clone(), a[1].clone(), Expr::int(1)),
        _ => (a[0].clone(), a[1].clone(), a[2].clone()),
    };
    if num::is_zero(&step) {
        k.message("Range", "range", "Range step cannot be zero.");
        return Ok(None);
    }
    let span = num::div(&num::sub(&max, &min), &step);
    let n = match num::floor(&span) {
        Some(n) => num::ib_to_i64(&n).unwrap_or(i64::MAX - 1) + 1,
        None => return Ok(None),
    };
    if n > 50_000_000 {
        k.message("Range", "toolong", "Range is too long.");
        return Ok(None);
    }
    let mut out = Vec::with_capacity(n.max(0) as usize);
    let mut v = min;
    for _ in 0..n.max(0) {
        out.push(v.clone());
        v = num::add(&v, &step);
    }
    Ok(Some(Expr::list(out)))
}

fn array(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    if !argr(k, e, 2, 3) {
        return Ok(None);
    }
    let a = e.args();
    let dims: Vec<i64> = if a[1].is_list() { a[1].args().iter().filter_map(|x| x.as_i64()).collect() } else { a[1].as_i64().into_iter().collect() };
    let start = a.get(2).and_then(|x| x.as_i64()).unwrap_or(1);
    if super::too_many(k, "Array", &dims) {
        return Ok(None);
    }
    fn build(f: &Expr, d: &[i64], idx: &mut Vec<Expr>, start: i64) -> Expr {
        if d.is_empty() {
            return Expr::new(f.clone(), idx.clone());
        }
        let mut out = Vec::new();
        for i in 0..d[0].max(0) {
            idx.push(Expr::int(start + i));
            out.push(build(f, &d[1..], idx, start));
            idx.pop();
        }
        Expr::list(out)
    }
    Ok(Some(build(&a[0], &dims, &mut vec![], start)))
}

fn take_drop(k: &mut Kernel, take: bool, e: &Expr) -> R<Option<Expr>> {
    let name = if take { "Take" } else { "Drop" };
    if !argc(k, e, 2) {
        return Ok(None);
    }
    let a = e.args();
    if a[0].is_atom() {
        return Ok(None);
    }
    let v = a[0].args();
    let len = v.len() as i64;
    let (from, to) = match &a[1] {
        Expr::Int(_) => {
            let n = a[1].as_i64().unwrap_or(0);
            if n >= 0 {
                (1, n)
            } else {
                (len + n + 1, len)
            }
        }
        x if x.is_list() && (x.args().len() == 1 || x.args().len() == 2) => {
            let p = |y: &Expr| y.as_i64().map(|i| if i < 0 { len + i + 1 } else { i });
            let f = p(&x.args()[0]);
            let t = if x.args().len() == 2 { p(&x.args()[1]) } else { f };
            match (f, t) {
                (Some(f), Some(t)) => (f, t),
                _ => return Ok(None),
            }
        }
        x if x.is_sym("All") => (1, len),
        _ => return Ok(None),
    };
    if from < 1 || to > len || to < from - 1 {
        k.message(name, "take", &format!("Cannot {} positions {} through {} in {}.", name.to_lowercase(), from, to, format::standard(&a[0])));
        return Ok(None);
    }
    let (f, t) = (from as usize - 1, to.max(from - 1) as usize);
    let out: Vec<Expr> = if take { v[f..t].to_vec() } else { v[..f].iter().chain(v[t..].iter()).cloned().collect() };
    Ok(Some(a[0].with_args(out)))
}

/// Resolve one Part index against an expression's arguments (1-based).
fn part_index(len: usize, i: &Expr) -> Option<Vec<usize>> {
    if i.is_sym("All") {
        return Some((1..=len).collect());
    }
    if let Some(n) = i.as_i64() {
        let n = if n < 0 { len as i64 + n + 1 } else { n };
        if n < 0 || n > len as i64 {
            return None;
        }
        return Some(vec![n as usize]);
    }
    if i.is_list() {
        let mut v = Vec::new();
        for x in i.args() {
            v.extend(part_index(len, x)?);
        }
        return Some(v);
    }
    if i.has_head("Span") && i.args().len() == 2 {
        // each end of a span is a single position, never a list
        if i.args().iter().any(|x| x.is_list()) {
            return None;
        }
        let f = *part_index(len, &i.args()[0])?.first()?;
        let t = if i.args()[1].is_sym("All") { len } else { *part_index(len, &i.args()[1])?.first()? };
        return Some((f..=t).collect());
    }
    // a ;; b ;; step, the step possibly negative (-1 ;; 1 ;; -1 reverses)
    if i.has_head("Span") && i.args().len() == 3 {
        if i.args().iter().any(|x| x.is_list()) {
            return None;
        }
        let step = i.args()[2].as_i64().filter(|s| *s != 0)?;
        let end = |x: &Expr, all: usize| -> Option<usize> { if x.is_sym("All") { Some(all) } else { part_index(len, x)?.first().copied() } };
        // ;; ;; -1 is Span[1, All, -1]: with a negative step the defaults swap ends
        let whole_back = step < 0 && i.args()[0].as_i64() == Some(1) && i.args()[1].is_sym("All");
        let f = if whole_back { len } else { end(&i.args()[0], len)? };
        let t = end(&i.args()[1], if step > 0 { len } else { 1 })?;
        if f == 0 || t == 0 {
            return None;
        }
        let (mut v, mut out) = (f as i64, Vec::new());
        while (step > 0 && v <= t as i64) || (step < 0 && v >= t as i64) {
            out.push(v as usize);
            v += step;
        }
        return Some(out);
    }
    None
}

pub fn get_part(e: &Expr, idx: &[Expr]) -> Option<Expr> {
    if idx.is_empty() {
        return Some(e.clone());
    }
    let i = &idx[0];
    if e.has_head("Association") {
        return assoc_part(e, i, &idx[1..]);
    }
    let len = e.args().len();
    let single = i.as_i64().is_some();
    let ps = part_index(len, i)?;
    if single {
        let p = ps[0];
        if p == 0 {
            return get_part(&e.head(), &idx[1..]);
        }
        if e.is_atom() {
            return None;
        }
        return get_part(&e.args()[p - 1], &idx[1..]);
    }
    if e.is_atom() {
        return None;
    }
    let mut out = Vec::new();
    for p in ps {
        if p == 0 {
            return None;
        }
        out.push(get_part(&e.args()[p - 1], &idx[1..])?);
    }
    Some(e.with_args(out))
}

/// Part of an association: a["k"], a[[Key[k]]], a[[{"k1", "k2"}]], or by
/// position, where a[[1]] is the first value (not the rule) and a[[All]],
/// a[[1 ;; 2]] keep the keys.
fn assoc_part(e: &Expr, i: &Expr, rest: &[Expr]) -> Option<Expr> {
    let rules = e.args();
    let by_key = |k: &Expr| rules.iter().find(|r| r.args().len() == 2 && r.args()[0] == *k).map(|r| r.args()[1].clone());
    let key_of = |x: &Expr| -> Option<Expr> {
        match x {
            Expr::Str(_) => Some(x.clone()),
            _ if x.has_head("Key") && x.args().len() == 1 => Some(x.args()[0].clone()),
            _ => None,
        }
    };
    if let Some(k) = key_of(i) {
        return get_part(&by_key(&k)?, rest);
    }
    if i.is_list() && !i.args().is_empty() && i.args().iter().all(|x| key_of(x).is_some()) {
        let mut out = Vec::new();
        for x in i.args() {
            let k = key_of(x)?;
            out.push(Expr::call("Rule", vec![k.clone(), get_part(&by_key(&k)?, rest)?]));
        }
        return Some(e.with_args(out));
    }
    if let Some(n) = i.as_i64() {
        let p = *part_index(rules.len(), i)?.first()?;
        if p == 0 || n == 0 {
            return None;
        }
        return get_part(rules.get(p - 1)?.args().get(1)?, rest);
    }
    let ps = part_index(rules.len(), i)?;
    let mut out = Vec::new();
    for p in ps {
        let r = rules.get(p.checked_sub(1)?)?;
        out.push(Expr::call("Rule", vec![r.args()[0].clone(), get_part(&r.args()[1], rest)?]));
    }
    Some(e.with_args(out))
}

pub fn set_part(e: &Expr, idx: &[Expr], v: &Expr) -> Option<Expr> {
    if idx.is_empty() {
        return Some(v.clone());
    }
    if e.is_atom() {
        return None;
    }
    let ps = part_index(e.args().len(), &idx[0])?;
    let mut args = e.args().to_vec();
    // x[[{1,3}]] = {a, b} assigns elementwise
    let elementwise = idx.len() == 1 && idx[0].is_list() && v.is_list() && v.args().len() == ps.len();
    for (j, p) in ps.into_iter().enumerate() {
        if p == 0 {
            return None;
        }
        let val = if elementwise { &v.args()[j] } else { v };
        args[p - 1] = set_part(&args[p - 1], &idx[1..], val)?;
    }
    Some(e.with_args(args))
}

fn part(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() < 2 {
        return Ok(a.first().cloned());
    }
    match get_part(&a[0], &a[1..]) {
        Some(v) => Ok(Some(v)),
        None => {
            if a[1..].iter().all(|x| x.is_number() || x.is_sym("All") || x.is_list() || x.has_head("Span") || x.as_str().is_some() || x.has_head("Key")) {
                k.message(
                    "Part",
                    "partw",
                    &format!("Part {} of {} does not exist.", format::standard(&Expr::list(a[1..].to_vec())), format::standard(&a[0])),
                );
            }
            Ok(None)
        }
    }
}

fn dims(e: &Expr) -> Vec<usize> {
    let mut d = Vec::new();
    let mut cur = e;
    while cur.is_list() {
        d.push(cur.args().len());
        if cur.args().is_empty() {
            break;
        }
        cur = &cur.args()[0];
    }
    d
}

fn dot(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() > 2 {
        // a.b.c: multiply from the left
        let mut acc = a[0].clone();
        for x in &a[1..] {
            match dot(k, &c("Dot", vec![acc.clone(), x.clone()]))? {
                Some(v) => acc = v,
                None => return Ok(None),
            }
        }
        return Ok(Some(acc));
    }
    if a.len() != 2 {
        return Ok(None);
    }
    let (x, y) = (&a[0], &a[1]);
    let (dx, dy) = (dims(x), dims(y));
    let inner = |k: &mut Kernel, u: &[Expr], v: &[Expr]| -> R<Expr> {
        let terms: Vec<Expr> = u.iter().zip(v).map(|(p, q)| c("Times", vec![p.clone(), q.clone()])).collect();
        k.eval(&c("Plus", terms))
    };
    let cols = |y: &Expr, n: usize| -> Vec<Vec<Expr>> { (0..n).map(|j| y.args().iter().map(|r| r.args()[j].clone()).collect()).collect() };
    match (dx.len(), dy.len()) {
        (1, 1) if dx[0] == dy[0] => Ok(Some(inner(k, x.args(), y.args())?)),
        (2, 1) if dx[1] == dy[0] => {
            let mut out = Vec::new();
            for r in x.args() {
                out.push(inner(k, r.args(), y.args())?);
            }
            Ok(Some(Expr::list(out)))
        }
        (1, 2) if dx[0] == dy[0] => {
            let mut out = Vec::new();
            for col in cols(y, dy[1]) {
                out.push(inner(k, x.args(), &col)?);
            }
            Ok(Some(Expr::list(out)))
        }
        (2, 2) if dx[1] == dy[0] => {
            let cs = cols(y, dy[1]);
            let mut out = Vec::new();
            for r in x.args() {
                let mut row = Vec::new();
                for col in &cs {
                    row.push(inner(k, r.args(), col)?);
                }
                out.push(Expr::list(row));
            }
            Ok(Some(Expr::list(out)))
        }
        (p, q) if p >= 1 && q >= 1 => {
            k.message("Dot", "dotsh", "Tensors have incompatible shapes.");
            Ok(None)
        }
        _ => Ok(None),
    }
}

/// The elements of `list` whose counterpart in `sel` matches `patt`.
fn pick(k: &mut Kernel, list: &Expr, sel: &Expr, patt: &Expr) -> R<Option<Expr>> {
    if k.matches(patt, sel)? {
        return Ok(Some(list.clone()));
    }
    if !(list.is_list() && sel.is_list()) || list.args().len() != sel.args().len() {
        return Ok(if sel.is_list() { None } else { Some(Expr::call("Sequence", vec![])) });
    }
    let mut out = Vec::new();
    for (x, s) in list.args().iter().zip(sel.args()) {
        if k.matches(patt, s)? {
            out.push(x.clone());
        } else if s.is_list() {
            match pick(k, x, s, patt)? {
                Some(v) => out.push(v),
                None => return Ok(None),
            }
        }
    }
    Ok(Some(Expr::list(out)))
}
