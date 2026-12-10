//! Least-squares fitting: Fit gives the best-fit expression; LinearModelFit
//! gives a FittedModel that also knows R², standard errors, t-statistics,
//! p-values and residuals. Machine arithmetic, Householder QR.

use super::assoc::make;
use super::{c, plus, rule, times};
use crate::eval::{Kernel, R};
use crate::expr::Expr;

/// ln Γ(x) for x > 0 (Lanczos, g = 7).
pub fn ln_gamma(x: f64) -> f64 {
    const G: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        return (std::f64::consts::PI / (std::f64::consts::PI * x).sin()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut a = G[0];
    let t = x + 7.5;
    for (i, g) in G.iter().enumerate().skip(1) {
        a += g / (x + i as f64);
    }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

/// Continued fraction for the incomplete beta function (modified Lentz).
fn beta_cf(a: f64, b: f64, x: f64) -> f64 {
    let tiny = 1e-300;
    let (qab, qap, qam) = (a + b, a + 1.0, a - 1.0);
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < tiny {
        d = tiny;
    }
    d = 1.0 / d;
    let mut h = d;
    for m in 1..300 {
        let m = m as f64;
        let m2 = 2.0 * m;
        let aa = m * (b - m) * x / ((qam + m2) * (a + m2));
        d = 1.0 + aa * d;
        if d.abs() < tiny {
            d = tiny;
        }
        c = 1.0 + aa / c;
        if c.abs() < tiny {
            c = tiny;
        }
        d = 1.0 / d;
        h *= d * c;
        let aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
        d = 1.0 + aa * d;
        if d.abs() < tiny {
            d = tiny;
        }
        c = 1.0 + aa / c;
        if c.abs() < tiny {
            c = tiny;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < 1e-15 {
            break;
        }
    }
    h
}

/// Regularized incomplete beta I_x(a, b).
pub fn beta_reg(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let lbt = ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * x.ln() + b * (1.0 - x).ln();
    if x < (a + 1.0) / (a + b + 2.0) {
        (lbt.exp() * beta_cf(a, b, x) / a).clamp(0.0, 1.0)
    } else {
        (1.0 - lbt.exp() * beta_cf(b, a, 1.0 - x) / b).clamp(0.0, 1.0)
    }
}

/// Two-sided p-value of a t statistic with `df` degrees of freedom.
pub fn t_pvalue(t: f64, df: f64) -> f64 {
    if !t.is_finite() {
        return 0.0;
    }
    beta_reg(df / 2.0, 0.5, df / (df + t * t))
}

/// Least squares by Householder QR: coefficients and R (upper triangle).
pub(crate) fn lstsq(x: &[Vec<f64>], y: &[f64]) -> Option<(Vec<f64>, Vec<Vec<f64>>)> {
    let n = x.len();
    let p = x.first()?.len();
    if n < p {
        return None;
    }
    let mut a: Vec<Vec<f64>> = x.to_vec();
    let mut b = y.to_vec();
    for j in 0..p {
        let norm: f64 = (j..n).map(|i| a[i][j] * a[i][j]).sum::<f64>().sqrt();
        if norm == 0.0 {
            return None;
        }
        let alpha = if a[j][j] > 0.0 { -norm } else { norm };
        let mut v: Vec<f64> = (j..n).map(|i| a[i][j]).collect();
        v[0] -= alpha;
        let vn: f64 = v.iter().map(|t| t * t).sum();
        if vn == 0.0 {
            continue;
        }
        for col in j..p {
            let s: f64 = (j..n).map(|i| v[i - j] * a[i][col]).sum::<f64>() * 2.0 / vn;
            for i in j..n {
                a[i][col] -= s * v[i - j];
            }
        }
        let s: f64 = (j..n).map(|i| v[i - j] * b[i]).sum::<f64>() * 2.0 / vn;
        for i in j..n {
            b[i] -= s * v[i - j];
        }
    }
    let rmax = (0..p).map(|i| a[i][i].abs()).fold(0.0, f64::max);
    if (0..p).any(|i| a[i][i].abs() <= 1e-12 * rmax) {
        return None;
    }
    let mut coef = vec![0.0; p];
    for i in (0..p).rev() {
        let s: f64 = ((i + 1)..p).map(|j| a[i][j] * coef[j]).sum();
        coef[i] = (b[i] - s) / a[i][i];
    }
    let r: Vec<Vec<f64>> = (0..p).map(|i| (0..p).map(|j| if j >= i { a[i][j] } else { 0.0 }).collect()).collect();
    Some((coef, r))
}

/// (R^T R)^-1 from upper-triangular R.
pub(crate) fn rtr_inverse(r: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let p = r.len();
    // R^-1 by back substitution
    let mut ri = vec![vec![0.0; p]; p];
    for col in 0..p {
        for i in (0..=col).rev() {
            let rhs = if i == col { 1.0 } else { 0.0 };
            let s: f64 = ((i + 1)..=col).map(|j| r[i][j] * ri[j][col]).sum();
            ri[i][col] = (rhs - s) / r[i][i];
        }
    }
    // (R^T R)^-1 = R^-1 R^-T
    (0..p).map(|i| (0..p).map(|j| (0..p).map(|m| ri[i][m] * ri[j][m]).sum()).collect()).collect()
}

pub(crate) struct Problem {
    pub vars: Vec<Expr>,
    pub funs: Vec<Expr>,
    pub x: Vec<Vec<f64>>,
    pub y: Vec<f64>,
}

/// Rows of numbers from Fit-style data, design matrix from the basis.
pub(crate) fn problem(k: &mut Kernel, who: &str, data: &Expr, funs: &Expr, vars: &Expr, add_constant: bool) -> R<Option<Problem>> {
    let data = if data.has_head("Dataset") { Expr::list(super::values(&data.args()[0]).unwrap_or_default()) } else { data.clone() };
    let data = if data.is_list() && data.args().iter().all(super::assoc::is_assoc) {
        Expr::list(data.args().iter().map(|r| Expr::list(super::values(r).unwrap())).collect())
    } else {
        data
    };
    let vars: Vec<Expr> = if vars.is_list() { vars.args().to_vec() } else { vec![vars.clone()] };
    let mut funs: Vec<Expr> = if funs.is_list() { funs.args().to_vec() } else { vec![funs.clone()] };
    if add_constant && !funs.iter().any(|f| !vars.iter().any(|v| f.contains(v))) {
        funs.insert(0, Expr::int(1));
    }
    let m = vars.len();
    if !data.is_list() || data.args().is_empty() {
        return Ok(None);
    }
    let mut rows: Vec<(Vec<f64>, f64)> = Vec::new();
    for (i, d) in data.args().iter().enumerate() {
        let vals: Vec<Expr> = if d.is_list() { d.args().to_vec() } else if m == 1 { vec![Expr::int(i as i64 + 1), d.clone()] } else { return Ok(None) };
        if vals.len() != m + 1 {
            k.message(who, "fitc", &format!("Each data point should have {} values: the variables, then the response.", m + 1));
            return Ok(None);
        }
        let mut nums = Vec::new();
        for v in &vals {
            match crate::builtins::arith::nvalue(k, v)? {
                Some(f) if f.is_finite() => nums.push(f),
                _ => {
                    k.message(who, "fitd", &format!("The data point {} is not numeric.", crate::format::standard(d)));
                    return Ok(None);
                }
            }
        }
        let y = nums.pop().unwrap();
        rows.push((nums, y));
    }
    let mut x = Vec::new();
    let mut y = Vec::new();
    for (xs, yv) in rows {
        let rules = Expr::list(vars.iter().zip(&xs).map(|(v, f)| rule(v.clone(), Expr::Real(*f))).collect());
        let mut row = Vec::new();
        for f in &funs {
            let v = k.eval(&c("ReplaceAll", vec![f.clone(), rules.clone()]))?;
            match crate::builtins::arith::nvalue(k, &v)? {
                Some(t) if t.is_finite() => row.push(t),
                _ => {
                    k.message(who, "fitm", &format!("The basis function {} is not numeric at a data point.", crate::format::standard(f)));
                    return Ok(None);
                }
            }
        }
        x.push(row);
        y.push(yv);
    }
    Ok(Some(Problem { vars, funs, x, y }))
}

pub(crate) fn best_fit(k: &mut Kernel, funs: &[Expr], coef: &[f64]) -> R<Expr> {
    k.eval(&plus(funs.iter().zip(coef).map(|(f, b)| times(vec![Expr::Real(*b), f.clone()])).collect()))
}

pub fn fit(k: &mut Kernel, e: &Expr, model: bool) -> R<Option<Expr>> {
    let a = e.args();
    let who = if model { "LinearModelFit" } else { "Fit" };
    if a.len() < 3 || !a[3..].iter().all(|o| o.has_head("Rule") && o.args().len() == 2) {
        return Ok(None);
    }
    // IncludeConstantBasis -> False fits without an added constant term
    let constant = !a[3..].iter().any(|o| o.args()[0].is_sym("IncludeConstantBasis") && o.args()[1].is_sym("False"));
    let pr = match problem(k, who, &a[0], &a[1], &a[2], model && constant)? {
        Some(p) => p,
        None => return Ok(None),
    };
    let (coef, r) = match lstsq(&pr.x, &pr.y) {
        Some(v) => v,
        None => {
            k.message(who, "lsq", "The basis functions are linearly dependent on the data, or there are fewer data points than basis functions.");
            return Ok(None);
        }
    };
    let bf = best_fit(k, &pr.funs, &coef)?;
    if !model {
        return Ok(Some(bf));
    }
    let n = pr.y.len();
    let p = coef.len();
    let pred: Vec<f64> = pr.x.iter().map(|row| row.iter().zip(&coef).map(|(a, b)| a * b).sum()).collect();
    let resid: Vec<f64> = pr.y.iter().zip(&pred).map(|(y, f)| y - f).collect();
    let sse: f64 = resid.iter().map(|e| e * e).sum();
    let has_const = pr.funs.iter().any(|f| !pr.vars.iter().any(|v| f.contains(v)));
    let ybar = pr.y.iter().sum::<f64>() / n as f64;
    let sst: f64 = if has_const { pr.y.iter().map(|y| (y - ybar).powi(2)).sum() } else { pr.y.iter().map(|y| y * y).sum() };
    let r2 = if sst > 0.0 { 1.0 - sse / sst } else { 1.0 };
    let df = n as f64 - p as f64;
    let adj = if df > 0.0 {
        let base = if has_const { n as f64 - 1.0 } else { n as f64 };
        1.0 - (1.0 - r2) * base / df
    } else {
        f64::NAN
    };
    let s2 = if df > 0.0 { sse / df } else { f64::NAN };
    let cov = rtr_inverse(&r);
    let se: Vec<f64> = (0..p).map(|i| (s2 * cov[i][i]).sqrt()).collect();
    let tstat: Vec<f64> = coef.iter().zip(&se).map(|(b, s)| b / s).collect();
    let pv: Vec<f64> = tstat.iter().map(|t| if df > 0.0 { t_pvalue(*t, df) } else { f64::NAN }).collect();
    let reals = |v: &[f64]| Expr::list(v.iter().map(|x| Expr::Real(*x)).collect());
    let info = make(vec![
        (Expr::string("BestFit"), bf),
        (Expr::string("BestFitParameters"), reals(&coef)),
        (Expr::string("BasisFunctions"), Expr::list(pr.funs.clone())),
        (Expr::string("Variables"), Expr::list(pr.vars.clone())),
        (Expr::string("RSquared"), Expr::Real(r2)),
        (Expr::string("AdjustedRSquared"), Expr::Real(adj)),
        (Expr::string("EstimatedVariance"), Expr::Real(s2)),
        (Expr::string("ParameterErrors"), reals(&se)),
        (Expr::string("ParameterTStatistics"), reals(&tstat)),
        (Expr::string("ParameterPValues"), reals(&pv)),
        (Expr::string("FitResiduals"), reals(&resid)),
        (Expr::string("PredictedResponse"), reals(&pred)),
        (Expr::string("Response"), reals(&pr.y)),
        (Expr::string("DegreesOfFreedom"), Expr::int(df as i64)),
        (Expr::string("ParameterConfidenceIntervals"), {
            // 95% intervals: estimate ± t(0.975, df) standard error
            let t = if df > 0.0 { super::dist::t_ppf(0.975, df) } else { f64::NAN };
            Expr::list(coef.iter().zip(&se).map(|(b, s)| Expr::list(vec![Expr::Real(b - t * s), Expr::Real(b + t * s)])).collect())
        }),
    ]);
    Ok(Some(c("FittedModel", vec![info])))
}

pub(crate) fn prop(info: &Expr, name: &str) -> Option<Expr> {
    info.args().iter().find(|r| r.args()[0].as_str() == Some(name)).map(|r| r.args()[1].clone())
}

/// model["RSquared"], model["ParameterTable"], model[x0], ...
pub fn apply_model(k: &mut Kernel, info: &Expr, args: &[Expr]) -> R<Option<Expr>> {
    if args.len() == 1 && args[0].is_list() && args[0].args().iter().all(|x| x.as_str().is_some()) {
        let mut out = Vec::new();
        for p in args[0].args() {
            match apply_model(k, info, std::slice::from_ref(p))? {
                Some(v) => out.push(v),
                None => return Ok(None),
            }
        }
        return Ok(Some(Expr::list(out)));
    }
    if let Some(name) = args.first().and_then(|x| x.as_str()) {
        return Ok(match name {
            "ParameterTable" => {
                let funs = prop(info, "BasisFunctions").unwrap_or(Expr::list(vec![]));
                // a logit model has z-statistics where a linear one has t
                let z = prop(info, "ParameterZStatistics").is_some();
                let stat = if z { "ParameterZStatistics" } else { "ParameterTStatistics" };
                let cols = ["BestFitParameters", "ParameterErrors", stat, "ParameterPValues"].map(|p| prop(info, p).unwrap_or(Expr::list(vec![])));
                let mut rows = vec![Expr::list(vec![Expr::string(""), Expr::string("Estimate"), Expr::string("Standard Error"), Expr::string(if z { "z-Statistic" } else { "t-Statistic" }), Expr::string("P-Value")])];
                for (i, f) in funs.args().iter().enumerate() {
                    let mut row = vec![f.clone()];
                    for col in &cols {
                        row.push(col.args().get(i).cloned().unwrap_or(Expr::null()));
                    }
                    rows.push(Expr::list(row));
                }
                Some(c("TableForm", vec![Expr::list(rows)]))
            }
            "ParameterConfidenceIntervalTable" => {
                let funs = prop(info, "BasisFunctions").unwrap_or(Expr::list(vec![]));
                let est = prop(info, "BestFitParameters").unwrap_or(Expr::list(vec![]));
                let se = prop(info, "ParameterErrors").unwrap_or(Expr::list(vec![]));
                let ci = prop(info, "ParameterConfidenceIntervals").unwrap_or(Expr::list(vec![]));
                let mut rows = vec![Expr::list(vec![Expr::string(""), Expr::string("Estimate"), Expr::string("Standard Error"), Expr::string("Confidence Interval")])];
                for (i, f) in funs.args().iter().enumerate() {
                    let g = |l: &Expr| l.args().get(i).cloned().unwrap_or(Expr::null());
                    rows.push(Expr::list(vec![f.clone(), g(&est), g(&se), g(&ci)]));
                }
                Some(c("TableForm", vec![Expr::list(rows)]))
            }
            "Properties" => Some(Expr::list(
                info.args().iter().map(|r| r.args()[0].clone()).chain([Expr::string("ParameterTable"), Expr::string("ParameterConfidenceIntervalTable")]).collect(),
            )),
            _ => match prop(info, name) {
                Some(v) => Some(v),
                None => {
                    k.message("FittedModel", "nprop", &format!("\"{}\" is not a property of the model; model[\"Properties\"] lists them.", name));
                    None
                }
            },
        });
    }
    // model[x1, x2, ...]: the best fit at a point
    let vars = prop(info, "Variables").unwrap_or(Expr::list(vec![]));
    let bf = prop(info, "BestFit").unwrap_or(Expr::null());
    if args.len() == vars.args().len() && !args.is_empty() {
        let rules = Expr::list(vars.args().iter().zip(args).map(|(v, x)| rule(v.clone(), x.clone())).collect());
        return Ok(Some(k.eval(&c("ReplaceAll", vec![bf, rules]))?));
    }
    Ok(None)
}
