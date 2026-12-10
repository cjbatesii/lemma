//! Hypothesis tests and confidence intervals: TTest, PairedTTest, ANOVA,
//! CorrelationTest, IndependenceTest, MeanCI and MeanDifferenceCI.
//!
//! A test gives its p-value; a property such as "TestStatistic",
//! "TestDataTable" or "TestConclusion" asks for something else.

use super::assoc::make;
use super::fit::{beta_reg, t_pvalue};
use super::c;
use crate::eval::{Kernel, R};
use crate::expr::Expr;

fn split(args: &[Expr]) -> (Vec<Expr>, Vec<(String, Expr)>) {
    let mut pos = Vec::new();
    let mut opts = Vec::new();
    for a in args {
        if (a.has_head("Rule") || a.has_head("RuleDelayed")) && a.args().len() == 2 {
            if let Some(n) = a.args()[0].sym_name() {
                opts.push((n.to_string(), a.args()[1].clone()));
                continue;
            }
        }
        pos.push(a.clone());
    }
    (pos, opts)
}

fn opt<'a>(opts: &'a [(String, Expr)], name: &str) -> Option<&'a Expr> {
    opts.iter().find(|(n, _)| n == name).map(|(_, v)| v)
}

fn nums(k: &mut Kernel, e: &Expr) -> R<Option<Vec<f64>>> {
    let v = match super::values(e) {
        Some(v) => v,
        None => return Ok(None),
    };
    let mut out = Vec::new();
    for x in v {
        if x.has_head("Missing") {
            continue;
        }
        match crate::builtins::arith::nvalue(k, &x)? {
            Some(f) if f.is_finite() => out.push(f),
            _ => return Ok(None),
        }
    }
    Ok(Some(out))
}

fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / x.len() as f64
}

fn var(x: &[f64]) -> f64 {
    let m = mean(x);
    x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (x.len() as f64 - 1.0)
}

/// t-distribution CDF.
fn t_cdf(t: f64, df: f64) -> f64 {
    let b = 0.5 * beta_reg(df / 2.0, 0.5, df / (df + t * t));
    if t <= 0.0 {
        b
    } else {
        1.0 - b
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Alt {
    Unequal,
    Less,
    Greater,
}

fn alternative(opts: &[(String, Expr)]) -> Alt {
    match opt(opts, "AlternativeHypothesis").and_then(|v| v.as_str()) {
        Some("Less") => Alt::Less,
        Some("Greater") => Alt::Greater,
        _ => Alt::Unequal,
    }
}

fn t_p(t: f64, df: f64, alt: Alt) -> f64 {
    match alt {
        Alt::Unequal => t_pvalue(t, df),
        Alt::Less => t_cdf(t, df),
        Alt::Greater => 1.0 - t_cdf(t, df),
    }
}

struct Outcome {
    test: &'static str,
    stat: f64,
    p: f64,
    df: Option<f64>,
    /// "the mean of the population is equal to 0", for the conclusion
    null: String,
    extra: Vec<(String, Expr)>,
}

fn percent(alpha: f64) -> String {
    let p = alpha * 100.0;
    if (p - p.round()).abs() < 1e-9 {
        format!("{}", p.round() as i64)
    } else {
        format!("{}", p)
    }
}

/// The p-value, or the property asked for.
fn report(k: &mut Kernel, who: &str, o: &Outcome, prop: Option<&Expr>, opts: &[(String, Expr)]) -> R<Option<Expr>> {
    let alpha = match opt(opts, "SignificanceLevel") {
        Some(v) => crate::builtins::arith::nvalue(k, v)?.unwrap_or(0.05),
        None => 0.05,
    };
    let df_expr = |d: f64| if (d - d.round()).abs() < 1e-12 { Expr::int(d.round() as i64) } else { Expr::Real(d) };
    let one = |name: &str| -> Option<Expr> {
        Some(match name {
            "PValue" => Expr::Real(o.p),
            "TestStatistic" => Expr::Real(o.stat),
            "TestData" => Expr::list(vec![Expr::Real(o.stat), Expr::Real(o.p)]),
            "DegreesOfFreedom" => df_expr(o.df?),
            "TestDataTable" => c(
                "TableForm",
                vec![Expr::list(vec![
                    Expr::list(vec![Expr::string(""), Expr::string("Statistic"), Expr::string("P-Value")]),
                    Expr::list(vec![Expr::string(o.test), Expr::Real(o.stat), Expr::Real(o.p)]),
                ])],
            ),
            "TestConclusion" => Expr::string(&format!(
                "The null hypothesis that {} is {} at the {} percent level based on the {}.",
                o.null,
                if o.p < alpha { "rejected" } else { "not rejected" },
                percent(alpha),
                o.test
            )),
            _ => o.extra.iter().find(|(n, _)| n == name)?.1.clone(),
        })
    };
    match prop {
        None => Ok(Some(Expr::Real(o.p))),
        Some(p) if p.is_sym("All") => {
            let mut pairs = Vec::new();
            for n in ["TestStatistic", "PValue", "DegreesOfFreedom", "TestConclusion"] {
                if let Some(v) = one(n) {
                    pairs.push((Expr::string(n), v));
                }
            }
            for (n, v) in &o.extra {
                pairs.push((Expr::string(n), v.clone()));
            }
            Ok(Some(make(pairs)))
        }
        Some(p) if p.is_list() => {
            let mut out = Vec::new();
            for q in p.args() {
                match q.as_str().and_then(one) {
                    Some(v) => out.push(v),
                    None => return Ok(None),
                }
            }
            Ok(Some(Expr::list(out)))
        }
        Some(p) => match p.as_str() {
            Some(name) => match one(name) {
                Some(v) => Ok(Some(v)),
                None => {
                    k.message(who, "nprop", &format!("\"{}\" is not a property of the test.", name));
                    Ok(None)
                }
            },
            None => Ok(None),
        },
    }
}

fn two_samples(e: &Expr) -> bool {
    e.is_list() && e.args().len() == 2 && e.args().iter().all(|x| x.is_list() && x.args().len() >= 2)
}

/// Welch (default) or pooled two-sample t statistic and degrees of freedom.
fn two_sample_t(x: &[f64], y: &[f64], mu: f64, pooled: bool) -> (f64, f64) {
    let (n1, n2) = (x.len() as f64, y.len() as f64);
    let (v1, v2) = (var(x), var(y));
    let d = mean(x) - mean(y) - mu;
    if pooled {
        let sp = ((n1 - 1.0) * v1 + (n2 - 1.0) * v2) / (n1 + n2 - 2.0);
        (d / (sp * (1.0 / n1 + 1.0 / n2)).sqrt(), n1 + n2 - 2.0)
    } else {
        let (a, b) = (v1 / n1, v2 / n2);
        (d / (a + b).sqrt(), (a + b).powi(2) / (a * a / (n1 - 1.0) + b * b / (n2 - 1.0)))
    }
}

fn equal_variance(opts: &[(String, Expr)]) -> bool {
    // VerifyTestAssumptions -> {"EqualVariance" -> True}, or EqualVariances -> True
    if let Some(v) = opt(opts, "EqualVariances") {
        return v.is_true();
    }
    match opt(opts, "VerifyTestAssumptions") {
        Some(v) => {
            let rules: Vec<Expr> = if v.is_list() { v.args().to_vec() } else { vec![v.clone()] };
            rules.iter().any(|r| r.has_head("Rule") && r.args()[0].as_str() == Some("EqualVariance") && r.args()[1].is_true())
        }
        None => false,
    }
}

fn fmt_num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        crate::format::standard(&Expr::Real(v))
    }
}

fn ttest(k: &mut Kernel, e: &Expr, paired: bool) -> R<Option<Expr>> {
    let who = if paired { "PairedTTest" } else { "TTest" };
    let (pos, opts) = split(e.args());
    let data = match pos.first() {
        Some(d) => d.clone(),
        None => return Ok(None),
    };
    // TTest[data, mu0, prop] or TTest[data, prop]
    let (mu, prop) = match pos.get(1) {
        Some(p) if p.as_str().is_some() || p.is_sym("All") || p.is_list() => (0.0, Some(p.clone())),
        Some(m) => match crate::builtins::arith::nvalue(k, m)? {
            Some(v) => (v, pos.get(2).cloned()),
            None => return Ok(None),
        },
        None => (0.0, None),
    };
    let alt = alternative(&opts);
    let o = if two_samples(&data) {
        let (x, y) = match (nums(k, &data.args()[0])?, nums(k, &data.args()[1])?) {
            (Some(x), Some(y)) if x.len() >= 2 && y.len() >= 2 => (x, y),
            _ => return Ok(None),
        };
        if paired {
            if x.len() != y.len() {
                k.message(who, "len", "The two samples must have the same length for a paired test.");
                return Ok(None);
            }
            let d: Vec<f64> = x.iter().zip(&y).map(|(a, b)| a - b).collect();
            let n = d.len() as f64;
            let t = (mean(&d) - mu) / (var(&d) / n).sqrt();
            Outcome { test: "Paired T test", stat: t, p: t_p(t, n - 1.0, alt), df: Some(n - 1.0), null: format!("the mean difference is equal to {}", fmt_num(mu)), extra: vec![] }
        } else {
            let pooled = equal_variance(&opts);
            let (t, df) = two_sample_t(&x, &y, mu, pooled);
            Outcome {
                test: "T test",
                stat: t,
                p: t_p(t, df, alt),
                df: Some(df),
                null: format!("the mean difference of the populations is equal to {}", fmt_num(mu)),
                extra: vec![],
            }
        }
    } else {
        if paired {
            return Ok(None);
        }
        let x = match nums(k, &data)? {
            Some(x) if x.len() >= 2 => x,
            _ => return Ok(None),
        };
        let n = x.len() as f64;
        let t = (mean(&x) - mu) / (var(&x) / n).sqrt();
        Outcome { test: "T test", stat: t, p: t_p(t, n - 1.0, alt), df: Some(n - 1.0), null: format!("the mean of the population is equal to {}", fmt_num(mu)), extra: vec![] }
    };
    report(k, if paired { "PairedTTest" } else { "TTest" }, &o, prop.as_ref(), &opts)
}

/// Groups for ANOVA: {{group, value}, ...} or a list of samples.
/// Labelled groups of numbers.
type Groups = Vec<(Expr, Vec<f64>)>;

fn groups(k: &mut Kernel, data: &Expr) -> R<Option<Groups>> {
    if !data.is_list() || data.args().is_empty() {
        return Ok(None);
    }
    let pairs = data.args().iter().all(|r| r.is_list() && r.args().len() == 2 && !r.args()[0].is_list());
    let samples = data.args().iter().all(|r| r.is_list() && !r.args().is_empty() && r.args().iter().all(|x| !x.is_list()));
    let mut out: Vec<(Expr, Vec<f64>)> = Vec::new();
    if pairs && !(samples && data.args().iter().all(|r| r.args().len() == 2) && data.args().len() <= 2) {
        for r in data.args() {
            let v = match crate::builtins::arith::nvalue(k, &r.args()[1])? {
                Some(v) => v,
                None => return Ok(None),
            };
            let g = r.args()[0].clone();
            match out.iter_mut().find(|x| x.0 == g) {
                Some(x) => x.1.push(v),
                None => out.push((g, vec![v])),
            }
        }
    } else if samples || super::assoc::is_assoc(data) {
        let keys: Vec<Expr> = if super::assoc::is_assoc(data) { data.args().iter().map(|r| r.args()[0].clone()).collect() } else { (1..=data.args().len()).map(|i| Expr::int(i as i64)).collect() };
        for (g, s) in keys.into_iter().zip(super::values(data).unwrap()) {
            match nums(k, &s)? {
                Some(v) => out.push((g, v)),
                None => return Ok(None),
            }
        }
    } else {
        return Ok(None);
    }
    Ok(Some(out))
}

fn anova(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.is_empty() {
        return Ok(None);
    }
    let gs = match groups(k, &a[0])? {
        Some(g) if g.len() >= 2 && g.iter().all(|x| !x.1.is_empty()) => g,
        _ => {
            k.message("ANOVA", "data", "ANOVA needs {{group, value}, ...} pairs, or a list of at least two samples.");
            return Ok(None);
        }
    };
    let all: Vec<f64> = gs.iter().flat_map(|g| g.1.iter().cloned()).collect();
    let n = all.len() as f64;
    let kk = gs.len() as f64;
    if n <= kk {
        return Ok(None);
    }
    let grand = mean(&all);
    let ssb: f64 = gs.iter().map(|g| g.1.len() as f64 * (mean(&g.1) - grand).powi(2)).sum();
    let ssw: f64 = gs.iter().map(|g| {
        let m = mean(&g.1);
        g.1.iter().map(|v| (v - m).powi(2)).sum::<f64>()
    }).sum();
    let (dfb, dfw) = (kk - 1.0, n - kk);
    let (msb, msw) = (ssb / dfb, ssw / dfw);
    let f = msb / msw;
    let p = beta_reg(dfw / 2.0, dfb / 2.0, dfw / (dfw + dfb * f));
    let r = |v: f64| Expr::Real(v);
    let i = |v: f64| Expr::int(v as i64);
    let s = |t: &str| Expr::string(t);
    let table = c(
        "TableForm",
        vec![Expr::list(vec![
            Expr::list(vec![s(""), s("DF"), s("SumOfSq"), s("MeanSq"), s("FRatio"), s("PValue")]),
            Expr::list(vec![s("Model"), i(dfb), r(ssb), r(msb), r(f), r(p)]),
            Expr::list(vec![s("Error"), i(dfw), r(ssw), r(msw), s(""), s("")]),
            Expr::list(vec![s("Total"), i(n - 1.0), r(ssb + ssw), s(""), s(""), s("")]),
        ])],
    );
    let mut cell = vec![(s("All"), r(grand))];
    for g in &gs {
        cell.push((g.0.clone(), r(mean(&g.1))));
    }
    let out = make(vec![(s("ANOVA"), table), (s("FRatio"), r(f)), (s("PValue"), r(p)), (s("CellMeans"), make(cell))]);
    match a.get(1).and_then(|x| x.as_str()) {
        Some(prop) => Ok(out.args().iter().find(|x| x.args()[0].as_str() == Some(prop)).map(|x| x.args()[1].clone())),
        None => Ok(Some(out)),
    }
}

/// Pearson correlation test of two numeric samples.
fn correlation_outcome(x: &[f64], y: &[f64], alt: Alt) -> Outcome {
    let (mx, my) = (mean(x), mean(y));
    let sxy: f64 = x.iter().zip(y).map(|(a, b)| (a - mx) * (b - my)).sum();
    let sxx: f64 = x.iter().map(|a| (a - mx).powi(2)).sum();
    let syy: f64 = y.iter().map(|b| (b - my).powi(2)).sum();
    let rr = sxy / (sxx * syy).sqrt();
    let df = x.len() as f64 - 2.0;
    let t = rr * (df / (1.0 - rr * rr)).sqrt();
    Outcome {
        test: "Pearson Correlation test",
        stat: rr,
        p: t_p(t, df, alt),
        df: Some(df),
        null: "the correlation is equal to 0".to_string(),
        extra: vec![("TStatistic".to_string(), Expr::Real(t))],
    }
}

fn pair_args(e: &Expr) -> Option<(Expr, Expr)> {
    if e.is_list() && e.args().len() == 2 && e.args().iter().all(|x| x.is_list()) {
        return Some((e.args()[0].clone(), e.args()[1].clone()));
    }
    // a list of {x, y} pairs
    if e.is_list() && e.args().len() >= 3 && e.args().iter().all(|r| r.is_list() && r.args().len() == 2) {
        let x = Expr::list(e.args().iter().map(|r| r.args()[0].clone()).collect());
        let y = Expr::list(e.args().iter().map(|r| r.args()[1].clone()).collect());
        return Some((x, y));
    }
    None
}

fn correlation_test(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let (pos, opts) = split(e.args());
    let (xs, ys) = match pos.first().and_then(pair_args) {
        Some(p) => p,
        None => return Ok(None),
    };
    let (x, y) = match (nums(k, &xs)?, nums(k, &ys)?) {
        (Some(x), Some(y)) if x.len() == y.len() && x.len() >= 3 => (x, y),
        _ => return Ok(None),
    };
    let o = correlation_outcome(&x, &y, alternative(&opts));
    let prop = pos.iter().skip(1).find(|p| p.as_str().is_some() || p.is_sym("All") || p.is_list()).cloned();
    report(k, "CorrelationTest", &o, prop.as_ref(), &opts)
}

/// AutocorrelationTest[data, k, test]: Ljung-Box (the default) or Box-Pierce
/// on the first k autocorrelations; k = Automatic is Ceiling[Log[n]].
fn autocorrelation_test(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let (pos, opts) = split(e.args());
    let x = match pos.first() {
        Some(d) => match nums(k, d)? {
            Some(x) if x.len() >= 3 => x,
            _ => return Ok(None),
        },
        None => return Ok(None),
    };
    let n = x.len();
    let lag = match pos.get(1) {
        None => None,
        Some(v) if v.is_sym("Automatic") => None,
        Some(v) => match v.as_i64() {
            Some(h) if h >= 1 && (h as usize) < n => Some(h as usize),
            _ => {
                k.message("AutocorrelationTest", "lag", "The lag must be a positive integer less than the length of the data.");
                return Ok(None);
            }
        },
    }
    .unwrap_or_else(|| ((n as f64).ln().ceil() as usize).clamp(1, n - 1));
    let mut prop = pos.get(2).cloned();
    let mut which = "LjungBox";
    if let Some(p) = &prop {
        match p.as_str() {
            Some("LjungBox") => prop = None,
            Some("BoxPierce") => {
                which = "BoxPierce";
                prop = None;
            }
            _ => {}
        }
    }
    let (lb, bp) = super::ts::ljung_box(&x, lag);
    let stat = if which == "BoxPierce" { bp } else { lb };
    let o = Outcome {
        test: if which == "BoxPierce" { "Box-Pierce test" } else { "Ljung-Box test" },
        stat,
        p: super::dist::gamma_q(lag as f64 / 2.0, stat / 2.0),
        df: Some(lag as f64),
        null: format!("the first {} autocorrelations are 0", lag),
        extra: vec![],
    };
    report(k, "AutocorrelationTest", &o, prop.as_ref().filter(|p| !p.is_sym("Automatic")), &opts)
}

/// IndependenceTest[{x, y}]: Pearson correlation for numbers, Pearson's
/// chi-square on the contingency table for categories.
fn independence_test(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let (pos, opts) = split(e.args());
    // IndependenceTest[v1, v2] (Mathematica's form) or IndependenceTest[{v1, v2}]
    let vector = |x: &Expr| x.is_list() && x.args().len() >= 3 && x.args().iter().all(|t| !t.is_list());
    let two = pos.len() >= 2 && vector(&pos[0]) && vector(&pos[1]) && pos[0].args().len() == pos[1].args().len();
    let (xs, ys) = if two {
        (pos[0].clone(), pos[1].clone())
    } else {
        match pos.first().and_then(pair_args) {
            Some(p) => p,
            None => return Ok(None),
        }
    };
    if xs.args().len() != ys.args().len() || xs.args().len() < 3 {
        return Ok(None);
    }
    let prop = pos.iter().skip(if two { 2 } else { 1 }).find(|p| p.as_str().is_some() || p.is_sym("All") || p.is_list()).cloned();
    if let (Some(x), Some(y)) = (nums(k, &xs)?, nums(k, &ys)?) {
        let categorical = |v: &[f64]| v.iter().all(|t| t.fract() == 0.0) && {
            let mut u = v.to_vec();
            u.sort_by(|a, b| a.total_cmp(b));
            u.dedup();
            u.len() <= 2
        };
        if x.len() == y.len() && !(categorical(&x) && categorical(&y)) {
            let o = correlation_outcome(&x, &y, alternative(&opts));
            return report(k, "IndependenceTest", &o, prop.as_ref(), &opts);
        }
    }
    // contingency table, categories in order of first appearance
    let mut rows: Vec<Expr> = Vec::new();
    let mut cols: Vec<Expr> = Vec::new();
    for (a, b) in xs.args().iter().zip(ys.args()) {
        if !rows.contains(a) {
            rows.push(a.clone());
        }
        if !cols.contains(b) {
            cols.push(b.clone());
        }
    }
    let mut tab = vec![vec![0.0f64; cols.len()]; rows.len()];
    for (a, b) in xs.args().iter().zip(ys.args()) {
        let i = rows.iter().position(|r| r == a).unwrap();
        let j = cols.iter().position(|r| r == b).unwrap();
        tab[i][j] += 1.0;
    }
    let n: f64 = tab.iter().flatten().sum();
    let rs: Vec<f64> = tab.iter().map(|r| r.iter().sum()).collect();
    let cs: Vec<f64> = (0..cols.len()).map(|j| tab.iter().map(|r| r[j]).sum()).collect();
    let mut chi = 0.0;
    for i in 0..rows.len() {
        for j in 0..cols.len() {
            let ex = rs[i] * cs[j] / n;
            if ex > 0.0 {
                chi += (tab[i][j] - ex).powi(2) / ex;
            }
        }
    }
    let df = ((rows.len() - 1) * (cols.len() - 1)) as f64;
    if df < 1.0 {
        k.message("IndependenceTest", "cat", "Each variable needs at least two categories.");
        return Ok(None);
    }
    let p = super::dist::gamma_q(df / 2.0, chi / 2.0);
    let mut table = vec![Expr::list(std::iter::once(Expr::string("")).chain(cols.iter().cloned()).collect())];
    for (i, r) in rows.iter().enumerate() {
        table.push(Expr::list(std::iter::once(r.clone()).chain(tab[i].iter().map(|v| Expr::int(*v as i64))).collect()));
    }
    let o = Outcome {
        test: "Pearson Chi-Square test",
        stat: chi,
        p,
        df: Some(df),
        null: "the variables are independent".to_string(),
        extra: vec![("ContingencyTable".to_string(), c("TableForm", vec![Expr::list(table)]))],
    };
    report(k, "IndependenceTest", &o, prop.as_ref(), &opts)
}

fn level(k: &mut Kernel, opts: &[(String, Expr)]) -> R<f64> {
    Ok(match opt(opts, "ConfidenceLevel") {
        Some(v) => crate::builtins::arith::nvalue(k, v)?.unwrap_or(0.95),
        None => 0.95,
    })
}

fn mean_ci(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let (pos, opts) = split(e.args());
    let x = match pos.first() {
        Some(d) => match nums(k, d)? {
            Some(x) if x.len() >= 2 => x,
            _ => return Ok(None),
        },
        None => return Ok(None),
    };
    let cl = level(k, &opts)?;
    let n = x.len() as f64;
    let t = super::dist::t_ppf(1.0 - (1.0 - cl) / 2.0, n - 1.0);
    let h = t * (var(&x) / n).sqrt();
    let m = mean(&x);
    Ok(Some(Expr::list(vec![Expr::Real(m - h), Expr::Real(m + h)])))
}

fn mean_difference_ci(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let (pos, opts) = split(e.args());
    if pos.len() != 2 {
        return Ok(None);
    }
    let (x, y) = match (nums(k, &pos[0])?, nums(k, &pos[1])?) {
        (Some(x), Some(y)) if x.len() >= 2 && y.len() >= 2 => (x, y),
        _ => return Ok(None),
    };
    let cl = level(k, &opts)?;
    let pooled = equal_variance(&opts);
    let (n1, n2) = (x.len() as f64, y.len() as f64);
    let (v1, v2) = (var(&x), var(&y));
    let (se, df) = if pooled {
        let sp = ((n1 - 1.0) * v1 + (n2 - 1.0) * v2) / (n1 + n2 - 2.0);
        ((sp * (1.0 / n1 + 1.0 / n2)).sqrt(), n1 + n2 - 2.0)
    } else {
        let (a, b) = (v1 / n1, v2 / n2);
        ((a + b).sqrt(), (a + b).powi(2) / (a * a / (n1 - 1.0) + b * b / (n2 - 1.0)))
    };
    let t = super::dist::t_ppf(1.0 - (1.0 - cl) / 2.0, df);
    let d = mean(&x) - mean(&y);
    Ok(Some(Expr::list(vec![Expr::Real(d - t * se), Expr::Real(d + t * se)])))
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    let r = match name {
        "TTest" => ttest(k, e, false),
        "PairedTTest" => ttest(k, e, true),
        "ANOVA" => anova(k, e),
        "CorrelationTest" => correlation_test(k, e),
        "IndependenceTest" => independence_test(k, e),
        "MeanCI" => mean_ci(k, e),
        "MeanDifferenceCI" => mean_difference_ci(k, e),
        "AutocorrelationTest" => autocorrelation_test(k, e),
        _ => return None,
    };
    match r {
        Ok(None) => None,
        r => Some(r),
    }
}

pub const NAMES: &[&str] = &[
    "TTest", "PairedTTest", "ANOVA", "CorrelationTest", "IndependenceTest", "MeanCI", "MeanDifferenceCI", "AutocorrelationTest", "AlternativeHypothesis",
    "SignificanceLevel", "VerifyTestAssumptions", "ConfidenceLevel", "EqualVariances",
];

