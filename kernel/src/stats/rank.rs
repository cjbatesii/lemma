//! Ranking and reshaping lists, associations and Datasets:
//! TakeLargest, TakeSmallest, TakeLargestBy, TakeSmallestBy, MaximalBy,
//! MinimalBy, CountDistinct, Ordering, Rescale, AssociationMap and Merge.

use super::assoc::{apply_key_or_fn, is_assoc, make, wrap_dataset};
use crate::builtins::c;
use crate::eval::{Kernel, R};
use crate::expr::{order, Expr, FxBuild};

pub const NAMES: &[&str] = &["TakeLargest", "TakeSmallest", "TakeLargestBy", "TakeSmallestBy", "MaximalBy", "MinimalBy", "CountDistinct", "Ordering", "Rescale", "AssociationMap", "Merge"];

/// The number a value ranks by: numbers, and dates by their time. Other
/// values (Missing[], strings) are left out of a ranking.
fn score(x: &Expr) -> Option<f64> {
    if let Some(d) = crate::stats::dates::date_of(x).filter(|_| x.has_head("DateObject")) {
        return Some(d.abs());
    }
    crate::num::num_f64(x).filter(|v| !v.is_nan())
}

/// The items of a list, association or Dataset, with their keys, and how to
/// put a selection of them back together.
enum Shape {
    List,
    Assoc,
    Dataset(Box<Shape>),
}

/// Items with their keys (None in a list).
type Items = Vec<(Option<Expr>, Expr)>;

fn items(e: &Expr) -> Option<(Shape, Items)> {
    if e.has_head("Dataset") && e.args().len() == 1 {
        let (s, v) = items(&e.args()[0])?;
        return Some((Shape::Dataset(Box::new(s)), v));
    }
    if is_assoc(e) {
        return Some((Shape::Assoc, e.args().iter().map(|r| (Some(r.args()[0].clone()), r.args()[1].clone())).collect()));
    }
    if e.is_list() {
        return Some((Shape::List, e.args().iter().map(|x| (None, x.clone())).collect()));
    }
    None
}

fn rebuild(s: &Shape, v: Vec<(Option<Expr>, Expr)>) -> Expr {
    match s {
        Shape::List => Expr::list(v.into_iter().map(|x| x.1).collect()),
        Shape::Assoc => make(v.into_iter().map(|(k, x)| (k.unwrap_or_else(Expr::null), x)).collect()),
        Shape::Dataset(inner) => wrap_dataset(rebuild(inner, v)),
    }
}

/// The n largest (or smallest) items, by value or by f of each value, largest
/// first; ties keep their order.
fn take_extreme(k: &mut Kernel, data: &Expr, f: Option<&Expr>, n: &Expr, largest: bool) -> R<Option<Expr>> {
    let n = match n.as_i64() {
        Some(n) if n >= 0 => n as usize,
        _ => return Ok(None),
    };
    let (shape, its) = match items(data) {
        Some(x) => x,
        None => return Ok(None),
    };
    let mut scored = Vec::with_capacity(its.len());
    for (i, it) in its.into_iter().enumerate() {
        let target = match f {
            Some(f) => apply_key_or_fn(k, f, &it.1)?,
            None => it.1.clone(),
        };
        if let Some(s) = score(&target) {
            scored.push((s, i, it));
        }
    }
    scored.sort_by(|a, b| if largest { b.0.total_cmp(&a.0) } else { a.0.total_cmp(&b.0) }.then(a.1.cmp(&b.1)));
    Ok(Some(rebuild(&shape, scored.into_iter().take(n).map(|x| x.2).collect())))
}

/// Every item whose f is largest (or smallest), in their original order.
fn extremal_by(k: &mut Kernel, data: &Expr, f: &Expr, largest: bool) -> R<Option<Expr>> {
    let (shape, its) = match items(data) {
        Some(x) => x,
        None => return Ok(None),
    };
    let mut scored = Vec::with_capacity(its.len());
    for it in its {
        let s = score(&apply_key_or_fn(k, f, &it.1)?);
        scored.push((s, it));
    }
    let best = scored.iter().filter_map(|x| x.0).fold(None, |m: Option<f64>, s| Some(match m {
        None => s,
        Some(m) => if largest { m.max(s) } else { m.min(s) },
    }));
    Ok(Some(rebuild(&shape, scored.into_iter().filter(|x| x.0.is_some() && x.0 == best).map(|x| x.1).collect())))
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    if !NAMES.contains(&name) {
        return None;
    }
    let a = e.args();
    Some((|| -> R<Option<Expr>> {
        match name {
            "TakeLargest" | "TakeSmallest" if a.len() == 2 => take_extreme(k, &a[0], None, &a[1], name == "TakeLargest"),
            "TakeLargestBy" | "TakeSmallestBy" if a.len() == 3 => take_extreme(k, &a[0], Some(&a[1]), &a[2], name == "TakeLargestBy"),
            "MaximalBy" | "MinimalBy" if a.len() == 2 => extremal_by(k, &a[0], &a[1], name == "MaximalBy"),
            "CountDistinct" if a.len() == 1 => {
                let v = match items(&a[0]) {
                    Some((Shape::List, v)) | Some((Shape::Dataset(_), v)) => v,
                    _ => return Ok(None),
                };
                let mut seen: std::collections::HashSet<&Expr, FxBuild> = Default::default();
                Ok(Some(Expr::int(v.iter().filter(|x| seen.insert(&x.1)).count() as i64)))
            }
            "Ordering" if (a.len() == 1 || a.len() == 2) && a[0].is_list() => {
                // positions that sort the list, ties in order
                let v = a[0].args();
                let mut idx: Vec<usize> = (0..v.len()).collect();
                idx.sort_by(|&i, &j| order(&v[i], &v[j]).then(i.cmp(&j)));
                let idx: Vec<usize> = match a.get(1).map(|n| (n.as_i64(), n.is_sym("All"))) {
                    None | Some((_, true)) => idx,
                    Some((Some(n), _)) if n >= 0 => idx.into_iter().take(n as usize).collect(),
                    Some((Some(n), _)) => {
                        let m = (-n) as usize;
                        idx[idx.len().saturating_sub(m)..].to_vec()
                    }
                    _ => return Ok(None),
                };
                Ok(Some(Expr::list(idx.into_iter().map(|i| Expr::int(i as i64 + 1)).collect())))
            }
            "Rescale" if !a.is_empty() && a.len() <= 3 => {
                // (x - min)/(max - min), or into {ymin, ymax}; exact when the inputs are
                let (lo, hi) = match a.get(1) {
                    Some(r) if r.is_list() && r.args().len() == 2 => (r.args()[0].clone(), r.args()[1].clone()),
                    Some(_) => return Ok(None),
                    None if a[0].is_list() && !a[0].args().is_empty() && a[0].args().iter().all(|x| x.is_number()) => {
                        (k.eval(&c("Min", vec![a[0].clone()]))?, k.eval(&c("Max", vec![a[0].clone()]))?)
                    }
                    None => return Ok(None),
                };
                let (ylo, yhi) = match a.get(2) {
                    Some(r) if r.is_list() && r.args().len() == 2 => (r.args()[0].clone(), r.args()[1].clone()),
                    Some(_) => return Ok(None),
                    None => (Expr::int(0), Expr::int(1)),
                };
                if lo == hi {
                    return Ok(None);
                }
                let f = |x: Expr| {
                    c("Plus", vec![ylo.clone(), c("Times", vec![c("Plus", vec![yhi.clone(), c("Times", vec![Expr::int(-1), ylo.clone()])]), c("Plus", vec![x, c("Times", vec![Expr::int(-1), lo.clone()])]), c("Power", vec![c("Plus", vec![hi.clone(), c("Times", vec![Expr::int(-1), lo.clone()])]), Expr::int(-1)])])])
                };
                let r = if a[0].is_list() { Expr::list(a[0].args().iter().cloned().map(f).collect()) } else { f(a[0].clone()) };
                Ok(Some(k.eval(&r)?))
            }
            "AssociationMap" if a.len() == 2 && a[1].is_list() => {
                let mut pairs = Vec::with_capacity(a[1].args().len());
                for x in a[1].args() {
                    pairs.push((x.clone(), k.apply(&a[0], vec![x.clone()])?));
                }
                Ok(Some(make(pairs)))
            }
            "Merge" if a.len() == 2 && a[0].is_list() && a[0].args().iter().all(is_assoc) => {
                // keys in order of first appearance; f applied to each key's values
                let mut keys: Vec<Expr> = Vec::new();
                let mut vals: crate::expr::FxHashMap<Expr, Vec<Expr>> = Default::default();
                for asc in a[0].args() {
                    for r in asc.args() {
                        let key = &r.args()[0];
                        match vals.get_mut(key) {
                            Some(v) => v.push(r.args()[1].clone()),
                            None => {
                                keys.push(key.clone());
                                vals.insert(key.clone(), vec![r.args()[1].clone()]);
                            }
                        }
                    }
                }
                let mut pairs = Vec::with_capacity(keys.len());
                for key in keys {
                    let v = vals.remove(&key).unwrap_or_default();
                    pairs.push((key, k.apply(&a[1], vec![Expr::list(v)])?));
                }
                Ok(Some(make(pairs)))
            }
            _ => Ok(None),
        }
    })())
}
