//! Predictive modeling, with Mathematica's functions:
//!
//!   LogitModelFit[data, {x, y}, {x, y}]       logistic regression, with the
//!                                              statistics (z, p, deviance, AIC)
//!   Classify[train, Method -> "LogisticRegression"]
//!   ClassifierMeasurements[c, test, "Accuracy" | "ConfusionMatrix" |
//!       "Precision" | "Recall" | "F1Score" | "AreaUnderROCCurve" | "ROCCurve" | ...]
//!   FindClusters[data, k], ClusteringComponents[data, k]   (k-means)
//!   PrincipalComponents[matrix]
//!
//! LogitModelFit fits exactly, as statsmodels does. Classify's logistic
//! regression standardizes numeric features, one-hot encodes the rest, and
//! adds a ridge penalty of strength "L2Regularization" (default 1), which is
//! scikit-learn's StandardScaler + LogisticRegression(). Classify fits the
//! method it is given; it does not search over methods.

use super::assoc::{is_assoc, make};
use super::fit;
use crate::builtins::c;
use crate::eval::{Kernel, R};
use crate::expr::{order, Expr};

pub const NAMES: &[&str] = &[
    "LogitModelFit", "Classify", "ClassifierFunction", "ClassifierMeasurements", "ClassifierMeasurementsObject",
    "FindClusters", "ClusteringComponents", "PrincipalComponents", "LogisticRegression", "KMeans", "L2Regularization",
];

fn reals(v: &[f64]) -> Expr {
    Expr::list(v.iter().map(|x| Expr::Real(*x)).collect())
}

fn sigmoid(t: f64) -> f64 {
    if t >= 0.0 {
        1.0 / (1.0 + (-t).exp())
    } else {
        let e = t.exp();
        e / (1.0 + e)
    }
}

/// p-value of a normal z statistic, two-sided.
fn z_pvalue(z: f64) -> f64 {
    super::dist::erfc(z.abs() / std::f64::consts::SQRT_2)
}

/// y ln(y/m) with 0 ln 0 = 0.
fn xlogy(y: f64, m: f64) -> f64 {
    if y == 0.0 {
        0.0
    } else {
        y * (y / m).ln()
    }
}

/// Solves the symmetric positive definite system H x = g (Cholesky).
fn spd_solve(h: &[Vec<f64>], g: &[f64]) -> Option<Vec<f64>> {
    let n = h.len();
    let mut l = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let s: f64 = (0..j).map(|k| l[i][k] * l[j][k]).sum();
            if i == j {
                let d = h[i][i] - s;
                if d.is_nan() || d <= 0.0 {
                    return None;
                }
                l[i][i] = d.sqrt();
            } else {
                l[i][j] = (h[i][j] - s) / l[j][j];
            }
        }
    }
    let mut y = vec![0.0; n];
    for i in 0..n {
        y[i] = (g[i] - (0..i).map(|k| l[i][k] * y[k]).sum::<f64>()) / l[i][i];
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        x[i] = (y[i] - (i + 1..n).map(|k| l[k][i] * x[k]).sum::<f64>()) / l[i][i];
    }
    Some(x)
}

// ---------------------------------------------------------------- LogitModelFit

/// LogitModelFit[data, funs, vars]: iteratively reweighted least squares.
fn logit_model_fit(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() != 3 {
        return Ok(None);
    }
    let who = "LogitModelFit";
    let pr = match fit::problem(k, who, &a[0], &a[1], &a[2], true)? {
        Some(p) => p,
        None => return Ok(None),
    };
    if pr.y.iter().any(|y| !(0.0..=1.0).contains(y)) {
        k.message(who, "resp", "The responses must be between 0 and 1 (0 and 1 for yes/no outcomes).");
        return Ok(None);
    }
    let n = pr.y.len();
    let p = pr.funs.len();
    if n <= p {
        k.message(who, "lsq", "There are no more data points than basis functions.");
        return Ok(None);
    }
    let mut beta = vec![0.0; p];
    let mut cov = vec![vec![0.0; p]; p];
    let mut converged = false;
    for _ in 0..100 {
        let eta: Vec<f64> = pr.x.iter().map(|r| r.iter().zip(&beta).map(|(a, b)| a * b).sum()).collect();
        let mu: Vec<f64> = eta.iter().map(|t| sigmoid(*t)).collect();
        let w: Vec<f64> = mu.iter().map(|m| (m * (1.0 - m)).max(1e-12)).collect();
        // weighted least squares on the working response
        let xs: Vec<Vec<f64>> = pr.x.iter().zip(&w).map(|(r, wi)| r.iter().map(|v| v * wi.sqrt()).collect()).collect();
        let zs: Vec<f64> = (0..n).map(|i| (eta[i] + (pr.y[i] - mu[i]) / w[i]) * w[i].sqrt()).collect();
        let (nb, r) = match fit::lstsq(&xs, &zs) {
            Some(v) => v,
            None => {
                k.message(who, "lsq", "The basis functions are linearly dependent on the data.");
                return Ok(None);
            }
        };
        cov = fit::rtr_inverse(&r);
        let step = nb.iter().zip(&beta).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        let size = nb.iter().map(|b| b.abs()).fold(1.0, f64::max);
        beta = nb;
        if step <= 1e-10 * size {
            converged = true;
            break;
        }
    }
    if !converged || beta.iter().any(|b| !b.is_finite() || b.abs() > 1e6) {
        k.message(who, "sep", "The estimates do not converge: the data may be perfectly separated (some combination of the variables predicts the outcome exactly).");
        return Ok(None);
    }
    // the model, and its statistics at the fitted values
    let eta: Vec<f64> = pr.x.iter().map(|r| r.iter().zip(&beta).map(|(a, b)| a * b).sum()).collect();
    let mu: Vec<f64> = eta.iter().map(|t| sigmoid(*t)).collect();
    let ll: f64 = pr.y.iter().zip(&mu).map(|(y, m)| y * m.max(1e-300).ln() + (1.0 - y) * (1.0 - m).max(1e-300).ln()).sum();
    let dev: f64 = 2.0 * pr.y.iter().zip(&mu).map(|(y, m)| xlogy(*y, *m) + xlogy(1.0 - y, 1.0 - m)).sum::<f64>();
    let has_const = pr.funs.iter().any(|f| !pr.vars.iter().any(|v| f.contains(v)));
    let ybar = pr.y.iter().sum::<f64>() / n as f64;
    let m0 = if has_const { ybar } else { 0.5 };
    let ll0: f64 = pr.y.iter().map(|y| y * m0.max(1e-300).ln() + (1.0 - y) * (1.0 - m0).max(1e-300).ln()).sum();
    let dev0: f64 = 2.0 * pr.y.iter().map(|y| xlogy(*y, m0) + xlogy(1.0 - y, 1.0 - m0)).sum::<f64>();
    let se: Vec<f64> = (0..p).map(|i| cov[i][i].sqrt()).collect();
    let z: Vec<f64> = beta.iter().zip(&se).map(|(b, s)| b / s).collect();
    let pv: Vec<f64> = z.iter().map(|z| z_pvalue(*z)).collect();
    let zq = super::dist::norm_ppf(0.975);
    let lin = fit::best_fit(k, &pr.funs, &beta)?;
    // 1/(1 + E^-(linear predictor))
    let bf = k.eval(&c("Power", vec![c("Plus", vec![Expr::int(1), c("Power", vec![Expr::sym("E"), c("Times", vec![Expr::int(-1), lin.clone()])])]), Expr::int(-1)]))?;
    let nf = n as f64;
    let cox = 1.0 - (2.0 / nf * (ll0 - ll)).exp();
    let info = make(vec![
        (Expr::string("BestFit"), bf),
        (Expr::string("LinearPredictorFunction"), lin),
        (Expr::string("BestFitParameters"), reals(&beta)),
        (Expr::string("BasisFunctions"), Expr::list(pr.funs.clone())),
        (Expr::string("Variables"), Expr::list(pr.vars.clone())),
        (Expr::string("ParameterErrors"), reals(&se)),
        (Expr::string("ParameterZStatistics"), reals(&z)),
        (Expr::string("ParameterPValues"), reals(&pv)),
        (Expr::string("ParameterConfidenceIntervals"), Expr::list(beta.iter().zip(&se).map(|(b, s)| reals(&[b - zq * s, b + zq * s])).collect())),
        (Expr::string("CovarianceMatrix"), Expr::list(cov.iter().map(|r| reals(r)).collect())),
        (Expr::string("LinearPredictor"), reals(&eta)),
        (Expr::string("PredictedResponse"), reals(&mu)),
        (Expr::string("Response"), reals(&pr.y)),
        (Expr::string("FitResiduals"), reals(&pr.y.iter().zip(&mu).map(|(y, m)| y - m).collect::<Vec<_>>())),
        (Expr::string("DevianceResiduals"), reals(&pr.y.iter().zip(&mu).map(|(y, m)| (y - m).signum() * (2.0 * (xlogy(*y, *m) + xlogy(1.0 - y, 1.0 - m))).max(0.0).sqrt()).collect::<Vec<_>>())),
        (Expr::string("LogLikelihood"), Expr::Real(ll)),
        (Expr::string("Deviance"), Expr::Real(dev)),
        (Expr::string("NullDeviance"), Expr::Real(dev0)),
        (Expr::string("AIC"), Expr::Real(-2.0 * ll + 2.0 * p as f64)),
        (Expr::string("BIC"), Expr::Real(-2.0 * ll + p as f64 * nf.ln())),
        (Expr::string("LikelihoodRatioStatistic"), Expr::Real(dev0 - dev)),
        (Expr::string("LikelihoodRatioIndex"), Expr::Real(1.0 - ll / ll0)),
        (Expr::string("CoxSnellPseudoRSquared"), Expr::Real(cox)),
        (Expr::string("NagelkerkePseudoRSquared"), Expr::Real(cox / (1.0 - (2.0 * ll0 / nf).exp()))),
        (Expr::string("DegreesOfFreedom"), Expr::int((n - p) as i64)),
    ]);
    Ok(Some(c("FittedModel", vec![info])))
}

// ---------------------------------------------------------------- Classify

/// How one input column is turned into numbers.
#[derive(Clone)]
enum Col {
    /// standardized: (x - mean)/sd; missing values become the mean
    Num { mean: f64, sd: f64 },
    /// one-hot over the levels seen in training; unseen levels are all zeros
    Nom { levels: Vec<Expr> },
}

/// The shape of one example: a number, a list of values, or an association.
#[derive(Clone, Copy, PartialEq)]
enum Form {
    Scalar,
    Vector(usize),
    Assoc,
}

struct Features {
    form: Form,
    names: Vec<Expr>,
    cols: Vec<Col>,
}

/// An example's values, column by column.
fn columns(f: Form, names: &[Expr], x: &Expr) -> Option<Vec<Expr>> {
    match f {
        Form::Scalar => Some(vec![x.clone()]),
        Form::Vector(d) => (x.is_list() && x.args().len() == d).then(|| x.args().to_vec()),
        Form::Assoc => {
            if !is_assoc(x) {
                return None;
            }
            Some(names.iter().map(|n| x.args().iter().find(|r| r.args()[0] == *n).map(|r| r.args()[1].clone()).unwrap_or_else(|| c("Missing", vec![]))).collect())
        }
    }
}

fn form_of(x: &Expr) -> Form {
    if is_assoc(x) {
        Form::Assoc
    } else if x.is_list() {
        Form::Vector(x.args().len())
    } else {
        Form::Scalar
    }
}

fn number(k: &mut Kernel, x: &Expr) -> R<Option<f64>> {
    if x.is_sym("True") || x.is_sym("False") || x.as_str().is_some() || x.has_head("Missing") {
        return Ok(None);
    }
    Ok(crate::builtins::arith::nvalue(k, x)?.filter(|v| v.is_finite()))
}

impl Features {
    fn learn(k: &mut Kernel, xs: &[Expr]) -> R<Option<Features>> {
        let form = form_of(&xs[0]);
        let names: Vec<Expr> = if form == Form::Assoc { xs[0].args().iter().map(|r| r.args()[0].clone()).collect() } else { vec![] };
        let mut rows = Vec::with_capacity(xs.len());
        for x in xs {
            match columns(form, &names, x) {
                Some(r) => rows.push(r),
                None => return Ok(None),
            }
        }
        let width = rows[0].len();
        let mut cols = Vec::with_capacity(width);
        for j in 0..width {
            let mut nums = Vec::new();
            let mut numeric = true;
            for r in &rows {
                if r[j].has_head("Missing") {
                    continue;
                }
                match number(k, &r[j])? {
                    Some(v) => nums.push(v),
                    None => {
                        numeric = false;
                        break;
                    }
                }
            }
            if numeric && !nums.is_empty() {
                let mean = nums.iter().sum::<f64>() / nums.len() as f64;
                // population standard deviation, as scikit-learn's StandardScaler
                let sd = (nums.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / nums.len() as f64).sqrt();
                cols.push(Col::Num { mean, sd });
            } else {
                let mut levels: Vec<Expr> = Vec::new();
                let mut seen: std::collections::HashSet<Expr, crate::expr::FxBuild> = Default::default();
                for r in &rows {
                    if !r[j].has_head("Missing") && seen.insert(r[j].clone()) {
                        levels.push(r[j].clone());
                    }
                }
                levels.sort_by(order);
                cols.push(Col::Nom { levels });
            }
        }
        Ok(Some(Features { form, names, cols }))
    }

    fn width(&self) -> usize {
        1 + self.cols.iter().map(|c| match c {
            Col::Num { .. } => 1,
            Col::Nom { levels } => levels.len(),
        }).sum::<usize>()
    }

    /// The numbers the model sees, starting with 1 for the intercept.
    fn encode(&self, k: &mut Kernel, x: &Expr) -> R<Option<Vec<f64>>> {
        let vals = match columns(self.form, &self.names, x) {
            Some(v) => v,
            None => return Ok(None),
        };
        let mut out = Vec::with_capacity(self.width());
        out.push(1.0);
        for (col, v) in self.cols.iter().zip(&vals) {
            match col {
                Col::Num { mean, sd } => {
                    let x = if v.has_head("Missing") { Some(*mean) } else { number(k, v)? };
                    let x = match x {
                        Some(x) => x,
                        None => return Ok(None),
                    };
                    out.push(if *sd > 0.0 { (x - mean) / sd } else { 0.0 });
                }
                Col::Nom { levels } => {
                    for l in levels {
                        out.push(if l == v { 1.0 } else { 0.0 });
                    }
                }
            }
        }
        Ok(Some(out))
    }

    fn to_expr(&self) -> Expr {
        let form = match self.form {
            Form::Scalar => Expr::string("Scalar"),
            Form::Vector(d) => Expr::list(vec![Expr::string("Vector"), Expr::int(d as i64)]),
            Form::Assoc => Expr::string("Association"),
        };
        let cols = self.cols.iter().map(|col| match col {
            Col::Num { mean, sd } => Expr::list(vec![Expr::string("Numerical"), Expr::Real(*mean), Expr::Real(*sd)]),
            Col::Nom { levels } => Expr::list(vec![Expr::string("Nominal"), Expr::list(levels.clone())]),
        });
        Expr::list(vec![form, Expr::list(self.names.clone()), Expr::list(cols.collect())])
    }

    fn from_expr(e: &Expr) -> Option<Features> {
        let a = e.args();
        let form = match a.first()? {
            f if f.as_str() == Some("Scalar") => Form::Scalar,
            f if f.as_str() == Some("Association") => Form::Assoc,
            f => Form::Vector(f.args().get(1)?.as_i64()? as usize),
        };
        let cols = a.get(2)?.args().iter().map(|c| match c.args().first()?.as_str()? {
            "Numerical" => Some(Col::Num { mean: crate::num::num_f64(&c.args()[1])?, sd: crate::num::num_f64(&c.args()[2])? }),
            _ => Some(Col::Nom { levels: c.args().get(1)?.args().to_vec() }),
        }).collect::<Option<Vec<Col>>>()?;
        Some(Features { form, names: a.get(1)?.args().to_vec(), cols })
    }
}

/// Training or test data as (examples, classes). Accepts {x1 -> c1, ...},
/// {x1, x2, ...} -> {c1, c2, ...}, <|c1 -> {x, ...}, c2 -> {...}|>, and a
/// Dataset or list of associations -> "column".
fn examples(e: &Expr) -> Option<(Vec<Expr>, Vec<Expr>)> {
    let ds_rows = |d: &Expr| -> Option<Vec<Expr>> {
        let d = if d.has_head("Dataset") { d.args().first()?.clone() } else { d.clone() };
        let rows = super::values(&d)?;
        rows.iter().all(is_assoc).then_some(rows)
    };
    if e.has_head("Rule") && e.args().len() == 2 {
        let (l, r) = (&e.args()[0], &e.args()[1]);
        if l.is_list() && r.is_list() && l.args().len() == r.args().len() && !l.args().is_empty() && !l.args().iter().all(is_assoc) {
            return Some((l.args().to_vec(), r.args().to_vec()));
        }
        if let (Some(rows), Some(_)) = (ds_rows(l), r.as_str().or_else(|| r.has_head("Key").then_some(""))) {
            let key = if r.has_head("Key") { r.args().first()?.clone() } else { r.clone() };
            let mut xs = Vec::with_capacity(rows.len());
            let mut ys = Vec::with_capacity(rows.len());
            for row in rows {
                let y = row.args().iter().find(|x| x.args()[0] == key)?.args()[1].clone();
                xs.push(make(row.args().iter().filter(|x| x.args()[0] != key).map(|x| (x.args()[0].clone(), x.args()[1].clone())).collect()));
                ys.push(y);
            }
            return (!xs.is_empty()).then_some((xs, ys));
        }
        return None;
    }
    if is_assoc(e) && e.args().iter().all(|r| r.args()[1].is_list()) {
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for r in e.args() {
            for x in r.args()[1].args() {
                xs.push(x.clone());
                ys.push(r.args()[0].clone());
            }
        }
        return (!xs.is_empty()).then_some((xs, ys));
    }
    if e.is_list() && !e.args().is_empty() && e.args().iter().all(|r| r.has_head("Rule") && r.args().len() == 2) {
        return Some((e.args().iter().map(|r| r.args()[0].clone()).collect(), e.args().iter().map(|r| r.args()[1].clone()).collect()));
    }
    None
}

/// Fitted coefficients: one vector (two classes) or one per class.
fn train_logistic(x: &[Vec<f64>], y: &[usize], classes: usize, lambda: f64) -> Option<Vec<Vec<f64>>> {
    let n = x.len();
    let p = x[0].len();
    // binary: one coefficient vector for the second class, as scikit-learn
    let kk = if classes == 2 { 1 } else { classes };
    let dim = kk * p;
    let mut w = vec![0.0; dim];
    let probs = |w: &[f64], xi: &[f64]| -> Vec<f64> {
        if kk == 1 {
            let t: f64 = xi.iter().zip(w).map(|(a, b)| a * b).sum();
            let p1 = sigmoid(t);
            vec![1.0 - p1, p1]
        } else {
            let s: Vec<f64> = (0..kk).map(|c| xi.iter().zip(&w[c * p..(c + 1) * p]).map(|(a, b)| a * b).sum()).collect();
            let m = s.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            let ex: Vec<f64> = s.iter().map(|v| (v - m).exp()).collect();
            let z: f64 = ex.iter().sum();
            ex.iter().map(|v| v / z).collect()
        }
    };
    let objective = |w: &[f64]| -> f64 {
        let mut f = 0.0;
        for i in 0..n {
            let pr = probs(w, &x[i]);
            f -= pr[y[i]].max(1e-300).ln();
        }
        for c in 0..kk {
            f += 0.5 * lambda * (1..p).map(|j| w[c * p + j].powi(2)).sum::<f64>();
        }
        f
    };
    let mut fval = objective(&w);
    for _ in 0..200 {
        let mut g = vec![0.0; dim];
        let mut h = vec![vec![0.0; dim]; dim];
        for i in 0..n {
            let pr = probs(&w, &x[i]);
            let xi = &x[i];
            if kk == 1 {
                let r = pr[1] - if y[i] == 1 { 1.0 } else { 0.0 };
                let wt = pr[1] * pr[0];
                for a in 0..p {
                    g[a] += r * xi[a];
                    for b in 0..=a {
                        h[a][b] += wt * xi[a] * xi[b];
                    }
                }
            } else {
                for c1 in 0..kk {
                    let r = pr[c1] - if y[i] == c1 { 1.0 } else { 0.0 };
                    for a in 0..p {
                        g[c1 * p + a] += r * xi[a];
                    }
                    for c2 in 0..=c1 {
                        let wt = pr[c1] * (if c1 == c2 { 1.0 } else { 0.0 } - pr[c2]);
                        for a in 0..p {
                            for b in 0..p {
                                let (ra, rb) = (c1 * p + a, c2 * p + b);
                                if rb <= ra {
                                    h[ra][rb] += wt * xi[a] * xi[b];
                                }
                            }
                        }
                    }
                }
            }
        }
        for c in 0..kk {
            for j in 0..p {
                let d = c * p + j;
                if j > 0 {
                    g[d] += lambda * w[d];
                    h[d][d] += lambda;
                }
                // a whisker on every diagonal keeps the softmax's free
                // intercept shift (and an empty column) from being singular
                h[d][d] += 1e-9;
            }
        }
        for a in 0..dim {
            for b in 0..a {
                h[b][a] = h[a][b];
            }
        }
        let step = spd_solve(&h, &g)?;
        // Newton step, halved until the objective goes down
        let mut t = 1.0;
        let mut accepted = false;
        for _ in 0..40 {
            let trial: Vec<f64> = w.iter().zip(&step).map(|(a, s)| a - t * s).collect();
            let ft = objective(&trial);
            if ft <= fval + 1e-12 * fval.abs().max(1.0) {
                let done = (fval - ft).abs() <= 1e-12 * fval.abs().max(1.0) && step.iter().map(|s| s.abs() * t).fold(0.0, f64::max) < 1e-9;
                w = trial;
                fval = ft;
                accepted = true;
                if done {
                    return Some(w.chunks(p).map(|c| c.to_vec()).collect());
                }
                break;
            }
            t /= 2.0;
        }
        if !accepted || g.iter().map(|v| v.abs()).fold(0.0, f64::max) < 1e-10 {
            break;
        }
    }
    Some(w.chunks(p).map(|c| c.to_vec()).collect())
}

fn classify(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    let who = "Classify";
    let data = match a.first() {
        Some(d) => d,
        None => return Ok(None),
    };
    // Method -> "LogisticRegression" or {"LogisticRegression", "L2Regularization" -> l}
    let mut lambda = 1.0;
    for o in &a[1..] {
        if !(o.has_head("Rule") && o.args().len() == 2) {
            return Ok(None);
        }
        let (key, v) = (&o.args()[0], &o.args()[1]);
        if key.is_sym("Method") {
            let (m, sub) = if v.is_list() && !v.args().is_empty() { (v.args()[0].clone(), v.args()[1..].to_vec()) } else { (v.clone(), vec![]) };
            if !(m.as_str() == Some("LogisticRegression") || m.is_sym("Automatic")) {
                k.message(who, "meth", &format!("Lemma's Classify has the method \"LogisticRegression\"; {} is not available.", crate::format::input_form(&m)));
                return Ok(None);
            }
            for s in sub {
                if s.has_head("Rule") && s.args().len() == 2 && s.args()[0].as_str() == Some("L2Regularization") {
                    match crate::num::num_f64(&s.args()[1]) {
                        Some(l) if l >= 0.0 => lambda = l,
                        _ => {
                            k.message(who, "reg", "\"L2Regularization\" must be a number, 0 or more.");
                            return Ok(None);
                        }
                    }
                }
            }
        } else {
            return Ok(None);
        }
    }
    let (xs, ys) = match examples(data) {
        Some(v) => v,
        None => {
            k.message(who, "data", "Training data are {example -> class, ...}, {examples} -> {classes}, <|class -> {examples}, ...|> or dataset -> \"column\".");
            return Ok(None);
        }
    };
    let feats = match Features::learn(k, &xs)? {
        Some(f) => f,
        None => {
            k.message(who, "form", "Every example must have the same form: a value, a list of the same length, or an association.");
            return Ok(None);
        }
    };
    let mut classes: Vec<Expr> = Vec::new();
    for y in &ys {
        if !classes.contains(y) {
            classes.push(y.clone());
        }
    }
    classes.sort_by(order);
    if classes.len() < 2 {
        k.message(who, "class", "The training data need at least two classes.");
        return Ok(None);
    }
    let mut x = Vec::with_capacity(xs.len());
    for ex in &xs {
        match feats.encode(k, ex)? {
            Some(v) => x.push(v),
            None => {
                k.message(who, "feat", &format!("The example {} does not fit the others.", crate::format::standard(ex)));
                return Ok(None);
            }
        }
    }
    let y: Vec<usize> = ys.iter().map(|v| classes.iter().position(|c| c == v).unwrap()).collect();
    let w = match train_logistic(&x, &y, classes.len(), lambda) {
        Some(w) => w,
        None => {
            k.message(who, "conv", "The fit did not converge; try a larger \"L2Regularization\".");
            return Ok(None);
        }
    };
    let info = make(vec![
        (Expr::string("Method"), Expr::string("LogisticRegression")),
        (Expr::string("L2Regularization"), Expr::Real(lambda)),
        (Expr::string("Classes"), Expr::list(classes)),
        (Expr::string("Features"), feats.to_expr()),
        (Expr::string("Coefficients"), Expr::list(w.iter().map(|r| reals(r)).collect())),
        (Expr::string("ExampleNumber"), Expr::int(xs.len() as i64)),
    ]);
    Ok(Some(c("ClassifierFunction", vec![info])))
}

/// Class probabilities for an encoded example.
fn predict(w: &[Vec<f64>], classes: usize, x: &[f64]) -> Vec<f64> {
    let dot = |r: &[f64]| r.iter().zip(x).map(|(a, b)| a * b).sum::<f64>();
    if classes == 2 {
        let p1 = sigmoid(dot(&w[0]));
        vec![1.0 - p1, p1]
    } else {
        let s: Vec<f64> = w.iter().map(|r| dot(r)).collect();
        let m = s.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let ex: Vec<f64> = s.iter().map(|v| (v - m).exp()).collect();
        let z: f64 = ex.iter().sum();
        ex.iter().map(|v| v / z).collect()
    }
}

struct Model {
    feats: Features,
    classes: Vec<Expr>,
    w: Vec<Vec<f64>>,
}

impl Model {
    fn from_info(info: &Expr) -> Option<Model> {
        let feats = Features::from_expr(&fit::prop(info, "Features")?)?;
        let classes = fit::prop(info, "Classes")?.args().to_vec();
        let w = fit::prop(info, "Coefficients")?.args().iter().map(|r| r.args().iter().map(crate::num::num_f64).collect::<Option<Vec<f64>>>()).collect::<Option<Vec<_>>>()?;
        Some(Model { feats, classes, w })
    }
    fn probs(&self, k: &mut Kernel, x: &Expr) -> R<Option<Vec<f64>>> {
        Ok(self.feats.encode(k, x)?.map(|v| predict(&self.w, self.classes.len(), &v)))
    }
    /// Is x one example, or a list of them?
    fn many(&self, x: &Expr) -> bool {
        if x.has_head("Dataset") {
            return true;
        }
        match self.feats.form {
            Form::Scalar => x.is_list(),
            Form::Vector(_) => x.is_list() && x.args().iter().all(|r| r.is_list()) && !x.args().is_empty(),
            Form::Assoc => x.is_list(),
        }
    }
}

fn argmax(p: &[f64]) -> usize {
    let mut best = 0;
    for (i, v) in p.iter().enumerate() {
        if *v > p[best] {
            best = i;
        }
    }
    best
}

/// c[x], c[x, "Probabilities"], c[x, "Probability" -> class], c["Classes"], ...
pub fn apply_classifier(k: &mut Kernel, info: &Expr, args: &[Expr]) -> R<Option<Expr>> {
    let m = match Model::from_info(info) {
        Some(m) => m,
        None => return Ok(None),
    };
    if args.len() == 1 {
        if let Some(name) = args[0].as_str() {
            return Ok(match name {
                "Classes" | "Method" | "L2Regularization" | "ExampleNumber" => fit::prop(info, name),
                "FeatureNames" => Some(Expr::list(m.feats.names.clone())),
                "Properties" => Some(Expr::list(["Classes", "Method", "L2Regularization", "ExampleNumber", "FeatureNames"].iter().map(|s| Expr::string(s)).collect())),
                _ => {
                    k.message("ClassifierFunction", "nprop", &format!("\"{}\" is not a property; c[\"Properties\"] lists them.", name));
                    None
                }
            });
        }
    }
    if args.is_empty() || args.len() > 2 {
        return Ok(None);
    }
    let what = args.get(1).cloned();
    let one = |k: &mut Kernel, x: &Expr| -> R<Option<Expr>> {
        let p = match m.probs(k, x)? {
            Some(p) => p,
            None => {
                k.message("ClassifierFunction", "feat", &format!("{} does not have the form of the training examples.", crate::format::standard(x)));
                return Ok(None);
            }
        };
        Ok(match &what {
            None => Some(m.classes[argmax(&p)].clone()),
            Some(w) if w.as_str() == Some("Probabilities") => Some(make(m.classes.iter().cloned().zip(p.iter().map(|v| Expr::Real(*v))).collect())),
            Some(w) if w.has_head("Rule") && w.args().len() == 2 && w.args()[0].as_str() == Some("Probability") => {
                let i = m.classes.iter().position(|c| *c == w.args()[1]);
                if i.is_none() {
                    k.message("ClassifierFunction", "class", &format!("{} is not one of the classes.", crate::format::input_form(&w.args()[1])));
                }
                i.map(|i| Expr::Real(p[i]))
            }
            Some(w) if w.as_str() == Some("Decision") => Some(m.classes[argmax(&p)].clone()),
            _ => None,
        })
    };
    if m.many(&args[0]) {
        let items = if args[0].has_head("Dataset") { super::values(&args[0].args()[0]).unwrap_or_default() } else { args[0].args().to_vec() };
        let mut out = Vec::with_capacity(items.len());
        for x in &items {
            match one(k, x)? {
                Some(v) => out.push(v),
                None => return Ok(None),
            }
        }
        return Ok(Some(Expr::list(out)));
    }
    one(k, &args[0])
}

// ---------------------------------------------------------------- measurements

fn measurements(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() < 2 || !a[0].has_head("ClassifierFunction") {
        return Ok(None);
    }
    let m = match Model::from_info(&a[0].args()[0]) {
        Some(m) => m,
        None => return Ok(None),
    };
    let (xs, ys) = match examples(&a[1]) {
        Some(v) => v,
        None => {
            k.message("ClassifierMeasurements", "data", "Test data take the same forms as training data.");
            return Ok(None);
        }
    };
    let mut probs = Vec::with_capacity(xs.len());
    let mut actual = Vec::with_capacity(xs.len());
    for (x, y) in xs.iter().zip(&ys) {
        let p = match m.probs(k, x)? {
            Some(p) => p,
            None => {
                k.message("ClassifierMeasurements", "feat", &format!("{} does not have the form of the training examples.", crate::format::standard(x)));
                return Ok(None);
            }
        };
        let i = match m.classes.iter().position(|c| c == y) {
            Some(i) => i,
            None => {
                k.message("ClassifierMeasurements", "class", &format!("{} is not one of the classifier's classes.", crate::format::standard(y)));
                return Ok(None);
            }
        };
        probs.push(reals(&p));
        actual.push(Expr::int(i as i64 + 1));
    }
    let info = make(vec![
        (Expr::string("Classes"), Expr::list(m.classes.clone())),
        (Expr::string("ActualIndices"), Expr::list(actual)),
        (Expr::string("Probabilities"), Expr::list(probs)),
    ]);
    let obj = c("ClassifierMeasurementsObject", vec![info.clone()]);
    if a.len() == 2 {
        return Ok(Some(obj));
    }
    apply_measurements(k, &info, &a[2..])
}

/// The area under the ROC curve for scores s, positives marked: the chance a
/// random positive scores above a random negative, ties counting half.
fn auc(s: &[f64], pos: &[bool]) -> f64 {
    let mut idx: Vec<usize> = (0..s.len()).collect();
    idx.sort_by(|&a, &b| s[a].total_cmp(&s[b]));
    let mut ranks = vec![0.0; s.len()];
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j + 1 < idx.len() && s[idx[j + 1]] == s[idx[i]] {
            j += 1;
        }
        let r = (i + j) as f64 / 2.0 + 1.0;
        for t in i..=j {
            ranks[idx[t]] = r;
        }
        i = j + 1;
    }
    let np = pos.iter().filter(|p| **p).count() as f64;
    let nn = pos.len() as f64 - np;
    if np == 0.0 || nn == 0.0 {
        return f64::NAN;
    }
    let rs: f64 = ranks.iter().zip(pos).filter(|(_, p)| **p).map(|(r, _)| r).sum();
    (rs - np * (np + 1.0) / 2.0) / (np * nn)
}

/// ROC points (false positive rate, true positive rate) as the threshold falls.
fn roc(s: &[f64], pos: &[bool]) -> Vec<(f64, f64)> {
    let mut idx: Vec<usize> = (0..s.len()).collect();
    idx.sort_by(|&a, &b| s[b].total_cmp(&s[a]));
    let np = pos.iter().filter(|p| **p).count().max(1) as f64;
    let nn = (pos.len() as f64 - pos.iter().filter(|p| **p).count() as f64).max(1.0);
    let (mut tp, mut fp) = (0.0, 0.0);
    let mut out = vec![(0.0, 0.0)];
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j < idx.len() && s[idx[j]] == s[idx[i]] {
            if pos[idx[j]] {
                tp += 1.0;
            } else {
                fp += 1.0;
            }
            j += 1;
        }
        out.push((fp / nn, tp / np));
        i = j;
    }
    out
}

pub fn apply_measurements(k: &mut Kernel, info: &Expr, args: &[Expr]) -> R<Option<Expr>> {
    if args.len() != 1 {
        return Ok(None);
    }
    if args[0].is_list() {
        let mut out = Vec::new();
        for p in args[0].args() {
            match apply_measurements(k, info, std::slice::from_ref(p))? {
                Some(v) => out.push(v),
                None => return Ok(None),
            }
        }
        return Ok(Some(Expr::list(out)));
    }
    let name = match args[0].as_str() {
        Some(n) => n,
        None => return Ok(None),
    };
    let classes = fit::prop(info, "Classes").map(|c| c.args().to_vec()).unwrap_or_default();
    let nc = classes.len();
    let actual: Vec<usize> = fit::prop(info, "ActualIndices").map(|l| l.args().iter().filter_map(|x| x.as_i64()).map(|i| i as usize - 1).collect()).unwrap_or_default();
    let probs: Vec<Vec<f64>> = fit::prop(info, "Probabilities").map(|l| l.args().iter().map(|r| r.args().iter().filter_map(crate::num::num_f64).collect()).collect()).unwrap_or_default();
    let pred: Vec<usize> = probs.iter().map(|p| argmax(p)).collect();
    let n = actual.len() as f64;
    let mut cm = vec![vec![0i64; nc]; nc];
    for (a, p) in actual.iter().zip(&pred) {
        cm[*a][*p] += 1;
    }
    let per_class = |f: &dyn Fn(usize) -> f64| make(classes.iter().cloned().enumerate().map(|(i, c)| (c, Expr::Real(f(i)))).collect());
    let precision = |i: usize| {
        let col: i64 = (0..nc).map(|a| cm[a][i]).sum();
        if col == 0 { f64::NAN } else { cm[i][i] as f64 / col as f64 }
    };
    let recall = |i: usize| {
        let row: i64 = cm[i].iter().sum();
        if row == 0 { f64::NAN } else { cm[i][i] as f64 / row as f64 }
    };
    let scores = |i: usize| -> (Vec<f64>, Vec<bool>) { (probs.iter().map(|p| p[i]).collect(), actual.iter().map(|a| *a == i).collect()) };
    Ok(match name {
        "Accuracy" => Some(Expr::Real((0..nc).map(|i| cm[i][i]).sum::<i64>() as f64 / n)),
        "Error" => Some(Expr::Real(1.0 - (0..nc).map(|i| cm[i][i]).sum::<i64>() as f64 / n)),
        // rows are the actual classes, columns the predicted ones
        "ConfusionMatrix" => Some(Expr::list(cm.iter().map(|r| Expr::list(r.iter().map(|v| Expr::int(*v)).collect())).collect())),
        "Precision" => Some(per_class(&precision)),
        "Recall" => Some(per_class(&recall)),
        "Specificity" => Some(per_class(&|i| {
            let neg: i64 = (0..nc).filter(|a| *a != i).map(|a| cm[a].iter().sum::<i64>()).sum();
            let tn: i64 = (0..nc).filter(|a| *a != i).map(|a| (0..nc).filter(|p| *p != i).map(|p| cm[a][p]).sum::<i64>()).sum();
            if neg == 0 { f64::NAN } else { tn as f64 / neg as f64 }
        })),
        // 2TP/(2TP + FP + FN): 0 for a class that occurs but is never predicted
        "F1Score" => Some(per_class(&|i| {
            let tp = cm[i][i] as f64;
            let fp: f64 = (0..nc).filter(|a| *a != i).map(|a| cm[a][i] as f64).sum();
            let fn_: f64 = (0..nc).filter(|p| *p != i).map(|p| cm[i][p] as f64).sum();
            if tp + fp + fn_ == 0.0 { f64::NAN } else { 2.0 * tp / (2.0 * tp + fp + fn_) }
        })),
        "AreaUnderROCCurve" => Some(per_class(&|i| {
            let (s, pos) = scores(i);
            auc(&s, &pos)
        })),
        "LogLikelihood" => Some(Expr::Real(actual.iter().zip(&probs).map(|(a, p)| p[*a].max(1e-300).ln()).sum())),
        "MeanCrossEntropy" => Some(Expr::Real(-actual.iter().zip(&probs).map(|(a, p)| p[*a].max(1e-300).ln()).sum::<f64>() / n)),
        "ClassPriors" => Some(per_class(&|i| actual.iter().filter(|a| **a == i).count() as f64 / n)),
        "ActualClasses" => Some(Expr::list(actual.iter().map(|a| classes[*a].clone()).collect())),
        "PredictedClasses" => Some(Expr::list(pred.iter().map(|p| classes[*p].clone()).collect())),
        "Probabilities" => Some(Expr::list(probs.iter().map(|p| make(classes.iter().cloned().zip(p.iter().map(|v| Expr::Real(*v))).collect())).collect())),
        "ROCCurve" => {
            // one curve for the second class of two; one per class otherwise
            let which: Vec<usize> = if nc == 2 { vec![1] } else { (0..nc).collect() };
            let mut series = Vec::new();
            let mut legends = Vec::new();
            for i in which {
                let (s, pos) = scores(i);
                series.push(Expr::list(roc(&s, &pos).into_iter().map(|(x, y)| reals(&[x, y])).collect()));
                legends.push(Expr::string(&crate::format::standard(&classes[i])));
            }
            series.push(Expr::list(vec![reals(&[0.0, 0.0]), reals(&[1.0, 1.0])]));
            let mut opts = vec![
                c("Rule", vec![Expr::sym("AxesLabel"), Expr::list(vec![Expr::string("false positive rate"), Expr::string("true positive rate")])]),
                c("Rule", vec![Expr::sym("PlotRange"), Expr::list(vec![reals(&[0.0, 1.0]), reals(&[0.0, 1.0])])]),
                c("Rule", vec![Expr::sym("AspectRatio"), Expr::int(1)]),
            ];
            if nc > 2 {
                legends.push(Expr::string("chance"));
                opts.push(c("Rule", vec![Expr::sym("PlotLegends"), Expr::list(legends)]));
            }
            let mut args = vec![Expr::list(series)];
            args.extend(opts);
            Some(k.eval(&c("ListLinePlot", args))?)
        }
        "ConfusionMatrixPlot" => Some(confusion_plot(k, &classes, &cm)?),
        "Properties" => Some(Expr::list(
            ["Accuracy", "Error", "ConfusionMatrix", "ConfusionMatrixPlot", "Precision", "Recall", "Specificity", "F1Score", "AreaUnderROCCurve", "ROCCurve", "LogLikelihood", "MeanCrossEntropy", "ClassPriors", "ActualClasses", "PredictedClasses", "Probabilities"]
                .iter()
                .map(|s| Expr::string(s))
                .collect(),
        )),
        _ => {
            k.message("ClassifierMeasurements", "nprop", &format!("\"{}\" is not a measurement; [\"Properties\"] lists them.", name));
            None
        }
    })
}

/// The confusion matrix as a grid of counts, shaded by row share; actual
/// classes down the side, predicted across the top.
fn confusion_plot(k: &mut Kernel, classes: &[Expr], cm: &[Vec<i64>]) -> R<Expr> {
    let n = classes.len();
    let mut prims = vec![c("EdgeForm", vec![c("GrayLevel", vec![Expr::Real(0.85)])])];
    for (i, row) in cm.iter().enumerate() {
        let total: i64 = row.iter().sum::<i64>().max(1);
        for (j, v) in row.iter().enumerate() {
            let share = *v as f64 / total as f64;
            let (x0, y0) = (j as f64, (n - 1 - i) as f64);
            let col = if i == j { [0.20, 0.55, 0.35] } else { [0.80, 0.25, 0.15] };
            let mix = |c: f64| 1.0 - share * (1.0 - c);
            prims.push(c("RGBColor", vec![Expr::Real(mix(col[0])), Expr::Real(mix(col[1])), Expr::Real(mix(col[2]))]));
            prims.push(c("Rectangle", vec![reals(&[x0, y0]), reals(&[x0 + 1.0, y0 + 1.0])]));
            prims.push(c("GrayLevel", vec![Expr::Real(if share > 0.6 { 1.0 } else { 0.1 })]));
            prims.push(c("Text", vec![Expr::string(&v.to_string()), reals(&[x0 + 0.5, y0 + 0.5])]));
        }
    }
    let label = |e: &Expr| Expr::string(&crate::format::standard(e));
    let xt = Expr::list(classes.iter().enumerate().map(|(j, cl)| Expr::list(vec![Expr::Real(j as f64 + 0.5), label(cl)])).collect());
    let yt = Expr::list(classes.iter().enumerate().map(|(i, cl)| Expr::list(vec![Expr::Real((n - 1 - i) as f64 + 0.5), label(cl)])).collect());
    k.eval(&c(
        "Graphics",
        vec![
            Expr::list(prims),
            c("Rule", vec![Expr::sym("Frame"), Expr::sym("True")]),
            c("Rule", vec![Expr::sym("FrameTicks"), Expr::list(vec![yt.clone(), xt.clone()])]),
            c("Rule", vec![Expr::sym("Ticks"), Expr::list(vec![xt, yt])]),
            c("Rule", vec![Expr::sym("FrameLabel"), Expr::list(vec![Expr::string("predicted"), Expr::string("actual")])]),
            c("Rule", vec![Expr::sym("PlotRange"), Expr::list(vec![reals(&[0.0, n as f64]), reals(&[0.0, n as f64])])]),
            c("Rule", vec![Expr::sym("AspectRatio"), Expr::int(1)]),
            c("Rule", vec![Expr::sym("ImageSize"), Expr::int(260)]),
        ],
    ))
}

// ---------------------------------------------------------------- clustering

fn uniform(k: &mut Kernel) -> f64 {
    (k.random_u64() >> 11) as f64 / (1u64 << 53) as f64
}

fn dist2(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum()
}

/// k-means: greedy k-means++ starts (each new center the best of 2 + ln k
/// candidates, as scikit-learn), 10 restarts, the lowest within-cluster sum
/// of squares kept. Labels are 0.., numbered in order of first appearance.
fn kmeans(k: &mut Kernel, pts: &[Vec<f64>], kk: usize) -> (Vec<usize>, f64) {
    let n = pts.len();
    let mut best: Option<(Vec<usize>, f64)> = None;
    for _ in 0..10 {
        // k-means++: each new center chosen with probability proportional to
        // its squared distance from the nearest center so far
        let mut centers: Vec<Vec<f64>> = vec![pts[(uniform(k) * n as f64) as usize % n].clone()];
        let mut d: Vec<f64> = pts.iter().map(|p| dist2(p, &centers[0])).collect();
        let trials = 2 + (kk as f64).ln() as usize;
        while centers.len() < kk {
            let total: f64 = d.iter().sum();
            let mut best_c: Option<(usize, f64, Vec<f64>)> = None;
            for _ in 0..trials {
                let cand = if total <= 0.0 {
                    (uniform(k) * n as f64) as usize % n
                } else {
                    let mut r = uniform(k) * total;
                    let mut idx = n - 1;
                    for (i, di) in d.iter().enumerate() {
                        r -= di;
                        if r <= 0.0 {
                            idx = i;
                            break;
                        }
                    }
                    idx
                };
                // the candidate that leaves the least total distance wins
                let nd: Vec<f64> = pts.iter().zip(&d).map(|(p, di)| di.min(dist2(p, &pts[cand]))).collect();
                let pot: f64 = nd.iter().sum();
                if best_c.as_ref().is_none_or(|b| pot < b.1) {
                    best_c = Some((cand, pot, nd));
                }
            }
            let (next, _, nd) = best_c.unwrap();
            centers.push(pts[next].clone());
            d = nd;
        }
        let mut labels = vec![0usize; n];
        for _ in 0..300 {
            let mut changed = false;
            for (i, p) in pts.iter().enumerate() {
                let mut bi = 0;
                let mut bd = f64::INFINITY;
                for (j, cn) in centers.iter().enumerate() {
                    let dd = dist2(p, cn);
                    if dd < bd {
                        bd = dd;
                        bi = j;
                    }
                }
                if labels[i] != bi {
                    labels[i] = bi;
                    changed = true;
                }
            }
            let dim = pts[0].len();
            let mut sums = vec![vec![0.0; dim]; kk];
            let mut counts = vec![0usize; kk];
            for (p, l) in pts.iter().zip(&labels) {
                counts[*l] += 1;
                for (s, v) in sums[*l].iter_mut().zip(p) {
                    *s += v;
                }
            }
            for j in 0..kk {
                if counts[j] > 0 {
                    centers[j] = sums[j].iter().map(|s| s / counts[j] as f64).collect();
                } else {
                    // an empty cluster takes the point farthest from its center
                    let far = (0..n).max_by(|&a, &b| dist2(&pts[a], &centers[labels[a]]).total_cmp(&dist2(&pts[b], &centers[labels[b]]))).unwrap();
                    centers[j] = pts[far].clone();
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        let inertia: f64 = pts.iter().zip(&labels).map(|(p, l)| dist2(p, &centers[*l])).sum();
        if best.as_ref().is_none_or(|b| inertia < b.1) {
            best = Some((labels, inertia));
        }
    }
    let (labels, inertia) = best.unwrap();
    // number clusters by first appearance
    let mut map = vec![usize::MAX; kk];
    let mut next = 0;
    let labels = labels
        .into_iter()
        .map(|l| {
            if map[l] == usize::MAX {
                map[l] = next;
                next += 1;
            }
            map[l]
        })
        .collect();
    (labels, inertia)
}

fn clusters(k: &mut Kernel, name: &str, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() < 2 {
        if a.len() == 1 {
            k.message(name, "k", "Give the number of clusters: Lemma's k-means needs it, as in FindClusters[data, 3].");
        }
        return Ok(None);
    }
    for o in &a[2..] {
        let ok = o.has_head("Rule") && o.args().len() == 2 && o.args()[0].is_sym("Method") && (o.args()[1].as_str() == Some("KMeans") || o.args()[1].is_sym("Automatic"));
        if !ok {
            k.message(name, "meth", "Lemma clusters with Method -> \"KMeans\".");
            return Ok(None);
        }
    }
    // FindClusters[{x1 -> l1, ...}, k] clusters the x's and returns the l's
    let (data, out): (Vec<Expr>, Vec<Expr>) = match &a[0] {
        d if d.is_list() && !d.args().is_empty() && d.args().iter().all(|r| r.has_head("Rule") && r.args().len() == 2) => {
            (d.args().iter().map(|r| r.args()[0].clone()).collect(), d.args().iter().map(|r| r.args()[1].clone()).collect())
        }
        d if d.is_list() && !d.args().is_empty() => (d.args().to_vec(), d.args().to_vec()),
        // FindClusters[{x1, ...} -> {l1, ...}, k]
        d if d.has_head("Rule") && d.args().len() == 2 && d.args()[0].is_list() && d.args()[1].is_list() && !d.args()[0].args().is_empty() => {
            if d.args()[0].args().len() != d.args()[1].args().len() {
                k.message(name, "len", "The data and the labels must have the same length.");
                return Ok(None);
            }
            (d.args()[0].args().to_vec(), d.args()[1].args().to_vec())
        }
        _ => return Ok(None),
    };
    let kk = match a[1].as_i64() {
        Some(v) if v >= 1 => v as usize,
        _ => return Ok(None),
    };
    let mut pts = Vec::with_capacity(data.len());
    for x in &data {
        let row: Option<Vec<f64>> = if x.is_list() { x.args().iter().map(|v| crate::num::num_f64(v).filter(|f| f.is_finite())).collect() } else { crate::num::num_f64(x).filter(|f| f.is_finite()).map(|f| vec![f]) };
        match row {
            Some(r) if pts.is_empty() || r.len() == pts.first().map_or(0, |p: &Vec<f64>| p.len()) => pts.push(r),
            _ => {
                k.message(name, "num", "The data must be numbers, or numeric vectors of one length.");
                return Ok(None);
            }
        }
    }
    if kk > pts.len() {
        k.message(name, "k", "There are more clusters than data points.");
        return Ok(None);
    }
    let (labels, _) = kmeans(k, &pts, kk);
    Ok(Some(if name == "ClusteringComponents" {
        Expr::list(labels.iter().map(|l| Expr::int(*l as i64 + 1)).collect())
    } else {
        let mut groups = vec![Vec::new(); kk];
        for (l, x) in labels.iter().zip(out) {
            groups[*l].push(x);
        }
        Expr::list(groups.into_iter().filter(|g| !g.is_empty()).map(Expr::list).collect())
    }))
}

// ---------------------------------------------------------------- PCA

/// PrincipalComponents[m]: the data in the coordinates of the principal axes
/// of its covariance (or, with Method -> "Correlation", of its correlation),
/// strongest first. Each axis points so that its largest loading is positive.
fn principal_components(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.is_empty() || !a[0].is_list() || a[0].args().len() < 2 {
        return Ok(None);
    }
    let mut corr = false;
    for o in &a[1..] {
        match (o.has_head("Rule") && o.args().len() == 2 && o.args()[0].is_sym("Method")).then(|| o.args()[1].as_str()).flatten() {
            Some("Correlation") => corr = true,
            Some("Covariance") => {}
            _ => return Ok(None),
        }
    }
    let rows: Option<Vec<Vec<f64>>> = a[0].args().iter().map(|r| r.args().iter().map(|v| crate::num::num_f64(v).filter(|f| f.is_finite())).collect::<Option<Vec<f64>>>().filter(|v| r.is_list() && !v.is_empty())).collect();
    let mut x = match rows {
        Some(r) if r.iter().all(|v| v.len() == r[0].len()) => r,
        _ => {
            k.message("PrincipalComponents", "mat", "The data must be a numeric matrix: one row per observation.");
            return Ok(None);
        }
    };
    let (n, p) = (x.len(), x[0].len());
    for j in 0..p {
        let mean = x.iter().map(|r| r[j]).sum::<f64>() / n as f64;
        let sd = (x.iter().map(|r| (r[j] - mean).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt();
        for r in x.iter_mut() {
            r[j] -= mean;
            if corr && sd > 0.0 {
                r[j] /= sd;
            }
        }
    }
    let cov: Vec<Vec<f64>> = (0..p).map(|i| (0..p).map(|j| x.iter().map(|r| r[i] * r[j]).sum::<f64>() / (n - 1) as f64).collect()).collect();
    let (vals, vecs) = crate::linalg::numeric::jacobi(&cov);
    let mut idx: Vec<usize> = (0..p).collect();
    idx.sort_by(|&a, &b| vals[b].total_cmp(&vals[a]));
    let axes: Vec<Vec<f64>> = idx
        .iter()
        .map(|&i| {
            let v = &vecs[i];
            let big = v.iter().cloned().fold(0.0f64, |m, t| if t.abs() > m.abs() { t } else { m });
            if big < 0.0 { v.iter().map(|t| -t).collect() } else { v.clone() }
        })
        .collect();
    Ok(Some(Expr::list(x.iter().map(|r| reals(&axes.iter().map(|ax| ax.iter().zip(r).map(|(a, b)| a * b).sum()).collect::<Vec<f64>>())).collect())))
}

/// How a classifier or its measurements print: a summary, as in Mathematica,
/// not the coefficients inside.
pub fn summary(e: &Expr) -> Option<String> {
    let info = e.args().first()?;
    let classes = fit::prop(info, "Classes")?.args().len();
    if e.has_head("ClassifierFunction") {
        let feats = Features::from_expr(&fit::prop(info, "Features")?)?;
        let nf = feats.cols.len();
        return Some(format!(
            "ClassifierFunction[LogisticRegression, {} classes, {} feature{}, {} examples]",
            classes,
            nf,
            if nf == 1 { "" } else { "s" },
            crate::format::standard(&fit::prop(info, "ExampleNumber")?)
        ));
    }
    let n = fit::prop(info, "ActualIndices")?.args().len();
    Some(format!("ClassifierMeasurementsObject[{} classes, {} test examples]", classes, n))
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    if !NAMES.contains(&name) {
        return None;
    }
    Some(match name {
        "LogitModelFit" => logit_model_fit(k, e),
        "Classify" => classify(k, e),
        "ClassifierMeasurements" => measurements(k, e),
        "FindClusters" | "ClusteringComponents" => clusters(k, name, e),
        "PrincipalComponents" => principal_components(k, e),
        _ => Ok(None),
    })
}
