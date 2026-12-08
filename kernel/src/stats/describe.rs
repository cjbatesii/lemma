//! Descriptive statistics. Exact data give exact results (Variance[{1, 2, 4}]
//! is 7/3), machine numbers give machine numbers. A matrix is treated as
//! columns of observations, as Mathematica does.

use super::{c, plus, times, pow, values};
use crate::eval::{Kernel, R};
use crate::expr::Expr;

fn inv(e: Expr) -> Expr {
    pow(e, Expr::int(-1))
}

/// Data from the first argument: a list (or association) of at least `min` items.
fn data(e: &Expr, min: usize) -> Option<Vec<Expr>> {
    values(e).filter(|v| v.len() >= min)
}

fn is_matrix(e: &Expr) -> bool {
    e.is_list() && !e.args().is_empty() && e.args().iter().all(|r| r.is_list()) && {
        let w = e.args()[0].args().len();
        w > 0 && e.args().iter().all(|r| r.args().len() == w)
    }
}

fn columns(e: &Expr) -> Vec<Expr> {
    let w = e.args()[0].args().len();
    (0..w).map(|j| Expr::list(e.args().iter().map(|r| r.args()[j].clone()).collect())).collect()
}

fn mean(k: &mut Kernel, x: &[Expr]) -> R<Expr> {
    k.eval(&times(vec![plus(x.to_vec()), inv(Expr::int(x.len() as i64))]))
}

/// sum of (x - mean)^r, divided by `den`
fn moment_sum(k: &mut Kernel, x: &[Expr], r: i64, den: Expr) -> R<Expr> {
    let m = mean(k, x)?;
    let terms: Vec<Expr> = x.iter().map(|v| pow(plus(vec![v.clone(), times(vec![Expr::int(-1), m.clone()])]), Expr::int(r))).collect();
    k.eval(&times(vec![plus(terms), inv(den)]))
}

fn variance(k: &mut Kernel, x: &[Expr]) -> R<Expr> {
    let v = moment_sum(k, x, 2, Expr::int(x.len() as i64 - 1))?;
    together_if_exact(k, v)
}

fn together_if_exact(k: &mut Kernel, v: Expr) -> R<Expr> {
    if v.is_number() {
        return Ok(v);
    }
    let t = k.eval(&c("Together", vec![v.clone()]))?;
    Ok(if crate::algebra::solve::leaf_count(&t) < crate::algebra::solve::leaf_count(&v) { t } else { v })
}

fn covariance(k: &mut Kernel, x: &[Expr], y: &[Expr]) -> R<Expr> {
    let (mx, my) = (mean(k, x)?, mean(k, y)?);
    let terms: Vec<Expr> = x
        .iter()
        .zip(y)
        .map(|(a, b)| times(vec![plus(vec![a.clone(), times(vec![Expr::int(-1), mx.clone()])]), plus(vec![b.clone(), times(vec![Expr::int(-1), my.clone()])])]))
        .collect();
    let v = k.eval(&times(vec![plus(terms), inv(Expr::int(x.len() as i64 - 1))]))?;
    together_if_exact(k, v)
}

/// Sorted by numerical value (exact values kept).
fn sorted(k: &mut Kernel, x: &[Expr]) -> R<Option<Vec<Expr>>> {
    let mut keyed = Vec::new();
    for v in x {
        match crate::builtins::arith::nvalue(k, v)? {
            Some(f) if !f.is_nan() => keyed.push((f, v.clone())),
            _ => return Ok(None),
        }
    }
    keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(Some(keyed.into_iter().map(|p| p.1).collect()))
}

/// Quantile with Mathematica's parameters {{a, b}, {c, d}}:
/// x[floor(r)] + (x[ceil(r)] - x[floor(r)]) (c + d frac(r)), r = a + (n + b) q.
fn quantile(k: &mut Kernel, s: &[Expr], q: &Expr, p: [Expr; 4]) -> R<Option<Expr>> {
    let n = s.len() as i64;
    let r = k.eval(&plus(vec![p[0].clone(), times(vec![plus(vec![Expr::int(n), p[1].clone()]), q.clone()])]))?;
    let rv = match crate::builtins::arith::nvalue(k, &r)? {
        Some(v) => v,
        None => return Ok(None),
    };
    let fl = rv.floor();
    let ce = rv.ceil();
    let at = |i: f64| -> Expr { s[(i as i64).clamp(1, n) as usize - 1].clone() };
    let (lo, hi) = (at(fl), at(ce));
    if fl == ce || lo == hi {
        return Ok(Some(lo));
    }
    let frac = k.eval(&plus(vec![r.clone(), Expr::int(-(fl as i64))]))?;
    let w = plus(vec![p[2].clone(), times(vec![p[3].clone(), frac])]);
    Ok(Some(k.eval(&plus(vec![lo.clone(), times(vec![plus(vec![hi, times(vec![Expr::int(-1), lo])]), w])]))?))
}

fn params(k: &mut Kernel, e: Option<&Expr>) -> R<Option<[Expr; 4]>> {
    let half = crate::num::rat(crate::num::ib(1), crate::num::ib(2));
    Ok(match e {
        None => Some([Expr::int(0), Expr::int(0), Expr::int(1), Expr::int(0)]),
        Some(p) if p.is_list() && p.args().len() == 2 && p.args().iter().all(|r| r.is_list() && r.args().len() == 2) => {
            let a = p.args();
            Some([a[0].args()[0].clone(), a[0].args()[1].clone(), a[1].args()[0].clone(), a[1].args()[1].clone()])
        }
        _ => {
            let _ = (k, half);
            None
        }
    })
}

fn quartile_params() -> [Expr; 4] {
    let half = crate::num::rat(crate::num::ib(1), crate::num::ib(2));
    [half, Expr::int(0), Expr::int(0), Expr::int(1)]
}

/// One statistic of one data vector.
fn stat(k: &mut Kernel, name: &str, x: &[Expr], extra: &[Expr]) -> R<Option<Expr>> {
    let n = x.len() as i64;
    Ok(Some(match name {
        "Median" => {
            let s = match sorted(k, x)? {
                Some(s) => s,
                None => return Ok(None),
            };
            let m = s.len();
            if m % 2 == 1 {
                s[m / 2].clone()
            } else {
                mean(k, &s[m / 2 - 1..m / 2 + 1])?
            }
        }
        "Variance" if n >= 2 => variance(k, x)?,
        "StandardDeviation" if n >= 2 => {
            let v = variance(k, x)?;
            k.eval(&c("Sqrt", vec![v]))?
        }
        "MeanDeviation" => {
            let m = mean(k, x)?;
            let d: Vec<Expr> = x.iter().map(|v| c("Abs", vec![plus(vec![v.clone(), times(vec![Expr::int(-1), m.clone()])])])).collect();
            let d = k.eval(&Expr::list(d))?;
            mean(k, d.args())?
        }
        "MedianDeviation" => {
            let med = match stat(k, "Median", x, &[])? {
                Some(m) => m,
                None => return Ok(None),
            };
            let d: Vec<Expr> = x.iter().map(|v| c("Abs", vec![plus(vec![v.clone(), times(vec![Expr::int(-1), med.clone()])])])).collect();
            let d = k.eval(&Expr::list(d))?;
            return stat(k, "Median", d.args(), &[]);
        }
        "CentralMoment" if extra.len() == 1 => match extra[0].as_i64() {
            Some(r) if r >= 0 => moment_sum(k, x, r, Expr::int(n))?,
            _ => return Ok(None),
        },
        "Skewness" if n >= 2 => {
            let m2 = moment_sum(k, x, 2, Expr::int(n))?;
            let m3 = moment_sum(k, x, 3, Expr::int(n))?;
            k.eval(&times(vec![m3, pow(m2, crate::num::rat(crate::num::ib(-3), crate::num::ib(2)))]))?
        }
        "Kurtosis" if n >= 2 => {
            let m2 = moment_sum(k, x, 2, Expr::int(n))?;
            let m4 = moment_sum(k, x, 4, Expr::int(n))?;
            let v = k.eval(&times(vec![m4, pow(m2, Expr::int(-2))]))?;
            together_if_exact(k, v)?
        }
        "RootMeanSquare" => {
            let sq: Vec<Expr> = x.iter().map(|v| pow(v.clone(), Expr::int(2))).collect();
            let m = mean(k, &sq)?;
            k.eval(&c("Sqrt", vec![m]))?
        }
        "GeometricMean" => k.eval(&pow(times(x.to_vec()), crate::num::rat(crate::num::ib(1), crate::num::ib(n))))?,
        "HarmonicMean" => {
            let r: Vec<Expr> = x.iter().map(|v| inv(v.clone())).collect();
            let m = mean(k, &r)?;
            k.eval(&inv(m))?
        }
        "Quantile" if !extra.is_empty() => {
            let s = match sorted(k, x)? {
                Some(s) => s,
                None => return Ok(None),
            };
            let p = match params(k, extra.get(1))? {
                Some(p) => p,
                None => return Ok(None),
            };
            if extra[0].is_list() {
                let mut out = Vec::new();
                for q in extra[0].args() {
                    match quantile(k, &s, q, p.clone())? {
                        Some(v) => out.push(v),
                        None => return Ok(None),
                    }
                }
                Expr::list(out)
            } else {
                match quantile(k, &s, &extra[0], p)? {
                    Some(v) => v,
                    None => return Ok(None),
                }
            }
        }
        "Quartiles" | "InterquartileRange" => {
            let s = match sorted(k, x)? {
                Some(s) => s,
                None => return Ok(None),
            };
            let mut qs = Vec::new();
            for q in [1i64, 2, 3] {
                match quantile(k, &s, &crate::num::rat(crate::num::ib(q), crate::num::ib(4)), quartile_params())? {
                    Some(v) => qs.push(v),
                    None => return Ok(None),
                }
            }
            if name == "Quartiles" {
                Expr::list(qs)
            } else {
                k.eval(&plus(vec![qs[2].clone(), times(vec![Expr::int(-1), qs[0].clone()])]))?
            }
        }
        "Standardize" if n >= 2 => {
            let m = mean(k, x)?;
            let v = variance(k, x)?;
            let sd = k.eval(&c("Sqrt", vec![v]))?;
            let out: Vec<Expr> = x.iter().map(|v| times(vec![plus(vec![v.clone(), times(vec![Expr::int(-1), m.clone()])]), inv(sd.clone())])).collect();
            k.eval(&Expr::list(out))?
        }
        "MinMax" => {
            let s = match sorted(k, x)? {
                Some(s) => s,
                None => return Ok(None),
            };
            Expr::list(vec![s[0].clone(), s[s.len() - 1].clone()])
        }
        _ => return Ok(None),
    }))
}

const ONE_VECTOR: &[&str] = &[
    "Median", "Variance", "StandardDeviation", "MeanDeviation", "MedianDeviation", "CentralMoment", "Skewness", "Kurtosis",
    "RootMeanSquare", "GeometricMean", "HarmonicMean", "Quantile", "Quartiles", "InterquartileRange", "Standardize", "MinMax",
];

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    let a = e.args();
    if ONE_VECTOR.contains(&name) {
        return Some((|| -> R<Option<Expr>> {
            let first = match a.first() {
                Some(f) => f,
                None => return Ok(None),
            };
            if is_matrix(first) && name != "MinMax" {
                // column by column
                let mut out = Vec::new();
                for col in columns(first) {
                    match stat(k, name, col.args(), &a[1..])? {
                        Some(v) => out.push(v),
                        None => return Ok(None),
                    }
                }
                if name == "Standardize" {
                    return Ok(Some(k.eval(&c("Transpose", vec![Expr::list(out)]))?));
                }
                return Ok(Some(Expr::list(out)));
            }
            let min = if matches!(name, "Variance" | "StandardDeviation" | "Skewness" | "Kurtosis" | "Standardize") { 2 } else { 1 };
            match data(first, min) {
                Some(x) => stat(k, name, &x, &a[1..]),
                None => {
                    if first.is_list() && values(first).map_or(0, |v| v.len()) < min && matches!(name, "Variance" | "StandardDeviation") {
                        k.message(name, "shlen", &format!("The argument {} should have at least two elements.", crate::format::standard(first)));
                    }
                    Ok(None)
                }
            }
        })());
    }
    match name {
        "Covariance" | "Correlation" => Some((|| -> R<Option<Expr>> {
            let pair = |k: &mut Kernel, x: &[Expr], y: &[Expr]| -> R<Option<Expr>> {
                if x.len() != y.len() || x.len() < 2 {
                    return Ok(None);
                }
                let cov = covariance(k, x, y)?;
                if name == "Covariance" {
                    return Ok(Some(cov));
                }
                let (vx, vy) = (variance(k, x)?, variance(k, y)?);
                let r = k.eval(&times(vec![cov, pow(times(vec![vx, vy]), crate::num::rat(crate::num::ib(-1), crate::num::ib(2)))]))?;
                Ok(Some(together_if_exact(k, r)?))
            };
            match a {
                [m] if is_matrix(m) => {
                    let cols = columns(m);
                    let mut rows = Vec::new();
                    for ci in &cols {
                        let mut row = Vec::new();
                        for cj in &cols {
                            match pair(k, ci.args(), cj.args())? {
                                Some(v) => row.push(v),
                                None => return Ok(None),
                            }
                        }
                        rows.push(Expr::list(row));
                    }
                    Ok(Some(Expr::list(rows)))
                }
                [x, y] if x.is_list() && y.is_list() => pair(k, x.args(), y.args()),
                _ => Ok(None),
            }
        })()),
        "BinCounts" => Some((|| -> R<Option<Expr>> {
            let x = match a.first().and_then(|d| data(d, 0)) {
                Some(x) => x,
                None => return Ok(None),
            };
            let mut xs = Vec::new();
            for v in &x {
                match crate::builtins::arith::nvalue(k, v)? {
                    Some(f) => xs.push(f),
                    None => return Ok(None),
                }
            }
            let (lo, hi, dx) = match a.get(1) {
                Some(s) if s.is_list() && s.args().len() == 3 => {
                    let v: Vec<Option<f64>> = s.args().iter().map(|e| crate::num::num_f64(e)).collect();
                    match (v[0], v[1], v[2]) {
                        (Some(a), Some(b), Some(d)) if d > 0.0 => (a, b, d),
                        _ => return Ok(None),
                    }
                }
                Some(d) => match crate::num::num_f64(d) {
                    Some(d) if d > 0.0 && !xs.is_empty() => {
                        let mn = xs.iter().cloned().fold(f64::INFINITY, f64::min);
                        let mx = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                        ((mn / d).floor() * d, ((mx / d).floor() + 1.0) * d, d)
                    }
                    _ => return Ok(None),
                },
                None => return Ok(None),
            };
            let nb = ((hi - lo) / dx - 1e-9).ceil().max(0.0);
            if !nb.is_finite() || crate::builtins::too_many(k, "BinCounts", &[nb.min(i64::MAX as f64) as i64]) {
                return Ok(None);
            }
            let nb = nb as usize;
            let mut counts = vec![0i64; nb];
            for v in xs {
                if v >= lo && v < hi {
                    let i = (((v - lo) / dx).floor() as usize).min(nb.saturating_sub(1));
                    counts[i] += 1;
                }
            }
            Ok(Some(Expr::list(counts.into_iter().map(Expr::int).collect())))
        })()),
        _ => None,
    }
}
