//! Special functions (Erf, regularized gamma and beta) and probability
//! distributions: PDF, CDF, InverseCDF, moments and RandomVariate.
//!
//! PDF and CDF give formulas, as Mathematica does; with machine-number
//! arguments the special functions in them evaluate numerically.

use super::{c, plus, pow, times};
use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::num;

use super::fit::{beta_reg, ln_gamma};

// ---------------------------------------------------------------------------
// Numerics
// ---------------------------------------------------------------------------

/// Regularized lower incomplete gamma P(a, x).
pub fn gamma_p(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x.is_infinite() {
        return 1.0;
    }
    if x < a + 1.0 {
        // series
        let mut sum = 1.0 / a;
        let mut term = sum;
        let mut ap = a;
        for _ in 0..1000 {
            ap += 1.0;
            term *= x / ap;
            sum += term;
            if term.abs() < sum.abs() * 1e-16 {
                break;
            }
        }
        (sum.ln() - x + a * x.ln() - ln_gamma(a)).exp().clamp(0.0, 1.0)
    } else {
        1.0 - gamma_q_cf(a, x)
    }
}

/// Regularized upper incomplete gamma Q(a, x) = 1 - P(a, x).
pub fn gamma_q(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x.is_infinite() {
        return 0.0;
    }
    if x < a + 1.0 {
        1.0 - gamma_p(a, x)
    } else {
        gamma_q_cf(a, x)
    }
}

/// Continued fraction for Q(a, x), x >= a + 1 (modified Lentz).
fn gamma_q_cf(a: f64, x: f64) -> f64 {
    let tiny = 1e-300;
    let mut b = x + 1.0 - a;
    let mut c = 1.0 / tiny;
    let mut d = 1.0 / b;
    let mut h = d;
    for i in 1..1000 {
        let an = -(i as f64) * (i as f64 - a);
        b += 2.0;
        d = an * d + b;
        if d.abs() < tiny {
            d = tiny;
        }
        c = b + an / c;
        if c.abs() < tiny {
            c = tiny;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < 1e-16 {
            break;
        }
    }
    ((-x + a * x.ln() - ln_gamma(a)).exp() * h).clamp(0.0, 1.0)
}

pub fn erf(x: f64) -> f64 {
    if x == 0.0 {
        return 0.0;
    }
    let p = gamma_p(0.5, x * x);
    if x > 0.0 {
        p
    } else {
        -p
    }
}

pub fn erfc(x: f64) -> f64 {
    if x >= 0.0 {
        gamma_q(0.5, x * x)
    } else {
        1.0 + gamma_p(0.5, x * x)
    }
}

/// Standard normal quantile (Acklam's approximation, refined by Halley steps).
pub fn norm_ppf(p: f64) -> f64 {
    if p <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if p >= 1.0 {
        return f64::INFINITY;
    }
    const A: [f64; 6] = [-3.969683028665376e1, 2.209460984245205e2, -2.759285104469687e2, 1.383_577_518_672_69e2, -3.066479806614716e1, 2.506628277459239];
    const B: [f64; 5] = [-5.447609879822406e1, 1.615858368580409e2, -1.556989798598866e2, 6.680131188771972e1, -1.328068155288572e1];
    const C: [f64; 6] = [-7.784894002430293e-3, -3.223964580411365e-1, -2.400758277161838, -2.549732539343734, 4.374664141464968, 2.938163982698783];
    const D: [f64; 4] = [7.784695709041462e-3, 3.224671290700398e-1, 2.445134137142996, 3.754408661907416];
    let pl = 0.02425;
    let mut x = if p < pl {
        let q = (-2.0 * p.ln()).sqrt();
        (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5]) / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    } else if p <= 1.0 - pl {
        let q = p - 0.5;
        let r = q * q;
        (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5]) / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    };
    for _ in 0..2 {
        let e = 0.5 * erfc(-x / std::f64::consts::SQRT_2) - p;
        let u = e * (2.0 * std::f64::consts::PI).sqrt() * (x * x / 2.0).exp();
        x -= u / (1.0 + x * u / 2.0);
    }
    x
}

/// x with cdf(x) = p for an increasing cdf on (lo, hi), by bracketing and bisection.
fn invert(cdf: &dyn Fn(f64) -> f64, p: f64, mut lo: f64, mut hi: f64) -> f64 {
    // widen open-ended brackets
    let mut step = 1.0;
    while lo.is_infinite() || cdf(lo) > p {
        let base = if lo.is_infinite() { hi.min(0.0) } else { lo };
        lo = base - step;
        step *= 2.0;
        if step > 1e300 {
            return f64::NAN;
        }
    }
    step = 1.0;
    while hi.is_infinite() || cdf(hi) < p {
        let base = if hi.is_infinite() { lo.max(0.0) } else { hi };
        hi = base + step;
        step *= 2.0;
        if step > 1e300 {
            return f64::NAN;
        }
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if cdf(mid) < p {
            lo = mid;
        } else {
            hi = mid;
        }
        if (hi - lo) <= 1e-15 * mid.abs().max(1e-300) {
            break;
        }
    }
    0.5 * (lo + hi)
}

// ---------------------------------------------------------------------------
// Distributions
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum D {
    Normal(Expr, Expr),
    StudentT(Expr),
    ChiSquare(Expr),
    FRatio(Expr, Expr),
    Exponential(Expr),
    Uniform(Expr, Expr),
    Binomial(Expr, Expr),
    Poisson(Expr),
}

fn parse(e: &Expr) -> Option<D> {
    let a = e.args();
    Some(match (e.head_name()?, a.len()) {
        ("NormalDistribution", 0) => D::Normal(Expr::int(0), Expr::int(1)),
        ("NormalDistribution", 2) => D::Normal(a[0].clone(), a[1].clone()),
        ("StudentTDistribution", 1) => D::StudentT(a[0].clone()),
        ("ChiSquareDistribution", 1) => D::ChiSquare(a[0].clone()),
        ("FRatioDistribution", 2) => D::FRatio(a[0].clone(), a[1].clone()),
        ("ExponentialDistribution", 1) => D::Exponential(a[0].clone()),
        ("UniformDistribution", 0) => D::Uniform(Expr::int(0), Expr::int(1)),
        ("UniformDistribution", 1) if a[0].is_list() && a[0].args().len() == 2 => D::Uniform(a[0].args()[0].clone(), a[0].args()[1].clone()),
        ("BinomialDistribution", 2) => D::Binomial(a[0].clone(), a[1].clone()),
        ("PoissonDistribution", 1) => D::Poisson(a[0].clone()),
        _ => return None,
    })
}

pub fn is_distribution(e: &Expr) -> bool {
    parse(e).is_some()
}

fn half() -> Expr {
    num::rat(num::ib(1), num::ib(2))
}
fn neg(e: Expr) -> Expr {
    times(vec![Expr::int(-1), e])
}
fn inv(e: Expr) -> Expr {
    pow(e, Expr::int(-1))
}
fn pw(v: Expr, cond: Expr, otherwise: Expr) -> Expr {
    c("Piecewise", vec![Expr::list(vec![Expr::list(vec![v, cond])]), otherwise])
}
fn gt(a: Expr, b: Expr) -> Expr {
    c("Greater", vec![a, b])
}
fn ge(a: Expr, b: Expr) -> Expr {
    c("GreaterEqual", vec![a, b])
}

fn pdf_formula(d: &D, x: &Expr) -> Expr {
    let x = x.clone();
    match d {
        D::Normal(m, s) => times(vec![
            pow(Expr::sym("E"), times(vec![Expr::int(-1), pow(plus(vec![x, neg(m.clone())]), Expr::int(2)), inv(times(vec![Expr::int(2), pow(s.clone(), Expr::int(2))]))])),
            inv(times(vec![c("Sqrt", vec![times(vec![Expr::int(2), Expr::sym("Pi")])]), s.clone()])),
        ]),
        D::StudentT(n) => times(vec![
            pow(times(vec![n.clone(), inv(plus(vec![n.clone(), pow(x, Expr::int(2))]))]), times(vec![plus(vec![Expr::int(1), n.clone()]), half()])),
            inv(times(vec![c("Sqrt", vec![n.clone()]), c("Beta", vec![times(vec![n.clone(), half()]), half()])])),
        ]),
        D::ChiSquare(n) => {
            let k = times(vec![n.clone(), half()]);
            pw(
                times(vec![
                    pow(x.clone(), plus(vec![k.clone(), Expr::int(-1)])),
                    pow(Expr::sym("E"), times(vec![neg(x.clone()), half()])),
                    inv(times(vec![pow(Expr::int(2), k.clone()), c("Gamma", vec![k])])),
                ]),
                gt(x, Expr::int(0)),
                Expr::int(0),
            )
        }
        D::FRatio(n, m) => pw(
            times(vec![
                pow(n.clone(), times(vec![n.clone(), half()])),
                pow(m.clone(), times(vec![m.clone(), half()])),
                pow(x.clone(), plus(vec![times(vec![n.clone(), half()]), Expr::int(-1)])),
                pow(plus(vec![m.clone(), times(vec![n.clone(), x.clone()])]), times(vec![Expr::int(-1), plus(vec![n.clone(), m.clone()]), half()])),
                inv(c("Beta", vec![times(vec![n.clone(), half()]), times(vec![m.clone(), half()])])),
            ]),
            gt(x, Expr::int(0)),
            Expr::int(0),
        ),
        D::Exponential(l) => pw(times(vec![l.clone(), pow(Expr::sym("E"), neg(times(vec![l.clone(), x.clone()])))]), ge(x, Expr::int(0)), Expr::int(0)),
        D::Uniform(a, b) => pw(inv(plus(vec![b.clone(), neg(a.clone())])), c("LessEqual", vec![a.clone(), x, b.clone()]), Expr::int(0)),
        D::Binomial(n, p) => pw(
            times(vec![c("Binomial", vec![n.clone(), x.clone()]), pow(p.clone(), x.clone()), pow(plus(vec![Expr::int(1), neg(p.clone())]), plus(vec![n.clone(), neg(x.clone())]))]),
            c("LessEqual", vec![Expr::int(0), x, n.clone()]),
            Expr::int(0),
        ),
        D::Poisson(m) => pw(
            times(vec![pow(Expr::sym("E"), neg(m.clone())), pow(m.clone(), x.clone()), inv(c("Factorial", vec![x.clone()]))]),
            ge(x, Expr::int(0)),
            Expr::int(0),
        ),
    }
}

fn cdf_formula(d: &D, x: &Expr) -> Expr {
    let x = x.clone();
    match d {
        D::Normal(m, s) => times(vec![
            half(),
            c("Erfc", vec![times(vec![plus(vec![m.clone(), neg(x)]), inv(times(vec![c("Sqrt", vec![Expr::int(2)]), s.clone()]))])]),
        ]),
        D::StudentT(n) => {
            let b = times(vec![half(), c("BetaRegularized", vec![times(vec![n.clone(), inv(plus(vec![n.clone(), pow(x.clone(), Expr::int(2))]))]), times(vec![n.clone(), half()]), half()])]);
            pw(b.clone(), c("LessEqual", vec![x, Expr::int(0)]), plus(vec![Expr::int(1), neg(b)]))
        }
        D::ChiSquare(n) => pw(
            plus(vec![Expr::int(1), neg(c("GammaRegularized", vec![times(vec![n.clone(), half()]), times(vec![x.clone(), half()])]))]),
            gt(x, Expr::int(0)),
            Expr::int(0),
        ),
        D::FRatio(n, m) => pw(
            c(
                "BetaRegularized",
                vec![
                    times(vec![n.clone(), x.clone(), inv(plus(vec![m.clone(), times(vec![n.clone(), x.clone()])]))]),
                    times(vec![n.clone(), half()]),
                    times(vec![m.clone(), half()]),
                ],
            ),
            gt(x, Expr::int(0)),
            Expr::int(0),
        ),
        D::Exponential(l) => pw(plus(vec![Expr::int(1), neg(pow(Expr::sym("E"), neg(times(vec![l.clone(), x.clone()]))))]), ge(x, Expr::int(0)), Expr::int(0)),
        D::Uniform(a, b) => c(
            "Piecewise",
            vec![
                Expr::list(vec![
                    Expr::list(vec![Expr::int(0), c("Less", vec![x.clone(), a.clone()])]),
                    Expr::list(vec![times(vec![plus(vec![x.clone(), neg(a.clone())]), inv(plus(vec![b.clone(), neg(a.clone())]))]), c("LessEqual", vec![x, b.clone()])]),
                ]),
                Expr::int(1),
            ],
        ),
        D::Binomial(n, p) => {
            let f = c("Floor", vec![x.clone()]);
            c(
                "Piecewise",
                vec![
                    Expr::list(vec![
                        Expr::list(vec![Expr::int(0), c("Less", vec![x.clone(), Expr::int(0)])]),
                        Expr::list(vec![
                            c("BetaRegularized", vec![plus(vec![Expr::int(1), neg(p.clone())]), plus(vec![n.clone(), neg(f.clone())]), plus(vec![Expr::int(1), f])]),
                            c("Less", vec![x, n.clone()]),
                        ]),
                    ]),
                    Expr::int(1),
                ],
            )
        }
        D::Poisson(m) => pw(c("GammaRegularized", vec![plus(vec![Expr::int(1), c("Floor", vec![x.clone()])]), m.clone()]), ge(x, Expr::int(0)), Expr::int(0)),
    }
}

/// Numeric parameters of a distribution.
fn params(k: &mut Kernel, d: &D) -> R<Option<Vec<f64>>> {
    let ps: Vec<&Expr> = match d {
        D::Normal(a, b) | D::FRatio(a, b) | D::Uniform(a, b) | D::Binomial(a, b) => vec![a, b],
        D::StudentT(a) | D::ChiSquare(a) | D::Exponential(a) | D::Poisson(a) => vec![a],
    };
    let mut out = Vec::new();
    for p in ps {
        match crate::builtins::arith::nvalue(k, p)? {
            Some(v) if v.is_finite() => out.push(v),
            _ => return Ok(None),
        }
    }
    Ok(Some(out))
}

/// Numeric CDF, for quantiles and sampling.
fn cdf_num(d: &D, p: &[f64], x: f64) -> f64 {
    match d {
        D::Normal(..) => 0.5 * erfc((p[0] - x) / (std::f64::consts::SQRT_2 * p[1])),
        D::StudentT(..) => {
            let b = 0.5 * beta_reg(p[0] / 2.0, 0.5, p[0] / (p[0] + x * x));
            if x <= 0.0 {
                b
            } else {
                1.0 - b
            }
        }
        D::ChiSquare(..) => gamma_p(p[0] / 2.0, x.max(0.0) / 2.0),
        D::FRatio(..) => {
            if x <= 0.0 {
                0.0
            } else {
                beta_reg(p[0] / 2.0, p[1] / 2.0, p[0] * x / (p[1] + p[0] * x))
            }
        }
        D::Exponential(..) => {
            if x < 0.0 {
                0.0
            } else {
                1.0 - (-p[0] * x).exp()
            }
        }
        D::Uniform(..) => ((x - p[0]) / (p[1] - p[0])).clamp(0.0, 1.0),
        D::Binomial(..) => {
            if x < 0.0 {
                0.0
            } else if x >= p[0] {
                1.0
            } else {
                let f = x.floor();
                beta_reg(p[0] - f, f + 1.0, 1.0 - p[1])
            }
        }
        D::Poisson(..) => {
            if x < 0.0 {
                0.0
            } else {
                gamma_q(x.floor() + 1.0, p[0])
            }
        }
    }
}

fn quantile_num(d: &D, p: &[f64], q: f64) -> f64 {
    if !(0.0..=1.0).contains(&q) {
        return f64::NAN;
    }
    match d {
        D::Normal(..) => p[0] + p[1] * norm_ppf(q),
        D::Exponential(..) => -(1.0 - q).ln() / p[0],
        D::Uniform(..) => p[0] + q * (p[1] - p[0]),
        D::Binomial(..) | D::Poisson(..) => {
            // smallest integer k with CDF(k) >= q
            let max = if let D::Binomial(..) = d { p[0] } else { f64::INFINITY };
            let mut k = 0.0;
            while k < max && cdf_num(d, p, k) < q - 1e-15 {
                k += 1.0;
                if k > 1e7 {
                    return f64::NAN;
                }
            }
            k
        }
        D::StudentT(..) => {
            // with y = t^2/(df + t^2): I_y(1/2, df/2) = |2q - 1|, accurate near the median
            if q == 0.0 {
                return f64::NEG_INFINITY;
            }
            if q == 1.0 {
                return f64::INFINITY;
            }
            let target = (2.0 * q - 1.0).abs();
            if target == 0.0 {
                return 0.0;
            }
            let df = p[0];
            let (mut lo, mut hi) = (0.0f64, 1.0f64);
            for _ in 0..400 {
                let mid = 0.5 * (lo + hi);
                if beta_reg(0.5, df / 2.0, mid) < target {
                    lo = mid;
                } else {
                    hi = mid;
                }
                if hi - lo <= 1e-16 * mid {
                    break;
                }
            }
            let y = 0.5 * (lo + hi);
            let t = (df * y / (1.0 - y)).sqrt();
            if q < 0.5 {
                -t
            } else {
                t
            }
        }
        _ => {
            let lo = 0.0;
            if q == 0.0 {
                return lo;
            }
            if q == 1.0 {
                return f64::INFINITY;
            }
            invert(&|x| cdf_num(d, p, x), q, lo, f64::INFINITY)
        }
    }
}

fn mean_var(d: &D) -> (Expr, Expr) {
    let two = || Expr::int(2);
    match d {
        D::Normal(m, s) => (m.clone(), pow(s.clone(), two())),
        D::StudentT(n) => (Expr::int(0), times(vec![n.clone(), inv(plus(vec![n.clone(), Expr::int(-2)]))])),
        D::ChiSquare(n) => (n.clone(), times(vec![two(), n.clone()])),
        D::FRatio(n, m) => (
            times(vec![m.clone(), inv(plus(vec![m.clone(), Expr::int(-2)]))]),
            times(vec![
                two(),
                pow(m.clone(), two()),
                plus(vec![n.clone(), m.clone(), Expr::int(-2)]),
                inv(times(vec![n.clone(), pow(plus(vec![m.clone(), Expr::int(-2)]), two()), plus(vec![m.clone(), Expr::int(-4)])])),
            ]),
        ),
        D::Exponential(l) => (inv(l.clone()), pow(l.clone(), Expr::int(-2))),
        D::Uniform(a, b) => (
            times(vec![plus(vec![a.clone(), b.clone()]), half()]),
            times(vec![pow(plus(vec![b.clone(), neg(a.clone())]), two()), num::rat(num::ib(1), num::ib(12))]),
        ),
        D::Binomial(n, p) => (times(vec![n.clone(), p.clone()]), times(vec![n.clone(), p.clone(), plus(vec![Expr::int(1), neg(p.clone())])])),
        D::Poisson(m) => (m.clone(), m.clone()),
    }
}

/// Quantile of Student's t distribution with df degrees of freedom.
pub fn t_ppf(q: f64, df: f64) -> f64 {
    quantile_num(&D::StudentT(Expr::Real(df)), &[df], q)
}

// ---------------------------------------------------------------------------
// Random variates
// ---------------------------------------------------------------------------

fn uniform01(k: &mut Kernel) -> f64 {
    // in (0, 1)
    loop {
        let u = (k.random_u64() >> 11) as f64 / (1u64 << 53) as f64;
        if u > 0.0 {
            return u;
        }
    }
}

fn normal01(k: &mut Kernel) -> f64 {
    let (u1, u2) = (uniform01(k), uniform01(k));
    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}

/// Gamma(shape, 1) by Marsaglia and Tsang.
fn gamma_rv(k: &mut Kernel, a: f64) -> f64 {
    if a < 1.0 {
        let u = uniform01(k);
        return gamma_rv(k, a + 1.0) * u.powf(1.0 / a);
    }
    let d = a - 1.0 / 3.0;
    let c = 1.0 / (9.0 * d).sqrt();
    loop {
        let x = normal01(k);
        let v = (1.0 + c * x).powi(3);
        if v <= 0.0 {
            continue;
        }
        let u = uniform01(k);
        if u.ln() < 0.5 * x * x + d - d * v + d * v.ln() {
            return d * v;
        }
    }
}

fn sample(k: &mut Kernel, d: &D, p: &[f64]) -> f64 {
    match d {
        D::Normal(..) => p[0] + p[1] * normal01(k),
        D::StudentT(..) => {
            let z = normal01(k);
            let chi = 2.0 * gamma_rv(k, p[0] / 2.0);
            z / (chi / p[0]).sqrt()
        }
        D::ChiSquare(..) => 2.0 * gamma_rv(k, p[0] / 2.0),
        D::FRatio(..) => {
            let a = 2.0 * gamma_rv(k, p[0] / 2.0) / p[0];
            let b = 2.0 * gamma_rv(k, p[1] / 2.0) / p[1];
            a / b
        }
        D::Exponential(..) => -uniform01(k).ln() / p[0],
        D::Uniform(..) => p[0] + (p[1] - p[0]) * uniform01(k),
        D::Binomial(..) | D::Poisson(..) => {
            let u = uniform01(k);
            quantile_num(d, p, u)
        }
    }
}

fn discrete(d: &D) -> bool {
    matches!(d, D::Binomial(..) | D::Poisson(..))
}

fn out_value(d: &D, v: f64) -> Expr {
    if discrete(d) && v.is_finite() {
        Expr::int(v as i64)
    } else {
        Expr::Real(v)
    }
}

// ---------------------------------------------------------------------------
// Built-ins
// ---------------------------------------------------------------------------

/// A machine number from e, when e is (or contains) one and is numeric.
fn machine(k: &mut Kernel, e: &Expr) -> R<Option<f64>> {
    if !contains_real(e) {
        return Ok(None);
    }
    crate::builtins::arith::nvalue(k, e)
}

fn contains_real(e: &Expr) -> bool {
    match e {
        Expr::Real(_) => true,
        Expr::Fn(n) => n.args.iter().any(contains_real),
        _ => false,
    }
}

fn real_or_null(v: f64) -> Expr {
    if v.is_nan() {
        Expr::sym("Indeterminate")
    } else if v == f64::INFINITY {
        Expr::sym("Infinity")
    } else if v == f64::NEG_INFINITY {
        c("DirectedInfinity", vec![Expr::int(-1)])
    } else {
        Expr::Real(v)
    }
}

/// Piecewise[{{v1, c1}, ...}, default]: the first value whose condition is True.
fn piecewise(e: &Expr) -> Option<Expr> {
    let a = e.args();
    if a.is_empty() || a.len() > 2 || !a[0].is_list() {
        return None;
    }
    let default = a.get(1).cloned().unwrap_or(Expr::int(0));
    let mut kept = Vec::new();
    let mut changed = a.len() == 1;
    for clause in a[0].args() {
        if !(clause.is_list() && clause.args().len() == 2) {
            return None;
        }
        let cond = &clause.args()[1];
        if cond.is_true() {
            if kept.is_empty() {
                return Some(clause.args()[0].clone());
            }
            // later clauses can never be reached
            kept.push(clause.clone());
            changed = true;
            break;
        }
        if cond.is_false() {
            changed = true;
            continue;
        }
        kept.push(clause.clone());
    }
    if kept.is_empty() {
        return Some(default);
    }
    if changed {
        return Some(c("Piecewise", vec![Expr::list(kept), default]));
    }
    None
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    let a = e.args();
    let r = (|| -> R<Option<Expr>> {
        match name {
            "Piecewise" => Ok(piecewise(e)),
            "Erf" | "Erfc" | "InverseErf" | "InverseErfc" | "LogGamma" if a.len() == 1 && a[0].is_list() => {
                Ok(Some(Expr::list(a[0].args().iter().map(|x| c(name, vec![x.clone()])).collect())))
            }
            "Erf" | "Erfc" if a.len() == 1 => {
                if num::is_exact_zero(&a[0]) {
                    return Ok(Some(Expr::int(if name == "Erf" { 0 } else { 1 })));
                }
                if a[0].is_sym("Infinity") {
                    return Ok(Some(Expr::int(if name == "Erf" { 1 } else { 0 })));
                }
                Ok(machine(k, &a[0])?.map(|x| Expr::Real(if name == "Erf" { erf(x) } else { erfc(x) })))
            }
            "InverseErf" | "InverseErfc" if a.len() == 1 => {
                if name == "InverseErf" && num::is_exact_zero(&a[0]) || name == "InverseErfc" && num::is_exact_one(&a[0]) {
                    return Ok(Some(Expr::int(0)));
                }
                Ok(machine(k, &a[0])?.map(|y| {
                    // erf^-1(y) = Phi^-1((y + 1)/2) / sqrt 2
                    let p = if name == "InverseErf" { (y + 1.0) / 2.0 } else { 1.0 - y / 2.0 };
                    real_or_null(norm_ppf(p) / std::f64::consts::SQRT_2)
                }))
            }
            "GammaRegularized" if a.len() == 2 || a.len() == 3 => {
                if !a.iter().any(contains_real) {
                    return Ok(None);
                }
                let mut v = Vec::new();
                for x in a {
                    match crate::builtins::arith::nvalue(k, x)? {
                        Some(f) => v.push(f),
                        None => return Ok(None),
                    }
                }
                Ok(Some(Expr::Real(if v.len() == 2 { gamma_q(v[0], v[1]) } else { gamma_p(v[0], v[2]) - gamma_p(v[0], v[1]) })))
            }
            "BetaRegularized" if a.len() == 3 => {
                if !a.iter().any(contains_real) {
                    return Ok(None);
                }
                let mut v = Vec::new();
                for x in a {
                    match crate::builtins::arith::nvalue(k, x)? {
                        Some(f) => v.push(f),
                        None => return Ok(None),
                    }
                }
                Ok(Some(Expr::Real(beta_reg(v[1], v[2], v[0]))))
            }
            "Beta" if a.len() == 2 => {
                if !a.iter().all(|x| x.is_number()) {
                    return Ok(None);
                }
                let g = c("Times", vec![c("Gamma", vec![a[0].clone()]), c("Gamma", vec![a[1].clone()]), inv(c("Gamma", vec![plus(vec![a[0].clone(), a[1].clone()])]))]);
                Ok(Some(k.eval(&g)?))
            }
            "LogGamma" if a.len() == 1 => Ok(match machine(k, &a[0])? {
                Some(x) if x > 0.0 => Some(Expr::Real(ln_gamma(x))),
                _ => None,
            }),
            "PDF" | "CDF" if a.len() == 2 => {
                let d = match parse(&a[0]) {
                    Some(d) => d,
                    None => return Ok(None),
                };
                if a[1].is_list() {
                    return Ok(Some(Expr::list(a[1].args().iter().map(|x| c(name, vec![a[0].clone(), x.clone()])).collect())));
                }
                let f = if name == "PDF" { pdf_formula(&d, &a[1]) } else { cdf_formula(&d, &a[1]) };
                let v = k.eval(&f)?;
                Ok(Some(v))
            }
            "InverseCDF" if a.len() == 2 => quantile(k, &a[0], &a[1]),
            "RandomVariate" if !a.is_empty() && a.len() <= 2 => {
                let d = match parse(&a[0]) {
                    Some(d) => d,
                    None => return Ok(None),
                };
                let p = match params(k, &d)? {
                    Some(p) => p,
                    None => return Ok(None),
                };
                let shape: Vec<usize> = match a.get(1) {
                    None => vec![],
                    Some(n) if n.as_i64().is_some_and(|v| v >= 0) => vec![n.as_i64().unwrap() as usize],
                    Some(l) if l.is_list() && l.args().iter().all(|x| x.as_i64().is_some_and(|v| v >= 0)) => l.args().iter().map(|x| x.as_i64().unwrap() as usize).collect(),
                    _ => return Ok(None),
                };
                if crate::builtins::too_many(k, "RandomVariate", &shape.iter().map(|&n| n as i64).collect::<Vec<_>>()) {
                    return Ok(None);
                }
                fn build(k: &mut Kernel, d: &D, p: &[f64], shape: &[usize]) -> Expr {
                    match shape.split_first() {
                        None => {
                            let v = sample(k, d, p);
                            out_value(d, v)
                        }
                        Some((n, rest)) => Expr::list((0..*n).map(|_| build(k, d, p, rest)).collect()),
                    }
                }
                Ok(Some(build(k, &d, &p, &shape)))
            }
            _ => Ok(None),
        }
    })();
    match r {
        Ok(None) => None,
        r => Some(r),
    }
}

/// InverseCDF[dist, q] and Quantile[dist, q].
pub fn quantile(k: &mut Kernel, dist: &Expr, q: &Expr) -> R<Option<Expr>> {
    let d = match parse(dist) {
        Some(d) => d,
        None => return Ok(None),
    };
    if q.is_list() {
        let mut out = Vec::new();
        for x in q.args() {
            match quantile(k, dist, x)? {
                Some(v) => out.push(v),
                None => return Ok(None),
            }
        }
        return Ok(Some(Expr::list(out)));
    }
    if let D::Normal(m, s) = &d {
        if !contains_real(q) && !contains_real(m) && !contains_real(s) {
            // exact: m - Sqrt[2] s InverseErfc[2 q]
            let v = plus(vec![m.clone(), neg(times(vec![c("Sqrt", vec![Expr::int(2)]), s.clone(), c("InverseErfc", vec![times(vec![Expr::int(2), q.clone()])])]))]);
            return Ok(Some(k.eval(&v)?));
        }
    }
    // exact quantiles where there is a formula
    if !contains_real(q) && !contains_real(dist) && crate::builtins::arith::nvalue(k, q)?.is_some_and(|v| (0.0..=1.0).contains(&v)) {
        let exact = match &d {
            D::Exponential(l) => Some(times(vec![neg(c("Log", vec![plus(vec![Expr::int(1), neg(q.clone())])])), c("Power", vec![l.clone(), Expr::int(-1)])])),
            D::Uniform(a, b) => Some(plus(vec![a.clone(), times(vec![q.clone(), plus(vec![b.clone(), neg(a.clone())])])])),
            D::StudentT(_) if *q == half() => Some(Expr::int(0)),
            _ => None,
        };
        if let Some(v) = exact {
            return Ok(Some(k.eval(&v)?));
        }
    }
    let p = match params(k, &d)? {
        Some(p) => p,
        None => return Ok(None),
    };
    let qv = match crate::builtins::arith::nvalue(k, q)? {
        Some(v) => v,
        None => return Ok(None),
    };
    if !contains_real(q) && !discrete(&d) {
        // exact probability for a continuous distribution: leave it
        return Ok(None);
    }
    let v = quantile_num(&d, &p, qv);
    Ok(Some(if discrete(&d) { out_value(&d, v) } else { real_or_null(v) }))
}

/// Mean, Variance, StandardDeviation, Median and Quantile of a distribution.
pub fn moment(k: &mut Kernel, name: &str, dist: &Expr, extra: &[Expr]) -> R<Option<Expr>> {
    let d = match parse(dist) {
        Some(d) => d,
        None => return Ok(None),
    };
    let (mut m, mut v) = mean_var(&d);
    // moments that do not exist for small degrees of freedom
    let pv = params(k, &d)?;
    let undefined = Expr::sym("Indeterminate");
    match (&d, pv.as_deref()) {
        (D::StudentT(_), Some([n])) => {
            if *n <= 1.0 {
                m = undefined.clone();
                v = undefined.clone();
            } else if *n <= 2.0 {
                v = Expr::sym("Infinity");
            }
        }
        (D::FRatio(..), Some([_, mm])) => {
            if *mm <= 2.0 {
                m = undefined.clone();
            }
            if *mm <= 4.0 {
                v = undefined.clone();
            }
        }
        _ => {}
    }
    Ok(Some(match name {
        "Mean" => k.eval(&m)?,
        "Variance" => {
            let v = k.eval(&v)?;
            k.eval(&c("Together", vec![v]))?
        }
        "StandardDeviation" => k.eval(&c("Sqrt", vec![v]))?,
        "Quantile" if extra.len() == 1 => return quantile(k, dist, &extra[0]),
        "Median" => {
            if let D::Normal(m, _) = &d {
                m.clone()
            } else {
                let h = if contains_real(dist) { Expr::Real(0.5) } else { half() };
                match quantile(k, dist, &h)? {
                    Some(v) => v,
                    None => return Ok(None),
                }
            }
        }
        _ => return Ok(None),
    }))
}

pub const NAMES: &[&str] = &[
    "NormalDistribution", "StudentTDistribution", "ChiSquareDistribution", "FRatioDistribution", "ExponentialDistribution",
    "UniformDistribution", "BinomialDistribution", "PoissonDistribution", "PDF", "CDF", "InverseCDF", "RandomVariate", "Erf",
    "Erfc", "InverseErf", "InverseErfc", "GammaRegularized", "BetaRegularized", "Beta", "LogGamma", "Piecewise",
];
