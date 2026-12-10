//! Time series: ARMA-family processes, simulation (RandomFunction), fitting
//! by exact maximum likelihood (TimeSeriesModelFit), forecasts with
//! prediction limits (TimeSeriesForecast), and sample correlation functions.
//!
//! Fitting follows statsmodels' ARIMA, so the two can be checked against each
//! other: the series is differenced by (1-B)^d (1-B^s)^D; a constant (the
//! series mean) is included only when nothing is differenced; the exact
//! Gaussian likelihood of the differenced series comes from a Kalman filter
//! on the Harvey state-space form of the ARMA part, started from its
//! stationary covariance; the coefficients are kept stationary and invertible
//! by optimizing over partial autocorrelations; and standard errors come from
//! the outer product of the per-observation score vectors.
//!
//! Process conventions are Mathematica's: ARMAProcess[c, {a1, ...}, {b1, ...}, v]
//! is x[t] = c + a1 x[t-1] + ... + e[t] + b1 e[t-1] + ..., with Var[e] = v.

use super::assoc::make;
use super::c;
use super::dates::{self, D};
use crate::eval::{Kernel, R};
use crate::expr::Expr;

pub const NAMES: &[&str] = &[
    "ARProcess", "MAProcess", "ARMAProcess", "ARIMAProcess", "SARMAProcess", "SARIMAProcess", "RandomFunction",
    "TimeSeriesModelFit", "TimeSeriesModel", "TimeSeriesForecast", "CorrelationFunction", "PartialCorrelationFunction",
    "IncludeConstantBasis",
];

// ---------------------------------------------------------------------------
// Processes
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
struct Spec {
    /// the constant c of the difference equation, when there is one
    c: Option<f64>,
    ar: Vec<f64>,
    d: usize,
    ma: Vec<f64>,
    /// seasonal period (0 = none), seasonal AR, seasonal differences, seasonal MA
    s: usize,
    sar: Vec<f64>,
    sd: usize,
    sma: Vec<f64>,
    v: f64,
}

fn nums(e: &Expr) -> Option<Vec<f64>> {
    if !e.is_list() {
        return None;
    }
    e.args().iter().map(crate::num::num_f64).collect()
}

fn order(e: &Expr) -> Option<usize> {
    e.as_i64().filter(|n| *n >= 0 && *n <= 1000).map(|n| n as usize)
}

/// Read a process expression; None for anything else, or symbolic coefficients.
fn spec_of(e: &Expr) -> Option<Spec> {
    let name = e.head_name()?;
    let mut a: &[Expr] = e.args();
    let shape: usize = match name {
        "ARProcess" | "MAProcess" => 2,
        "ARMAProcess" => 3,
        "ARIMAProcess" | "SARMAProcess" => 4,
        "SARIMAProcess" => 5,
        _ => return None,
    };
    let mut cst = None;
    if a.len() == shape + 1 {
        cst = Some(crate::num::num_f64(&a[0])?);
        a = &a[1..];
    }
    if a.len() != shape {
        return None;
    }
    let v = crate::num::num_f64(a.last()?)?;
    if v.is_nan() || v <= 0.0 {
        return None;
    }
    let mut s = Spec { c: cst, ar: vec![], d: 0, ma: vec![], s: 0, sar: vec![], sd: 0, sma: vec![], v };
    match name {
        "ARProcess" => s.ar = nums(&a[0])?,
        "MAProcess" => s.ma = nums(&a[0])?,
        "ARMAProcess" => {
            s.ar = nums(&a[0])?;
            s.ma = nums(&a[1])?;
        }
        "ARIMAProcess" => {
            s.ar = nums(&a[0])?;
            s.d = order(&a[1])?;
            s.ma = nums(&a[2])?;
        }
        "SARMAProcess" => {
            s.ar = nums(&a[0])?;
            s.ma = nums(&a[1])?;
            let sea = a[2].args();
            if !a[2].is_list() || sea.len() != 3 {
                return None;
            }
            s.s = order(&sea[0]).filter(|n| *n >= 1)?;
            s.sar = nums(&sea[1])?;
            s.sma = nums(&sea[2])?;
        }
        _ => {
            s.ar = nums(&a[0])?;
            s.d = order(&a[1])?;
            s.ma = nums(&a[2])?;
            let sea = a[3].args();
            if !a[3].is_list() || sea.len() != 4 {
                return None;
            }
            s.s = order(&sea[0]).filter(|n| *n >= 1)?;
            s.sar = nums(&sea[1])?;
            s.sd = order(&sea[2])?;
            s.sma = nums(&sea[3])?;
        }
    }
    if s.ar.iter().chain(&s.ma).chain(&s.sar).chain(&s.sma).any(|x| !x.is_finite()) || s.d > 10 || s.sd > 10 {
        return None;
    }
    if s.s == 0 && (!s.sar.is_empty() || !s.sma.is_empty() || s.sd > 0) {
        return None;
    }
    if s.ar.len() + s.s * s.sar.len() > 5000 || s.ma.len() + s.s * s.sma.len() > 5000 {
        return None;
    }
    Some(s)
}

fn reals(v: &[f64]) -> Expr {
    Expr::list(v.iter().map(|x| Expr::Real(*x)).collect())
}

/// The process in Mathematica's form, choosing the simplest head that fits.
fn spec_expr(s: &Spec) -> Expr {
    let mut args = Vec::new();
    if let Some(cc) = s.c {
        args.push(Expr::Real(cc));
    }
    let v = Expr::Real(s.v);
    let name = if s.s > 0 {
        args.push(reals(&s.ar));
        if s.d > 0 || s.sd > 0 {
            args.push(Expr::int(s.d as i64));
            args.push(reals(&s.ma));
            args.push(Expr::list(vec![Expr::int(s.s as i64), reals(&s.sar), Expr::int(s.sd as i64), reals(&s.sma)]));
            "SARIMAProcess"
        } else {
            args.push(reals(&s.ma));
            args.push(Expr::list(vec![Expr::int(s.s as i64), reals(&s.sar), reals(&s.sma)]));
            "SARMAProcess"
        }
    } else if s.d > 0 {
        args.extend([reals(&s.ar), Expr::int(s.d as i64), reals(&s.ma)]);
        "ARIMAProcess"
    } else if s.ma.is_empty() && !s.ar.is_empty() {
        args.push(reals(&s.ar));
        "ARProcess"
    } else if s.ar.is_empty() && !s.ma.is_empty() {
        args.push(reals(&s.ma));
        "MAProcess"
    } else {
        args.extend([reals(&s.ar), reals(&s.ma)]);
        "ARMAProcess"
    };
    args.push(v);
    c(name, args)
}

/// Multiply two polynomials in B given by their coefficients (index = power).
fn polymul(a: &[f64], b: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0; a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        if *x == 0.0 {
            continue;
        }
        for (j, y) in b.iter().enumerate() {
            out[i + j] += x * y;
        }
    }
    out
}

/// 1 - a1 B - a2 B^2 ... (step = 1) or 1 - a1 B^s - ... (step = s)
fn lag_poly(coef: &[f64], step: usize, sign: f64) -> Vec<f64> {
    let mut p = vec![0.0; coef.len() * step + 1];
    p[0] = 1.0;
    for (i, a) in coef.iter().enumerate() {
        p[(i + 1) * step] = sign * a;
    }
    p
}

impl Spec {
    /// The full AR coefficients: x[t] = sum phi_k x[t-k] + ...
    fn phi(&self) -> Vec<f64> {
        let p = polymul(&lag_poly(&self.ar, 1, -1.0), &lag_poly(&self.sar, self.s.max(1), -1.0));
        p[1..].iter().map(|x| -x).collect()
    }
    /// The full MA coefficients: ... + e[t] + sum theta_k e[t-k]
    fn theta(&self) -> Vec<f64> {
        let p = polymul(&lag_poly(&self.ma, 1, 1.0), &lag_poly(&self.sma, self.s.max(1), 1.0));
        p[1..].to_vec()
    }
    /// (1-B)^d (1-B^s)^D
    fn diff_poly(&self) -> Vec<f64> {
        let mut p = vec![1.0];
        for _ in 0..self.d {
            p = polymul(&p, &[1.0, -1.0]);
        }
        for _ in 0..self.sd {
            p = polymul(&p, &lag_poly(&[1.0], self.s, -1.0));
        }
        p
    }
    /// The mean of the differenced series: c / (1 - sum phi)
    fn mu(&self) -> f64 {
        match self.c {
            Some(cc) => {
                let s: f64 = self.phi().iter().sum();
                cc / (1.0 - s)
            }
            None => 0.0,
        }
    }
    fn differenced(&self) -> bool {
        self.d > 0 || self.sd > 0
    }
}

fn difference(y: &[f64], dp: &[f64]) -> Vec<f64> {
    let k = dp.len() - 1;
    (k..y.len()).map(|t| dp.iter().enumerate().map(|(j, c)| c * y[t - j]).sum()).collect()
}

// ---------------------------------------------------------------------------
// Kalman filter on the Harvey form of an ARMA process (unit innovation variance)
// ---------------------------------------------------------------------------

struct Ssm {
    r: usize,
    phi: Vec<f64>,
    /// R = (1, theta_1, ..., theta_{r-1})
    rv: Vec<f64>,
}

struct Filtered {
    v: Vec<f64>,
    f: Vec<f64>,
    /// one-step prediction of the state after the last observation, and its covariance
    a: Vec<f64>,
    p: Vec<f64>,
}

impl Ssm {
    fn new(phi: &[f64], theta: &[f64]) -> Ssm {
        let r = phi.len().max(theta.len() + 1).max(1);
        let mut ph = vec![0.0; r];
        ph[..phi.len()].copy_from_slice(phi);
        let mut rv = vec![0.0; r];
        rv[0] = 1.0;
        rv[1..=theta.len()].copy_from_slice(theta);
        Ssm { r, phi: ph, rv }
    }
    /// T P T' for the companion-like T (phi in the first column, ones above the diagonal)
    fn tpt(&self, p: &[f64]) -> Vec<f64> {
        let r = self.r;
        // M = T P: row i = phi_i P[0,:] + P[i+1,:]
        let mut m = vec![0.0; r * r];
        for i in 0..r {
            for j in 0..r {
                let next = if i + 1 < r { p[(i + 1) * r + j] } else { 0.0 };
                m[i * r + j] = self.phi[i] * p[j] + next;
            }
        }
        // N = M T': N[i][j] = M[i][0] phi_j + M[i][j+1]
        let mut n = vec![0.0; r * r];
        for i in 0..r {
            for j in 0..r {
                let next = if j + 1 < r { m[i * r + j + 1] } else { 0.0 };
                n[i * r + j] = m[i * r] * self.phi[j] + next;
            }
        }
        n
    }
    fn ta(&self, a: &[f64]) -> Vec<f64> {
        (0..self.r).map(|i| self.phi[i] * a[0] + if i + 1 < self.r { a[i + 1] } else { 0.0 }).collect()
    }
    /// The stationary covariance P = T P T' + R R', by doubling.
    fn init_cov(&self) -> Option<Vec<f64>> {
        let r = self.r;
        let mut p: Vec<f64> = (0..r * r).map(|i| self.rv[i / r] * self.rv[i % r]).collect();
        let mut t = vec![0.0; r * r];
        for i in 0..r {
            t[i * r] = self.phi[i];
            if i + 1 < r {
                t[i * r + i + 1] = 1.0;
            }
        }
        let mul = |x: &[f64], y: &[f64]| -> Vec<f64> {
            let mut o = vec![0.0; r * r];
            for i in 0..r {
                for k in 0..r {
                    let a = x[i * r + k];
                    if a == 0.0 {
                        continue;
                    }
                    for j in 0..r {
                        o[i * r + j] += a * y[k * r + j];
                    }
                }
            }
            o
        };
        let tr = |x: &[f64]| -> Vec<f64> { (0..r * r).map(|i| x[(i % r) * r + i / r]).collect() };
        for _ in 0..80 {
            let apa = mul(&mul(&t, &p), &tr(&t));
            let big = p.iter().fold(0.0f64, |m, x| m.max(x.abs()));
            let step = apa.iter().fold(0.0f64, |m, x| m.max(x.abs()));
            for (x, y) in p.iter_mut().zip(&apa) {
                *x += y;
            }
            if !big.is_finite() || big > 1e12 {
                return None;
            }
            if step <= 1e-15 * big.max(1e-300) {
                return Some(p);
            }
            t = mul(&t, &t);
        }
        None
    }
    fn filter(&self, w: &[f64]) -> Option<Filtered> {
        let r = self.r;
        let q: Vec<f64> = (0..r * r).map(|i| self.rv[i / r] * self.rv[i % r]).collect();
        let mut p = self.init_cov()?;
        let mut a = vec![0.0; r];
        let mut vs = Vec::with_capacity(w.len());
        let mut fs = Vec::with_capacity(w.len());
        let mut steady = false;
        for &y in w {
            let v = y - a[0];
            let f = p[0];
            if !f.is_finite() || f <= 1e-300 {
                return None;
            }
            // K = T P e0 / F
            let pe: Vec<f64> = (0..r).map(|i| p[i * r]).collect();
            let k: Vec<f64> = self.ta(&pe).into_iter().map(|x| x / f).collect();
            let mut an = self.ta(&a);
            for i in 0..r {
                an[i] += k[i] * v;
            }
            a = an;
            if !steady {
                let mut pn = self.tpt(&p);
                let mut change = 0.0f64;
                for i in 0..r {
                    for j in 0..r {
                        let x = pn[i * r + j] + q[i * r + j] - k[i] * k[j] * f;
                        change = change.max((x - p[i * r + j]).abs());
                        pn[i * r + j] = x;
                    }
                }
                p = pn;
                // once the covariance stops changing it stays put
                if change < 1e-14 {
                    steady = true;
                }
            }
            vs.push(v);
            fs.push(f);
        }
        Some(Filtered { v: vs, f: fs, a, p })
    }
}

/// Concentrated log-likelihood of w (already centered) and the estimate of sigma^2.
fn concentrated(ssm: &Ssm, w: &[f64]) -> Option<(f64, f64)> {
    let fl = ssm.filter(w)?;
    let n = w.len() as f64;
    let s: f64 = fl.v.iter().zip(&fl.f).map(|(v, f)| v * v / f).sum();
    let s2 = s / n;
    if s2.is_nan() || s2 <= 0.0 {
        return None;
    }
    let lf: f64 = fl.f.iter().map(|f| f.ln()).sum();
    Some((-0.5 * n * ((2.0 * std::f64::consts::PI).ln() + s2.ln() + 1.0) - 0.5 * lf, s2))
}

// ---------------------------------------------------------------------------
// Parameter transforms: stationary AR / invertible MA from unconstrained values
// ---------------------------------------------------------------------------

/// Partial autocorrelations in (-1, 1) to AR coefficients (Durbin-Levinson).
fn pacf_to_ar(r: &[f64]) -> Vec<f64> {
    let mut phi: Vec<f64> = Vec::new();
    for (k, &rk) in r.iter().enumerate() {
        let mut new = vec![0.0; k + 1];
        new[k] = rk;
        for i in 0..k {
            new[i] = phi[i] - rk * phi[k - 1 - i];
        }
        phi = new;
    }
    phi
}

/// AR coefficients back to partial autocorrelations; None if not stationary.
fn ar_to_pacf(phi: &[f64]) -> Option<Vec<f64>> {
    let mut cur = phi.to_vec();
    let mut r = vec![0.0; phi.len()];
    for k in (0..phi.len()).rev() {
        let rk = cur[k];
        if rk.is_nan() || rk.abs() >= 1.0 {
            return None;
        }
        r[k] = rk;
        let den = 1.0 - rk * rk;
        cur = (0..k).map(|i| (cur[i] + rk * cur[k - 1 - i]) / den).collect();
    }
    Some(r)
}

fn squash(u: f64) -> f64 {
    u / (1.0 + u * u).sqrt()
}
fn unsquash(r: f64) -> f64 {
    let r = r.clamp(-0.999, 0.999);
    r / (1.0 - r * r).sqrt()
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Orders {
    p: usize,
    d: usize,
    q: usize,
    sp: usize,
    sd: usize,
    sq: usize,
    s: usize,
    constant: bool,
}

impl Orders {
    fn ncoef(&self) -> usize {
        self.p + self.q + self.sp + self.sq + self.constant as usize
    }
    /// Unconstrained vector -> (mu, spec without c) on the scaled data
    fn unpack(&self, x: &[f64]) -> (f64, Spec) {
        let mut i = 0;
        let mu = if self.constant {
            i = 1;
            x[0]
        } else {
            0.0
        };
        let mut take = |n: usize| -> Vec<f64> {
            let v: Vec<f64> = x[i..i + n].iter().map(|u| squash(*u)).collect();
            i += n;
            v
        };
        let ar = pacf_to_ar(&take(self.p));
        let ma: Vec<f64> = pacf_to_ar(&take(self.q)).iter().map(|x| -x).collect();
        let sar = pacf_to_ar(&take(self.sp));
        let sma: Vec<f64> = pacf_to_ar(&take(self.sq)).iter().map(|x| -x).collect();
        (mu, Spec { c: None, ar, d: self.d, ma, s: self.s, sar, sd: self.sd, sma, v: 1.0 })
    }
    fn pack(&self, mu: f64, s: &Spec) -> Option<Vec<f64>> {
        let mut x = Vec::new();
        if self.constant {
            x.push(mu);
        }
        let neg = |v: &[f64]| -> Vec<f64> { v.iter().map(|x| -x).collect() };
        for r in [ar_to_pacf(&s.ar)?, ar_to_pacf(&neg(&s.ma))?, ar_to_pacf(&s.sar)?, ar_to_pacf(&neg(&s.sma))?] {
            x.extend(r.iter().map(|r| unsquash(*r)));
        }
        Some(x)
    }
}

/// Minimize f by BFGS with central-difference gradients.
fn bfgs(f: &dyn Fn(&[f64]) -> f64, x0: Vec<f64>) -> (Vec<f64>, f64) {
    let n = x0.len();
    let mut x = x0;
    let mut fx = f(&x);
    if n == 0 || !fx.is_finite() {
        return (x, fx);
    }
    let grad = |x: &[f64]| -> Vec<f64> {
        let mut g = vec![0.0; n];
        let mut y = x.to_vec();
        for i in 0..n {
            let h = 1e-6 * x[i].abs().max(1.0);
            y[i] = x[i] + h;
            let a = f(&y);
            y[i] = x[i] - h;
            let b = f(&y);
            y[i] = x[i];
            g[i] = if a.is_finite() && b.is_finite() { (a - b) / (2.0 * h) } else { 0.0 };
        }
        g
    };
    let mut g = grad(&x);
    let mut h: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect()).collect();
    let mut quiet = 0;
    for _ in 0..400 {
        let mut dir: Vec<f64> = (0..n).map(|i| -(0..n).map(|j| h[i][j] * g[j]).sum::<f64>()).collect();
        let mut slope: f64 = dir.iter().zip(&g).map(|(d, g)| d * g).sum();
        if slope.is_nan() || slope >= 0.0 {
            h = (0..n).map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect()).collect();
            dir = g.iter().map(|x| -x).collect();
            slope = -g.iter().map(|x| x * x).sum::<f64>();
            if slope == 0.0 {
                break;
            }
        }
        // keep steps moderate in the unconstrained space
        let len = dir.iter().map(|x| x * x).sum::<f64>().sqrt();
        let mut t = if len > 5.0 { 5.0 / len } else { 1.0 };
        let mut moved = false;
        let mut xn = x.clone();
        let mut fnew = fx;
        for _ in 0..40 {
            xn = x.iter().zip(&dir).map(|(a, d)| a + t * d).collect();
            fnew = f(&xn);
            if fnew.is_finite() && fnew <= fx + 1e-4 * t * slope {
                moved = true;
                break;
            }
            t *= 0.5;
        }
        if !moved {
            break;
        }
        let gn = grad(&xn);
        let s: Vec<f64> = xn.iter().zip(&x).map(|(a, b)| a - b).collect();
        let y: Vec<f64> = gn.iter().zip(&g).map(|(a, b)| a - b).collect();
        let sy: f64 = s.iter().zip(&y).map(|(a, b)| a * b).sum();
        let improvement = fx - fnew;
        x = xn;
        fx = fnew;
        g = gn;
        if sy > 1e-12 {
            // H <- (I - rho s y') H (I - rho y s') + rho s s'
            let rho = 1.0 / sy;
            let hy: Vec<f64> = (0..n).map(|i| (0..n).map(|j| h[i][j] * y[j]).sum()).collect();
            let yhy: f64 = y.iter().zip(&hy).map(|(a, b)| a * b).sum();
            for i in 0..n {
                for j in 0..n {
                    h[i][j] += -rho * (hy[i] * s[j] + s[i] * hy[j]) + (rho * rho * yhy + rho) * s[i] * s[j];
                }
            }
        }
        let gmax = g.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        if gmax < 1e-6 {
            break;
        }
        if improvement < 1e-12 * (1.0 + fx.abs()) {
            quiet += 1;
            if quiet >= 3 {
                break;
            }
        } else {
            quiet = 0;
        }
    }
    (x, fx)
}

// ---------------------------------------------------------------------------
// Sample correlation functions
// ---------------------------------------------------------------------------

fn acf(x: &[f64], hmax: usize) -> Vec<f64> {
    let n = x.len();
    let m = x.iter().sum::<f64>() / n as f64;
    let c0: f64 = x.iter().map(|v| (v - m) * (v - m)).sum();
    (0..=hmax)
        .map(|h| {
            if h >= n || c0 == 0.0 {
                return if h == 0 { 1.0 } else { 0.0 };
            }
            (0..n - h).map(|t| (x[t] - m) * (x[t + h] - m)).sum::<f64>() / c0
        })
        .collect()
}

/// Partial autocorrelations at lags 1..=hmax from autocorrelations rho[0..=hmax].
fn pacf_from_acf(rho: &[f64]) -> Vec<f64> {
    let hmax = rho.len() - 1;
    let mut out = Vec::new();
    let mut phi: Vec<f64> = Vec::new();
    let mut v = rho[0];
    for k in 1..=hmax {
        let num = rho[k] - (0..phi.len()).map(|j| phi[j] * rho[k - 1 - j]).sum::<f64>();
        let a = if v.abs() > 1e-300 { num / v } else { 0.0 };
        let mut new = vec![0.0; k];
        new[k - 1] = a;
        for j in 0..k - 1 {
            new[j] = phi[j] - a * phi[k - 2 - j];
        }
        phi = new;
        v *= 1.0 - a * a;
        out.push(a);
    }
    out
}

/// Yule-Walker AR coefficients of order p from autocorrelations.
fn yule_walker(rho: &[f64], p: usize) -> Vec<f64> {
    if p == 0 {
        return vec![];
    }
    let mut phi: Vec<f64> = Vec::new();
    let mut v = rho[0];
    for k in 1..=p {
        let num = rho[k] - (0..phi.len()).map(|j| phi[j] * rho[k - 1 - j]).sum::<f64>();
        let a = if v.abs() > 1e-300 { (num / v).clamp(-0.95, 0.95) } else { 0.0 };
        let mut new = vec![0.0; k];
        new[k - 1] = a;
        for j in 0..k - 1 {
            new[j] = phi[j] - a * phi[k - 2 - j];
        }
        phi = new;
        v *= 1.0 - a * a;
    }
    phi
}

/// Theoretical autocovariances of a stationary ARMA process, lags 0..=hmax.
fn process_acov(s: &Spec, hmax: usize) -> Option<Vec<f64>> {
    let phi = s.phi();
    let theta = s.theta();
    // psi weights of the MA(infinity) form, until they die out
    let mut psi = vec![1.0];
    for j in 1..200_000 {
        let mut x = if j <= theta.len() { theta[j - 1] } else { 0.0 };
        for (i, p) in phi.iter().enumerate() {
            if j > i {
                x += p * psi[j - 1 - i];
            }
        }
        if !x.is_finite() || x.abs() > 1e12 {
            return None;
        }
        psi.push(x);
        if j > theta.len() + phi.len() + hmax && psi[psi.len().saturating_sub(phi.len().max(1) + 1)..].iter().all(|v| v.abs() < 1e-13) {
            break;
        }
        if j == 199_999 {
            return None;
        }
    }
    Some((0..=hmax).map(|h| s.v * (0..psi.len().saturating_sub(h)).map(|j| psi[j] * psi[j + h]).sum::<f64>()).collect())
}

/// KPSS level-stationarity statistic (Bartlett window, short lags as in pmdarima).
fn kpss(x: &[f64]) -> f64 {
    let n = x.len();
    let m = x.iter().sum::<f64>() / n as f64;
    let e: Vec<f64> = x.iter().map(|v| v - m).collect();
    let mut s = 0.0;
    let mut ss = 0.0;
    for v in &e {
        s += v;
        ss += s * s;
    }
    let l = ((3.0 * (n as f64).sqrt() / 13.0) as usize).min(n - 1);
    let mut lr = e.iter().map(|v| v * v).sum::<f64>() / n as f64;
    for k in 1..=l {
        let w = 1.0 - k as f64 / (l as f64 + 1.0);
        lr += 2.0 * w * (k..n).map(|t| e[t] * e[t - k]).sum::<f64>() / n as f64;
    }
    if lr <= 0.0 {
        return 0.0;
    }
    ss / (n as f64 * n as f64) / lr
}

/// Seasonal strength of x with period s from a classical decomposition.
fn seasonal_strength(x: &[f64], s: usize) -> f64 {
    let n = x.len();
    if s < 2 || n < 2 * s + 1 {
        return 0.0;
    }
    // centered moving average of length s (2 x s when s is even)
    let half = s / 2;
    let mut detr = vec![f64::NAN; n];
    for t in half..n - half {
        let tr = if s.is_multiple_of(2) {
            (0.5 * x[t - half] + 0.5 * x[t + half] + (t + 1 - half..t + half).map(|i| x[i]).sum::<f64>()) / s as f64
        } else {
            (t - half..=t + half).map(|i| x[i]).sum::<f64>() / s as f64
        };
        detr[t] = x[t] - tr;
    }
    let mut seas = vec![0.0; s];
    for (j, sj) in seas.iter_mut().enumerate() {
        let v: Vec<f64> = (j..n).step_by(s).map(|t| detr[t]).filter(|v| v.is_finite()).collect();
        if !v.is_empty() {
            *sj = v.iter().sum::<f64>() / v.len() as f64;
        }
    }
    let ms = seas.iter().sum::<f64>() / s as f64;
    let var = |v: &[f64]| {
        let m = v.iter().sum::<f64>() / v.len() as f64;
        v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len() as f64
    };
    let dt: Vec<f64> = (0..n).filter(|t| detr[*t].is_finite()).map(|t| detr[t]).collect();
    let rem: Vec<f64> = (0..n).filter(|t| detr[*t].is_finite()).map(|t| detr[t] - (seas[t % s] - ms)).collect();
    let vd = var(&dt);
    if vd <= 0.0 {
        return 0.0;
    }
    (1.0 - var(&rem) / vd).max(0.0)
}

/// The smallest root modulus of 1 + c1 z + c2 z^2 + ... (Durand-Kerner);
/// infinity for a constant polynomial.
fn min_root(coef: &[f64]) -> f64 {
    let mut p: Vec<f64> = coef.to_vec();
    while p.last().is_some_and(|x| x.abs() < 1e-14) {
        p.pop();
    }
    let n = p.len();
    if n == 0 {
        return f64::INFINITY;
    }
    // roots of 1 + p1 z + ... + pn z^n, monic form z^n + (p_{n-1}/p_n) z^{n-1} + ... + 1/p_n
    let lead = p[n - 1];
    let a: Vec<f64> = (0..n).map(|i| if i == 0 { 1.0 / lead } else { p[i - 1] / lead }).collect();
    let eval = |z: (f64, f64)| -> (f64, f64) {
        // z^n + a[n-1] z^{n-1} + ... + a[0], by Horner
        let mut r = (1.0, 0.0);
        for i in (0..n).rev() {
            r = (r.0 * z.0 - r.1 * z.1 + a[i], r.0 * z.1 + r.1 * z.0);
        }
        r
    };
    let mut z: Vec<(f64, f64)> = (0..n).map(|k| {
        let t = 0.4 + 2.0 * std::f64::consts::PI * k as f64 / n as f64;
        let r = a[0].abs().powf(1.0 / n as f64).max(0.5);
        (r * t.cos(), r * t.sin())
    }).collect();
    for _ in 0..500 {
        let mut change = 0.0f64;
        for i in 0..n {
            let num = eval(z[i]);
            let mut den = (1.0, 0.0);
            for j in 0..n {
                if i != j {
                    let d = (z[i].0 - z[j].0, z[i].1 - z[j].1);
                    den = (den.0 * d.0 - den.1 * d.1, den.0 * d.1 + den.1 * d.0);
                }
            }
            let m = den.0 * den.0 + den.1 * den.1;
            if m == 0.0 {
                continue;
            }
            let q = ((num.0 * den.0 + num.1 * den.1) / m, (num.1 * den.0 - num.0 * den.1) / m);
            z[i] = (z[i].0 - q.0, z[i].1 - q.1);
            change = change.max(q.0.abs() + q.1.abs());
        }
        if change < 1e-13 {
            break;
        }
    }
    z.iter().map(|w| w.0.hypot(w.1)).fold(f64::INFINITY, f64::min)
}

/// Whether a fitted model has an AR or MA root within 1% of the unit circle,
/// as auto.arima's check does: such a model is on the edge of being
/// non-stationary or non-invertible, and an equivalent simpler one exists.
fn near_unit_root(s: &Spec) -> bool {
    let neg: Vec<f64> = s.ar.iter().map(|x| -x).collect();
    let sneg: Vec<f64> = s.sar.iter().map(|x| -x).collect();
    let season = |c: &[f64]| min_root(c).powf(1.0 / s.s.max(1) as f64);
    min_root(&neg) < 1.01 || min_root(&s.ma) < 1.01 || season(&sneg) < 1.01 || season(&s.sma) < 1.01
}

// ---------------------------------------------------------------------------
// Fitting
// ---------------------------------------------------------------------------

struct Fit {
    o: Orders,
    spec: Spec,
    mu: f64,
    ll: f64,
    n: usize,
}

impl Fit {
    fn k(&self) -> usize {
        self.o.ncoef() + 1
    }
    fn aic(&self) -> f64 {
        -2.0 * self.ll + 2.0 * self.k() as f64
    }
    fn bic(&self) -> f64 {
        -2.0 * self.ll + self.k() as f64 * (self.n as f64).ln()
    }
    fn aicc(&self) -> f64 {
        let k = self.k() as f64;
        let n = self.n as f64;
        if n - k - 1.0 <= 0.0 {
            return f64::INFINITY;
        }
        self.aic() + 2.0 * k * (k + 1.0) / (n - k - 1.0)
    }
    fn criterion(&self, name: &str) -> f64 {
        match name {
            "BIC" | "SBC" => self.bic(),
            "AICc" => self.aicc(),
            _ => self.aic(),
        }
    }
}

/// Exact maximum likelihood for given orders.
fn fit_orders(y: &[f64], o: Orders) -> Option<Fit> {
    let base = Spec { c: None, ar: vec![], d: o.d, ma: vec![], s: o.s, sar: vec![], sd: o.sd, sma: vec![], v: 1.0 };
    let w = difference(y, &base.diff_poly());
    let n = w.len();
    if n < o.ncoef() + 3 {
        return None;
    }
    // a state longer than the data cannot be identified (and is slow to filter)
    let r = (o.p + o.s * o.sp).max(o.q + o.s * o.sq + 1);
    if r > n || r > 200 {
        return None;
    }
    // work on a scaled copy so the optimizer sees numbers near 1
    let mean = w.iter().sum::<f64>() / n as f64;
    let scale = {
        let c = if o.constant { mean } else { 0.0 };
        let v = (w.iter().map(|x| (x - c) * (x - c)).sum::<f64>() / n as f64).sqrt();
        if v > 0.0 && v.is_finite() {
            v
        } else {
            1.0
        }
    };
    let ws: Vec<f64> = w.iter().map(|x| x / scale).collect();
    let obj = |x: &[f64]| -> f64 {
        let (mu, s) = o.unpack(x);
        let ssm = Ssm::new(&s.phi(), &s.theta());
        let wc: Vec<f64> = ws.iter().map(|v| v - mu).collect();
        match concentrated(&ssm, &wc) {
            Some((ll, _)) if ll.is_finite() => -ll,
            _ => f64::INFINITY,
        }
    };
    // starting points: Yule-Walker AR with zero MA, and all zeros
    let mu0 = if o.constant { mean / scale } else { 0.0 };
    let centered: Vec<f64> = ws.iter().map(|v| v - mu0).collect();
    let hmax = (o.p.max(o.sp * o.s.max(1))).min(n - 1);
    let rho = acf(&centered, hmax.max(1));
    let ar0 = yule_walker(&rho, o.p.min(n - 1));
    let sar0 = if o.sp > 0 && o.s > 0 {
        let srho: Vec<f64> = (0..=o.sp).map(|j| if j * o.s < rho.len() { rho[j * o.s] } else { 0.0 }).collect();
        yule_walker(&srho, o.sp)
    } else {
        vec![]
    };
    let mut starts = Vec::new();
    let s1 = Spec { ar: ar0, ma: vec![0.0; o.q], sar: sar0, sma: vec![0.0; o.sq], ..base.clone() };
    if let Some(x) = o.pack(mu0, &s1) {
        starts.push(x);
    }
    let zero = Spec { ar: vec![0.0; o.p], ma: vec![0.0; o.q], sar: vec![0.0; o.sp], sma: vec![0.0; o.sq], ..base.clone() };
    starts.push(o.pack(mu0, &zero)?);
    if o.q + o.sq > 0 {
        let st = Spec { ar: vec![0.0; o.p], ma: vec![0.3; o.q].into_iter().enumerate().map(|(i, v)| if i == 0 { v } else { 0.0 }).collect(), sar: vec![0.0; o.sp], sma: (0..o.sq).map(|i| if i == 0 { -0.3 } else { 0.0 }).collect(), ..base.clone() };
        if let Some(x) = o.pack(mu0, &st) {
            starts.push(x);
        }
    }
    let mut best: Option<(Vec<f64>, f64)> = None;
    for x0 in starts {
        let (x, f) = bfgs(&obj, x0);
        if f.is_finite() && best.as_ref().is_none_or(|b| f < b.1 - 1e-9) {
            best = Some((x, f));
        }
    }
    let (x, _) = best?;
    let (mus, mut spec) = o.unpack(&x);
    let ssm = Ssm::new(&spec.phi(), &spec.theta());
    let wc: Vec<f64> = ws.iter().map(|v| v - mus).collect();
    let (ll_s, s2) = concentrated(&ssm, &wc)?;
    let mu = mus * scale;
    spec.v = s2 * scale * scale;
    if o.constant {
        let phisum: f64 = spec.phi().iter().sum();
        spec.c = Some(mu * (1.0 - phisum));
    }
    Some(Fit { o, spec, mu, ll: ll_s - n as f64 * scale.ln(), n })
}

/// Per-observation log-likelihoods at natural parameters [mu?, ar, ma, sar, sma, sigma2].
fn obs_loglik(y: &[f64], o: &Orders, theta: &[f64]) -> Option<Vec<f64>> {
    let mut i = 0;
    let mu = if o.constant {
        i = 1;
        theta[0]
    } else {
        0.0
    };
    let mut take = |n: usize| -> Vec<f64> {
        let v = theta[i..i + n].to_vec();
        i += n;
        v
    };
    let s = Spec { c: None, ar: take(o.p), d: o.d, ma: take(o.q), s: o.s, sar: take(o.sp), sd: o.sd, sma: take(o.sq), v: 1.0 };
    let s2 = theta[i];
    if s2.is_nan() || s2 <= 0.0 {
        return None;
    }
    let w: Vec<f64> = difference(y, &s.diff_poly()).iter().map(|v| v - mu).collect();
    let fl = Ssm::new(&s.phi(), &s.theta()).filter(&w)?;
    let l2p = (2.0 * std::f64::consts::PI).ln();
    Some(fl.v.iter().zip(&fl.f).map(|(v, f)| -0.5 * (l2p + (s2 * f).ln() + v * v / (s2 * f))).collect())
}

fn natural(f: &Fit) -> Vec<f64> {
    let mut t = Vec::new();
    if f.o.constant {
        t.push(f.mu);
    }
    t.extend(&f.spec.ar);
    t.extend(&f.spec.ma);
    t.extend(&f.spec.sar);
    t.extend(&f.spec.sma);
    t.push(f.spec.v);
    t
}

fn invert(m: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = m.len();
    let mut a: Vec<Vec<f64>> = m.iter().enumerate().map(|(i, r)| r.iter().cloned().chain((0..n).map(|j| if i == j { 1.0 } else { 0.0 })).collect()).collect();
    for col in 0..n {
        let piv = (col..n).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[piv][col].abs() < 1e-300 {
            return None;
        }
        a.swap(col, piv);
        let d = a[col][col];
        for x in a[col].iter_mut() {
            *x /= d;
        }
        for r in 0..n {
            if r != col {
                let f = a[r][col];
                if f != 0.0 {
                    for j in 0..2 * n {
                        a[r][j] -= f * a[col][j];
                    }
                }
            }
        }
    }
    Some(a.into_iter().map(|r| r[n..].to_vec()).collect())
}

/// Covariance of the natural parameters from the outer product of the scores.
fn opg_cov(y: &[f64], f: &Fit) -> Option<Vec<Vec<f64>>> {
    let th = natural(f);
    let k = th.len();
    let mut scores: Vec<Vec<f64>> = Vec::with_capacity(k);
    let scale = f.spec.v.sqrt();
    for i in 0..k {
        let h = if f.o.constant && i == 0 { 1e-5 * f.mu.abs().max(scale) } else { 1e-5 * th[i].abs().max(1e-2) };
        let mut a = th.clone();
        a[i] += h;
        let mut b = th.clone();
        b[i] -= h;
        let la = obs_loglik(y, &f.o, &a)?;
        let lb = obs_loglik(y, &f.o, &b)?;
        scores.push(la.iter().zip(&lb).map(|(x, y)| (x - y) / (2.0 * h)).collect());
    }
    let n = scores[0].len();
    let m: Vec<Vec<f64>> = (0..k).map(|i| (0..k).map(|j| (0..n).map(|t| scores[i][t] * scores[j][t]).sum()).collect()).collect();
    invert(&m)
}

// ---------------------------------------------------------------------------
// Forecasts
// ---------------------------------------------------------------------------

/// Means and variances of y[n+h], h = 1..=hmax, given the data.
fn forecast(spec: &Spec, y: &[f64], hmax: usize) -> Option<Vec<(f64, f64)>> {
    let dp = spec.diff_poly();
    let mu = spec.mu();
    let w: Vec<f64> = difference(y, &dp).iter().map(|v| v - mu).collect();
    let ssm = Ssm::new(&spec.phi(), &spec.theta());
    let (a, p) = if w.is_empty() {
        (vec![0.0; ssm.r], ssm.init_cov()?)
    } else {
        let fl = ssm.filter(&w)?;
        (fl.a, fl.p)
    };
    let r = ssm.r;
    let q: Vec<f64> = (0..r * r).map(|i| ssm.rv[i / r] * ssm.rv[i % r]).collect();
    // means of the differenced series, and P[n+h] for each step
    let mut m = Vec::with_capacity(hmax);
    let mut ps = Vec::with_capacity(hmax);
    let (mut ah, mut ph) = (a, p);
    for _ in 0..hmax {
        m.push(ah[0] + mu);
        ps.push(ph.clone());
        ah = ssm.ta(&ah);
        let mut pn = ssm.tpt(&ph);
        for (x, y) in pn.iter_mut().zip(&q) {
            *x += y;
        }
        ph = pn;
    }
    // e0' T^k, for the covariances of the differenced forecasts
    let mut g: Vec<Vec<f64>> = Vec::with_capacity(hmax);
    let mut cur = vec![0.0; r];
    cur[0] = 1.0;
    for _ in 0..hmax {
        g.push(cur.clone());
        let mut nx = vec![0.0; r];
        nx[0] = (0..r).map(|i| cur[i] * ssm.phi[i]).sum();
        nx[1..r].copy_from_slice(&cur[..r - 1]);
        cur = nx;
    }
    let cov = |i: usize, j: usize| -> f64 {
        let (i, j) = if i <= j { (i, j) } else { (j, i) };
        (0..r).map(|t| g[j - i][t] * ps[i][t * r]).sum::<f64>() * spec.v
    };
    // undo the differencing: y[t] = w[t] - sum_{k>=1} dp[k] y[t-k]
    let deg = dp.len() - 1;
    let mut inv = vec![1.0];
    for k in 1..hmax {
        let x: f64 = -(1..=k.min(deg)).map(|j| dp[j] * inv[k - j]).sum::<f64>();
        inv.push(x);
    }
    let mut hist = y.to_vec();
    let mut out = Vec::with_capacity(hmax);
    for h in 0..hmax {
        let t = hist.len();
        let mut mean = m[h];
        for j in 1..=deg {
            if t >= j {
                mean -= dp[j] * hist[t - j];
            }
        }
        hist.push(mean);
        let mut var = 0.0;
        for i in 0..=h {
            for j in 0..=h {
                var += inv[h - i] * inv[h - j] * cov(i, j);
            }
        }
        out.push((mean, var.max(0.0)));
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// Data
// ---------------------------------------------------------------------------

/// Spacing of dated data: n units of "Day" or "Month".
#[derive(Clone, Copy)]
struct Step {
    n: i64,
    unit: &'static str,
}

fn day_number(d: &D) -> i64 {
    dates::days_from_civil(d.y, d.mo, d.d)
}

fn step_of(t: &[D]) -> Option<Step> {
    if t.len() < 2 {
        return None;
    }
    let days: Vec<i64> = t.windows(2).map(|w| day_number(&w[1]) - day_number(&w[0])).collect();
    if days[0] > 0 && days.iter().all(|d| *d == days[0]) {
        return Some(Step { n: days[0], unit: "Day" });
    }
    let months: Vec<i64> = t.windows(2).map(|w| (w[1].y * 12 + w[1].mo) - (w[0].y * 12 + w[0].mo)).collect();
    if months[0] > 0 && months.iter().all(|m| *m == months[0]) && t.iter().all(|d| d.d == t[0].d || t[0].d >= 28) {
        return Some(Step { n: months[0], unit: "Month" });
    }
    None
}

/// The values of a series and, for {date, value} pairs, its dates.
type Series = (Vec<f64>, Option<Vec<D>>);

fn series(k: &mut Kernel, e: &Expr) -> R<Option<Series>> {
    if !e.is_list() || e.args().is_empty() {
        return Ok(None);
    }
    let a = e.args();
    if a.iter().all(|r| r.is_list() && r.args().len() == 2) && a.iter().all(|r| dates::date_of(&r.args()[0]).is_some()) {
        let mut t = Vec::new();
        let mut v = Vec::new();
        for r in a {
            t.push(dates::date_of(&r.args()[0]).unwrap());
            match crate::builtins::arith::nvalue(k, &r.args()[1])? {
                Some(x) if x.is_finite() => v.push(x),
                _ => return Ok(None),
            }
        }
        return Ok(Some((v, Some(t))));
    }
    let mut v = Vec::new();
    for x in a {
        match crate::builtins::arith::nvalue(k, x)? {
            Some(x) if x.is_finite() => v.push(x),
            _ => return Ok(None),
        }
    }
    Ok(Some((v, None)))
}

// ---------------------------------------------------------------------------
// TimeSeriesModelFit
// ---------------------------------------------------------------------------

/// Candidate orders for one slot: Automatic -> the default range, an integer,
/// a list of integers or a span.
fn candidates(e: Option<&Expr>, auto: &[usize]) -> Option<Vec<usize>> {
    match e {
        None => Some(auto.to_vec()),
        Some(x) if x.is_sym("Automatic") => Some(auto.to_vec()),
        Some(x) if x.as_i64().is_some() => Some(vec![order(x).filter(|n| *n <= 30)?]),
        Some(x) if x.is_list() => x.args().iter().map(|v| order(v).filter(|n| *n <= 30)).collect(),
        Some(x) if x.has_head("Span") && x.args().len() == 2 => {
            let a = order(&x.args()[0])?;
            let b = order(&x.args()[1])?.min(30);
            if a > b {
                return None;
            }
            Some((a..=b).collect())
        }
        _ => None,
    }
}

fn opt<'a>(opts: &'a [(String, Expr)], name: &str) -> Option<&'a Expr> {
    opts.iter().find(|(n, _)| n == name).map(|(_, v)| v)
}

/// The seasonal period when it is Automatic: from the spacing of dated data,
/// otherwise the strongest autocorrelation peak.
fn auto_period(y: &[f64], step: Option<Step>) -> Option<usize> {
    if let Some(st) = step {
        let s = match (st.unit, st.n) {
            ("Day", 1) => 7,
            ("Day", 7) => 52,
            ("Month", 1) => 12,
            ("Month", 3) => 4,
            _ => 0,
        };
        if s > 0 {
            return Some(s);
        }
    }
    let x = difference(y, &[1.0, -1.0]);
    let hmax = (x.len() / 2).min(60);
    if hmax < 3 {
        return None;
    }
    let r = acf(&x, hmax);
    let (best, val) = (2..=hmax).map(|h| (h, r[h])).max_by(|a, b| a.1.total_cmp(&b.1))?;
    (val > 0.3).then_some(best)
}

fn time_series_model_fit(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let who = "TimeSeriesModelFit";
    let (pos, opts): (Vec<Expr>, Vec<(String, Expr)>) = {
        let mut p = Vec::new();
        let mut o = Vec::new();
        for a in e.args() {
            if a.has_head("Rule") && a.args().len() == 2 && a.args()[0].sym_name().is_some() {
                o.push((a.args()[0].sym_name().unwrap().to_string(), a.args()[1].clone()));
            } else {
                p.push(a.clone());
            }
        }
        (p, o)
    };
    if pos.is_empty() || pos.len() > 2 {
        return Ok(None);
    }
    let (y, times) = match series(k, &pos[0])? {
        Some(s) => s,
        None => {
            k.message(who, "data", "The data should be a list of numbers, or of {date, number} pairs.");
            return Ok(None);
        }
    };
    if y.len() < 4 {
        k.message(who, "short", "There are too few data points to fit a model.");
        return Ok(None);
    }
    let step = times.as_ref().and_then(|t| step_of(t));
    if times.is_some() && step.is_none() {
        k.message(who, "step", "The dates must be evenly spaced, in days or in months.");
        return Ok(None);
    }
    let cl = match opt(&opts, "ConfidenceLevel") {
        Some(v) => match crate::builtins::arith::nvalue(k, v)? {
            Some(x) if x > 0.0 && x < 1.0 => x,
            _ => {
                k.message(who, "cl", "ConfidenceLevel must be a number between 0 and 1.");
                return Ok(None);
            }
        },
        None => 0.95,
    };
    let crit = match opt(&opts, "Method") {
        Some(m) if m.is_list() => m.args().iter().find_map(|r| (r.has_head("Rule") && r.args()[0].as_str() == Some("SelectionCriterion")).then(|| r.args()[1].as_str().map(|s| s.to_string()))).flatten(),
        _ => None,
    }
    .unwrap_or_else(|| "AIC".to_string());
    if !["AIC", "AICc", "BIC", "SBC"].contains(&crit.as_str()) {
        k.message(who, "crit", "The selection criterion must be \"AIC\", \"AICc\", \"BIC\" or \"SBC\".");
        return Ok(None);
    }
    let constant_opt = opt(&opts, "IncludeConstantBasis").map(|v| v.is_true());
    // family and order candidates
    let (family, params) = match pos.get(1) {
        None => ("ARIMA".to_string(), None),
        Some(x) if x.is_sym("Automatic") => ("ARIMA".to_string(), None),
        Some(x) if x.as_str().is_some() => (x.as_str().unwrap().to_string(), None),
        Some(x) if x.is_list() && x.args().len() == 2 && x.args()[0].as_str().is_some() => (x.args()[0].as_str().unwrap().to_string(), Some(x.args()[1].clone())),
        _ => {
            k.message(who, "spec", "The model should be a family such as \"ARIMA\", or {\"ARIMA\", {p, d, q}}.");
            return Ok(None);
        }
    };
    let get = |e: &Option<Expr>, i: usize| -> Option<Expr> { e.as_ref().and_then(|x| if x.is_list() { x.args().get(i).cloned() } else { None }) };
    let bad = |k: &mut Kernel| {
        k.message(who, "spec", "The orders do not fit the model family.");
        Ok(None)
    };
    let lo3: Vec<usize> = (0..=3).collect();
    let lo2: Vec<usize> = (0..=2).collect();
    let lo1: Vec<usize> = (0..=1).collect();
    let lo5: Vec<usize> = (0..=5).collect();
    // slots: p, d, q, sp, sd, sq as candidate lists (None for d/sd = choose by test), s
    // candidate p, d, q, seasonal p, d, q (None: choose d by a test), period
    type Slots = (Vec<usize>, Option<Vec<usize>>, Vec<usize>, Vec<usize>, Option<Vec<usize>>, Vec<usize>, usize);
    let (ps, ds, qs, sps, sds, sqs, s): Slots;
    match family.as_str() {
        "AR" | "MA" => {
            let one = match params.as_ref() {
                None => lo5.clone(),
                Some(p) if p.is_list() && p.args().len() == 1 => match candidates(p.args().first(), &lo5) {
                    Some(v) => v,
                    None => return bad(k),
                },
                Some(p) => match candidates(Some(p), &lo5) {
                    Some(v) => v,
                    None => return bad(k),
                },
            };
            if family == "AR" {
                (ps, qs) = (one, vec![0]);
            } else {
                (ps, qs) = (vec![0], one);
            }
            (ds, sps, sds, sqs, s) = (Some(vec![0]), vec![0], Some(vec![0]), vec![0], 0);
        }
        "ARMA" => {
            if params.as_ref().is_some_and(|p| !p.is_list() || p.args().len() != 2) {
                return bad(k);
            }
            match (candidates(get(&params, 0).as_ref(), &lo3), candidates(get(&params, 1).as_ref(), &lo3)) {
                (Some(a), Some(b)) => (ps, qs) = (a, b),
                _ => return bad(k),
            }
            (ds, sps, sds, sqs, s) = (Some(vec![0]), vec![0], Some(vec![0]), vec![0], 0);
        }
        "ARIMA" => {
            if params.as_ref().is_some_and(|p| !p.is_list() || p.args().len() != 3) {
                return bad(k);
            }
            let d = match get(&params, 1) {
                None => None,
                Some(x) if x.is_sym("Automatic") => None,
                Some(x) => match candidates(Some(&x), &lo2) {
                    Some(v) if v.iter().all(|d| *d <= 3) => Some(v),
                    _ => return bad(k),
                },
            };
            match (candidates(get(&params, 0).as_ref(), &lo3), candidates(get(&params, 2).as_ref(), &lo3)) {
                (Some(a), Some(b)) => (ps, qs) = (a, b),
                _ => return bad(k),
            }
            (ds, sps, sds, sqs, s) = (d, vec![0], Some(vec![0]), vec![0], 0);
        }
        "SARMA" | "SARIMA" => {
            let integrated = family == "SARIMA";
            let n_ns = if integrated { 3 } else { 2 };
            // {"SARIMA", s}, {"SARIMA", {{p,d,q},{sp,sd,sq},s}} or the SARMA form
            let (ns, se, sv): (Option<Expr>, Option<Expr>, Option<Expr>) = match params.as_ref() {
                None => (None, None, None),
                Some(x) if x.as_i64().is_some() || x.is_sym("Automatic") => (None, None, Some(x.clone())),
                Some(x) if x.is_list() && x.args().len() == 3 => (Some(x.args()[0].clone()), Some(x.args()[1].clone()), Some(x.args()[2].clone())),
                _ => return bad(k),
            };
            let period = match sv {
                None => None,
                Some(x) if x.is_sym("Automatic") => None,
                Some(x) => match order(&x).filter(|s| *s >= 2 && *s <= 400) {
                    Some(s) => Some(s),
                    None => return bad(k),
                },
            };
            let period = match period.or_else(|| auto_period(&y, step)) {
                Some(s) => s,
                None => {
                    k.message(who, "season", "No seasonal period was found; give one, as in {\"SARIMA\", 12}.");
                    return Ok(None);
                }
            };
            if period >= y.len() {
                k.message(who, "seasonlen", "The seasonal period must be shorter than the data.");
                return Ok(None);
            }
            for part in [&ns, &se] {
                if part.as_ref().is_some_and(|p| !p.is_list() || p.args().len() != n_ns) {
                    return bad(k);
                }
            }
            let slot = |part: &Option<Expr>, i: usize| -> Option<Expr> { part.as_ref().map(|p| p.args()[i].clone()) };
            let dlist = |x: Option<Expr>| -> Result<Option<Vec<usize>>, ()> {
                match x {
                    None => Ok(None),
                    Some(x) if x.is_sym("Automatic") => Ok(None),
                    Some(x) => candidates(Some(&x), &lo1).filter(|v| v.iter().all(|d| *d <= 2)).map(Some).ok_or(()),
                }
            };
            let (pi, qi) = if integrated { (0, 2) } else { (0, 1) };
            let (dd, sdd) = if integrated {
                match (dlist(slot(&ns, 1)), dlist(slot(&se, 1))) {
                    (Ok(a), Ok(b)) => (a, b),
                    _ => return bad(k),
                }
            } else {
                (Some(vec![0]), Some(vec![0]))
            };
            match (candidates(slot(&ns, pi).as_ref(), &lo2), candidates(slot(&ns, qi).as_ref(), &lo2), candidates(slot(&se, pi).as_ref(), &lo1), candidates(slot(&se, qi).as_ref(), &lo1)) {
                (Some(a), Some(b), Some(c2), Some(d2)) => (ps, qs, sps, sqs) = (a, b, c2, d2),
                _ => return bad(k),
            }
            (ds, sds, s) = (dd, sdd, period);
        }
        _ => {
            k.message(who, "fam", "The model family must be one of \"AR\", \"MA\", \"ARMA\", \"ARIMA\", \"SARMA\" or \"SARIMA\".");
            return Ok(None);
        }
    }
    // differencing: the KPSS test for d, seasonal strength for D, when not given
    let sd_list = match sds {
        Some(v) => v,
        None => vec![if s > 0 && seasonal_strength(&y, s) > 0.64 && y.len() > 2 * s + 4 { 1 } else { 0 }],
    };
    let mut fits: Vec<Fit> = Vec::new();
    let mut tried = 0usize;
    for &sd in &sd_list {
        let d_list = match &ds {
            Some(v) => v.clone(),
            None => {
                let mut x = difference(&y, &Spec { c: None, ar: vec![], d: 0, ma: vec![], s, sar: vec![], sd, sma: vec![], v: 1.0 }.diff_poly());
                let mut d = 0;
                while d < 2 && x.len() > 10 && kpss(&x) > 0.463 {
                    x = difference(&x, &[1.0, -1.0]);
                    d += 1;
                }
                vec![d]
            }
        };
        for &d in &d_list {
            for &p in &ps {
                for &q in &qs {
                    for &sp in &sps {
                        for &sq in &sqs {
                            k.check_abort()?;
                            let constant = match constant_opt {
                                Some(true) => d == 0 && sd == 0,
                                Some(false) => false,
                                None => d == 0 && sd == 0,
                            };
                            let o = Orders { p, d, q, sp, sd, sq, s: if sp + sd + sq > 0 { s } else { 0 }, constant };
                            tried += 1;
                            if let Some(f) = fit_orders(&y, o) {
                                fits.push(f);
                            }
                        }
                    }
                }
            }
        }
    }
    if fits.is_empty() {
        k.message(who, "fail", &format!("None of the {} candidate models could be fitted to these data.", tried));
        return Ok(None);
    }
    // models with different differencing are not comparable by likelihood; with
    // several d candidates the user asked for that comparison, as Mathematica allows
    fits.sort_by(|a, b| a.criterion(&crit).total_cmp(&b.criterion(&crit)));
    // when choosing among several, drop models with a root at the unit circle
    // (unless that would leave none)
    if fits.len() > 1 && fits.iter().any(|f| !near_unit_root(&f.spec)) {
        fits.retain(|f| !near_unit_root(&f.spec));
    }
    let best = &fits[0];
    let cov = opg_cov(&y, best);
    let info = model_info(best, &y, &times, step, &family, s, cov.as_deref(), &fits, &crit, cl);
    Ok(Some(c("TimeSeriesModel", vec![info])))
}

fn order_expr(o: &Orders, family: &str, s: usize) -> Expr {
    let i = |n: usize| Expr::int(n as i64);
    match family {
        "AR" => Expr::list(vec![i(o.p)]),
        "MA" => Expr::list(vec![i(o.q)]),
        "ARMA" => Expr::list(vec![i(o.p), i(o.q)]),
        "ARIMA" => Expr::list(vec![i(o.p), i(o.d), i(o.q)]),
        "SARMA" => Expr::list(vec![Expr::list(vec![i(o.p), i(o.q)]), Expr::list(vec![i(o.sp), i(o.sq)]), i(s)]),
        _ => Expr::list(vec![Expr::list(vec![i(o.p), i(o.d), i(o.q)]), Expr::list(vec![i(o.sp), i(o.sd), i(o.sq)]), i(s)]),
    }
}

#[allow(clippy::too_many_arguments)] // the pieces of a fitted model, gathered once
fn model_info(best: &Fit, y: &[f64], times: &Option<Vec<D>>, step: Option<Step>, family: &str, s: usize, cov: Option<&[Vec<f64>]>, fits: &[Fit], crit: &str, cl: f64) -> Expr {
    let str = Expr::string;
    let o = best.o;
    let mut spec = best.spec.clone();
    if spec.s == 0 && (family == "SARIMA" || family == "SARMA") {
        spec.s = s;
    }
    // coefficient names and estimates (c first when there is a constant)
    let mut names = Vec::new();
    let mut est = Vec::new();
    if let Some(cc) = spec.c {
        names.push("c".to_string());
        est.push(cc);
    }
    for (pre, v) in [("a", &spec.ar), ("b", &spec.ma), ("\u{3b1}", &spec.sar), ("\u{3b2}", &spec.sma)] {
        for (j, x) in v.iter().enumerate() {
            names.push(format!("{}{}", pre, j + 1));
            est.push(*x);
        }
    }
    // standard errors: the natural parameters are [mu?, coefficients..., sigma2];
    // c = mu (1 - sum a)(1 - sum alpha) by the delta method
    let mut se = vec![f64::NAN; est.len()];
    let mut covm: Vec<Vec<f64>> = vec![];
    if let Some(cv) = cov {
        let kc = o.ncoef();
        let mut jac = vec![vec![0.0; cv.len()]; est.len()];
        let off = o.constant as usize;
        if o.constant {
            let sa: f64 = spec.ar.iter().sum();
            let ss: f64 = spec.sar.iter().sum();
            jac[0][0] = (1.0 - sa) * (1.0 - ss);
            for j in 0..o.p {
                jac[0][1 + j] = -best.mu * (1.0 - ss);
            }
            for j in 0..o.sp {
                jac[0][1 + o.p + o.q + j] = -best.mu * (1.0 - sa);
            }
        }
        for i in off..kc {
            jac[i][i] = 1.0;
        }
        covm = (0..est.len()).map(|i| (0..est.len()).map(|j| (0..cv.len()).map(|a| (0..cv.len()).map(|b| jac[i][a] * cv[a][b] * jac[j][b]).sum::<f64>()).sum()).collect()).collect();
        se = (0..est.len()).map(|i| covm[i][i].max(0.0).sqrt()).collect();
    }
    let dp = spec.diff_poly();
    let w = difference(y, &dp);
    let mu = spec.mu();
    let fl = Ssm::new(&spec.phi(), &spec.theta()).filter(&w.iter().map(|v| v - mu).collect::<Vec<_>>());
    let (resid, sresid) = match &fl {
        Some(f) => (f.v.clone(), f.v.iter().zip(&f.f).map(|(v, ff)| v / (spec.v * ff).sqrt()).collect()),
        None => (vec![], vec![]),
    };
    let mut cands: Vec<&Fit> = fits.iter().collect();
    cands.truncate(10);
    let data = match times {
        Some(t) => Expr::list(t.iter().zip(y).map(|(d, v)| Expr::list(vec![d.to_expr(), Expr::Real(*v)])).collect()),
        None => reals(y),
    };
    let mut pairs = vec![
        (str("Family"), str(family)),
        (str("Order"), order_expr(&o, family, s)),
        (str("Process"), spec_expr(&spec)),
        (str("Data"), data),
        (str("Values"), reals(y)),
        (str("ParameterNames"), Expr::list(names.iter().map(|n| str(n)).collect())),
        (str("BestFitParameters"), reals(&est)),
        (str("ParameterStandardErrors"), reals(&se)),
        (str("CovarianceMatrix"), Expr::list(covm.iter().map(|r| reals(r)).collect())),
        (str("ErrorVariance"), Expr::Real(spec.v)),
        (str("LogLikelihood"), Expr::Real(best.ll)),
        (str("AIC"), Expr::Real(best.aic())),
        (str("AICc"), Expr::Real(best.aicc())),
        (str("BIC"), Expr::Real(best.bic())),
        (str("FitResiduals"), reals(&resid)),
        (str("StandardizedResiduals"), reals(&sresid)),
        (str("SelectionCriterion"), str(crit)),
        (str("CandidateModels"), Expr::list(cands.iter().map(|f| Expr::list(vec![str(family), order_expr(&f.o, family, s)])).collect())),
        (str("CandidateModelSelectionValues"), Expr::list(cands.iter().map(|f| Expr::Real(f.criterion(crit))).collect())),
        (str("ConfidenceLevel"), Expr::Real(cl)),
    ];
    if let (Some(t), Some(st)) = (times, step) {
        pairs.push((str("LastDate"), t.last().unwrap().to_expr()));
        pairs.push((str("Step"), Expr::list(vec![Expr::int(st.n), str(st.unit)])));
    }
    make(pairs)
}

fn prop(info: &Expr, name: &str) -> Option<Expr> {
    super::fit::prop(info, name)
}

fn info_spec(info: &Expr) -> Option<Spec> {
    spec_of(&prop(info, "Process")?)
}

fn info_values(info: &Expr) -> Option<Vec<f64>> {
    nums(&prop(info, "Values")?)
}

fn info_step(info: &Expr) -> Option<(D, Step)> {
    let last = dates::date_of(&prop(info, "LastDate")?)?;
    let st = prop(info, "Step")?;
    let n = st.args().first()?.as_i64()?;
    let unit = match st.args().get(1)?.as_str()? {
        "Day" => "Day",
        _ => "Month",
    };
    Some((last, Step { n, unit }))
}

/// The time label of step h after the data (h >= 0): an index or a date.
fn time_label(info: &Expr, n: usize, h: usize) -> Expr {
    match info_step(info) {
        Some((last, st)) => dates::add(last, (st.n * h as i64) as f64, st.unit).map(|d| d.to_expr()).unwrap_or(Expr::int((n + h) as i64)),
        None => Expr::int((n + h) as i64),
    }
}

/// Which time index (1-based) a model is evaluated at: an integer or, for dated data, a date.
fn time_index(info: &Expr, t: &Expr, n: usize) -> Option<i64> {
    if let Some(i) = t.as_i64() {
        return Some(i);
    }
    let d = dates::date_of(t)?;
    let (last, st) = info_step(info)?;
    let steps = if st.unit == "Day" {
        let diff = day_number(&d) - day_number(&last);
        if diff % st.n != 0 {
            return None;
        }
        diff / st.n
    } else {
        let diff = (d.y * 12 + d.mo) - (last.y * 12 + last.mo);
        if diff % st.n != 0 {
            return None;
        }
        diff / st.n
    };
    Some(n as i64 + steps)
}

fn limits(info: &Expr, t: i64, cl: f64) -> Option<Expr> {
    let y = info_values(info)?;
    let n = y.len() as i64;
    if t >= 1 && t <= n {
        let v = Expr::Real(y[(t - 1) as usize]);
        return Some(Expr::list(vec![v.clone(), v]));
    }
    if t <= n || t - n > 100_000 {
        return None;
    }
    let f = forecast(&info_spec(info)?, &y, (t - n) as usize)?;
    let (m, v) = *f.last()?;
    let z = super::dist::norm_ppf(0.5 + cl / 2.0);
    Some(Expr::list(vec![Expr::Real(m - z * v.sqrt()), Expr::Real(m + z * v.sqrt())]))
}

/// model[t], model["property"], model["PredictionLimits"][t]
pub fn apply_model(info: &Expr, args: &[Expr]) -> R<Option<Expr>> {
    if args.len() != 1 {
        return Ok(None);
    }
    let a = &args[0];
    if a.is_list() {
        let mut out = Vec::new();
        for x in a.args() {
            match apply_model(info, std::slice::from_ref(x))? {
                Some(v) => out.push(v),
                None => return Ok(None),
            }
        }
        return Ok(Some(Expr::list(out)));
    }
    if let Some(name) = a.as_str() {
        return Ok(model_prop(info, name));
    }
    // a time: the data there, or a forecast
    let y = match info_values(info) {
        Some(y) => y,
        None => return Ok(None),
    };
    let t = match time_index(info, a, y.len()) {
        Some(t) => t,
        None => return Ok(None),
    };
    let n = y.len() as i64;
    if t >= 1 && t <= n {
        return Ok(Some(Expr::Real(y[(t - 1) as usize])));
    }
    if t < 1 || t - n > 100_000 {
        return Ok(None);
    }
    let spec = match info_spec(info) {
        Some(s) => s,
        None => return Ok(None),
    };
    Ok(forecast(&spec, &y, (t - n) as usize).and_then(|f| f.last().map(|x| Expr::Real(x.0))))
}

/// TimeSeriesPredictionLimits[info][t]
pub fn apply_limits(info: &Expr, args: &[Expr]) -> Option<Expr> {
    if args.len() != 1 {
        return None;
    }
    let cl = prop(info, "ConfidenceLevel").and_then(|v| crate::num::num_f64(&v)).unwrap_or(0.95);
    let n = info_values(info)?.len();
    if args[0].is_list() {
        return args[0].args().iter().map(|t| limits(info, time_index(info, t, n)?, cl)).collect::<Option<Vec<_>>>().map(Expr::list);
    }
    limits(info, time_index(info, &args[0], n)?, cl)
}

fn model_prop(info: &Expr, name: &str) -> Option<Expr> {
    let str = Expr::string;
    Some(match name {
        "BestFit" | "Process" => prop(info, "Process")?,
        "ModelFamily" => prop(info, "Family")?,
        "SBC" => prop(info, "BIC")?,
        "TemporalData" => prop(info, "Data")?,
        "ParameterTable" | "ParameterTableEntries" => {
            let names = prop(info, "ParameterNames")?;
            let est = nums(&prop(info, "BestFitParameters")?)?;
            let se = nums(&prop(info, "ParameterStandardErrors")?)?;
            let mut rows = Vec::new();
            for (i, nm) in names.args().iter().enumerate() {
                let z = est[i] / se[i];
                let p = super::dist::erfc(z.abs() / std::f64::consts::SQRT_2);
                rows.push(Expr::list(vec![nm.clone(), Expr::Real(est[i]), Expr::Real(se[i]), Expr::Real(z), Expr::Real(p)]));
            }
            if name == "ParameterTableEntries" {
                return Some(Expr::list(rows.into_iter().map(|r| Expr::list(r.args()[1..].to_vec())).collect()));
            }
            let mut all = vec![Expr::list(vec![str(""), str("Estimate"), str("Standard Error"), str("z-Statistic"), str("P-Value")])];
            all.extend(rows);
            c("TableForm", vec![Expr::list(all)])
        }
        "ParameterConfidenceIntervals" => {
            let est = nums(&prop(info, "BestFitParameters")?)?;
            let se = nums(&prop(info, "ParameterStandardErrors")?)?;
            let cl = crate::num::num_f64(&prop(info, "ConfidenceLevel")?)?;
            let z = super::dist::norm_ppf(0.5 + cl / 2.0);
            Expr::list(est.iter().zip(&se).map(|(e, s)| Expr::list(vec![Expr::Real(e - z * s), Expr::Real(e + z * s)])).collect())
        }
        "CandidateSelectionTable" => {
            let crit = prop(info, "SelectionCriterion")?;
            let mut rows = vec![Expr::list(vec![str(""), str("Candidate"), crit])];
            let cm = prop(info, "CandidateModels")?;
            let cv = prop(info, "CandidateModelSelectionValues")?;
            for (i, (m, v)) in cm.args().iter().zip(cv.args()).enumerate() {
                rows.push(Expr::list(vec![Expr::int(i as i64 + 1), m.clone(), v.clone()]));
            }
            c("TableForm", vec![Expr::list(rows)])
        }
        "ACFValues" | "PACFValues" => {
            let r = nums(&prop(info, "FitResiduals")?)?;
            if r.len() < 3 {
                return None;
            }
            let hmax = (10.0 * (r.len() as f64).log10()).round().max(1.0) as usize;
            let hmax = hmax.min(r.len() - 1);
            let a = acf(&r, hmax);
            if name == "ACFValues" {
                Expr::list(a.iter().enumerate().map(|(h, v)| Expr::list(vec![Expr::int(h as i64), Expr::Real(*v)])).collect())
            } else {
                Expr::list(pacf_from_acf(&a).iter().enumerate().map(|(h, v)| Expr::list(vec![Expr::int(h as i64 + 1), Expr::Real(*v)])).collect())
            }
        }
        "LjungBoxValues" => {
            // p-values of the Ljung-Box test on the residuals, for each lag
            let r = nums(&prop(info, "FitResiduals")?)?;
            if r.len() < 3 {
                return None;
            }
            let n = r.len() as f64;
            let hmax = ((10.0 * n.log10()).round() as usize).clamp(1, r.len() - 1);
            let a = acf(&r, hmax);
            let mut q = 0.0;
            let mut out = Vec::new();
            for h in 1..=hmax {
                q += a[h] * a[h] / (n - h as f64);
                let stat = n * (n + 2.0) * q;
                out.push(Expr::list(vec![Expr::int(h as i64), Expr::Real(super::dist::gamma_q(h as f64 / 2.0, stat / 2.0))]));
            }
            Expr::list(out)
        }
        "PredictionLimits" => c("TimeSeriesPredictionLimits", vec![info.clone()]),
        "Properties" => Expr::list(
            [
                "AIC", "AICc", "BIC", "BestFit", "BestFitParameters", "CandidateModels", "CandidateModelSelectionValues", "CandidateSelectionTable", "CovarianceMatrix", "ErrorVariance", "FitResiduals", "LjungBoxValues", "LogLikelihood", "ModelFamily", "Order", "ACFValues", "PACFValues", "ParameterConfidenceIntervals", "ParameterStandardErrors", "ParameterTable", "ParameterTableEntries", "PredictionLimits", "Process", "SBC", "SelectionCriterion", "StandardizedResiduals", "TemporalData",
            ]
            .iter()
            .map(|s| str(s))
            .collect(),
        ),
        "Values" | "Data" | "LastDate" | "Step" | "ParameterNames" | "ConfidenceLevel" => return None,
        _ => prop(info, name)?,
    })
}

pub fn summary(e: &Expr) -> Option<String> {
    let info = e.args().first()?;
    if e.has_head("TimeSeriesPredictionLimits") {
        return Some("TimeSeriesPredictionLimits[...]".to_string());
    }
    Some(format!("TimeSeriesModel[{}, {}]", prop(info, "Family")?.as_str()?, crate::format::standard(&prop(info, "Order")?)))
}

// ---------------------------------------------------------------------------
// TimeSeriesForecast, RandomFunction, correlation functions
// ---------------------------------------------------------------------------

/// {n} -> steps 1..n; {a, b} -> steps a..b (0 = the last data point)
fn horizon(e: &Expr) -> Option<(usize, usize)> {
    if !e.is_list() {
        return None;
    }
    match e.args() {
        [n] => Some((1, order(n).filter(|n| *n >= 1 && *n <= 100_000)?)),
        [a, b] => {
            let (a, b) = (order(a)?, order(b).filter(|n| *n <= 100_000)?);
            (a <= b).then_some((a, b))
        }
        _ => None,
    }
}

fn time_series_forecast(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    // TimeSeriesForecast[model, {n}] or TimeSeriesForecast[process, data, {n}]
    let (info, spec, y, hs) = if a.len() == 2 && a[0].has_head("TimeSeriesModel") && a[0].args().len() == 1 {
        let info = a[0].args()[0].clone();
        let (spec, y) = match (info_spec(&info), info_values(&info)) {
            (Some(s), Some(y)) => (s, y),
            _ => return Ok(None),
        };
        (Some(info), spec, y, &a[1])
    } else if a.len() == 3 {
        let spec = match spec_of(&a[0]) {
            Some(s) => s,
            None => return Ok(None),
        };
        let y = match series(k, &a[1])? {
            Some((y, None)) => y,
            _ => return Ok(None),
        };
        (None, spec, y, &a[2])
    } else {
        return Ok(None);
    };
    let (h0, h1) = match horizon(hs) {
        Some(h) => h,
        None => {
            k.message("TimeSeriesForecast", "hor", "The forecast steps should be {n} or {m, n}.");
            return Ok(None);
        }
    };
    if crate::builtins::too_many(k, "TimeSeriesForecast", &[(h1 - h0 + 1) as i64]) {
        return Ok(None);
    }
    let f = match forecast(&spec, &y, h1) {
        Some(f) => f,
        None => {
            k.message("TimeSeriesForecast", "proc", "The process is not stationary after differencing, or not invertible.");
            return Ok(None);
        }
    };
    let n = y.len();
    let mut out = Vec::new();
    for h in h0..=h1 {
        let v = if h == 0 { *y.last().unwrap() } else { f[h - 1].0 };
        let t = match &info {
            Some(i) => time_label(i, n, h),
            None => Expr::int((n + h) as i64),
        };
        out.push(Expr::list(vec![t, Expr::Real(v)]));
    }
    Ok(Some(Expr::list(out)))
}

fn normal(k: &mut Kernel) -> f64 {
    // Box-Muller from the kernel's generator, so SeedRandom repeats it
    let u1 = ((k.random_u64() >> 11) as f64 + 0.5) / (1u64 << 53) as f64;
    let u2 = ((k.random_u64() >> 11) as f64) / (1u64 << 53) as f64;
    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}

fn random_function(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() != 2 {
        return Ok(None);
    }
    let spec = match spec_of(&a[0]) {
        Some(s) => s,
        None => return Ok(None),
    };
    let (t0, t1) = match a[1].args() {
        [n] if a[1].is_list() => (1, n.as_i64().unwrap_or(-1)),
        [x, y] if a[1].is_list() => (x.as_i64().unwrap_or(0), y.as_i64().unwrap_or(-1)),
        _ => return Ok(None),
    };
    if t1 < t0 {
        return Ok(None);
    }
    let len = t1 - t0 + 1;
    if crate::builtins::too_many(k, "RandomFunction", &[len]) {
        return Ok(None);
    }
    let len = len as usize;
    let phi = spec.phi();
    let theta = spec.theta();
    let mu = spec.mu();
    // the stationary part, after a burn-in so it starts in its steady state
    let burn = 100 + 10 * (phi.len() + theta.len());
    let total = burn + len;
    let sd = spec.v.sqrt();
    let mut e = Vec::with_capacity(total);
    let mut w = Vec::with_capacity(total);
    for t in 0..total {
        e.push(sd * normal(k));
        let mut x = e[t];
        for (j, th) in theta.iter().enumerate() {
            if t > j {
                x += th * e[t - 1 - j];
            }
        }
        for (j, ph) in phi.iter().enumerate() {
            if t > j {
                x += ph * (w[t - 1 - j] - mu);
            }
        }
        w.push(x + mu);
        if !w[t].is_finite() || w[t].abs() > 1e300 {
            k.message("RandomFunction", "proc", "The process grows without bound.");
            return Ok(None);
        }
    }
    let w = &w[burn..];
    // integrate, starting from zeros
    let dp = spec.diff_poly();
    let deg = dp.len() - 1;
    let mut y: Vec<f64> = Vec::with_capacity(len);
    for (t, wt) in w.iter().enumerate() {
        let mut v = *wt;
        for j in 1..=deg {
            if t >= j {
                v -= dp[j] * y[t - j];
            }
        }
        y.push(v);
    }
    Ok(Some(reals(&y)))
}

/// CorrelationFunction[data or process, h | {hmax} | {hmin, hmax}]
fn correlation(k: &mut Kernel, e: &Expr, partial: bool) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() != 2 {
        return Ok(None);
    }
    let (lo, hi, single) = match &a[1] {
        x if x.as_i64().is_some() => {
            let h = match order(x) {
                Some(h) => h,
                None => return Ok(None),
            };
            (h, h, true)
        }
        x if x.is_list() && x.args().len() == 1 => (if partial { 1 } else { 0 }, order(&x.args()[0]).unwrap_or(usize::MAX), false),
        x if x.is_list() && x.args().len() == 2 => (order(&x.args()[0]).unwrap_or(usize::MAX), order(&x.args()[1]).unwrap_or(usize::MAX), false),
        _ => return Ok(None),
    };
    if hi == usize::MAX || lo > hi || (partial && lo == 0) || hi > 100_000 {
        return Ok(None);
    }
    let rho: Vec<f64> = if let Some(s) = spec_of(&a[0]) {
        if s.differenced() {
            k.message(if partial { "PartialCorrelationFunction" } else { "CorrelationFunction" }, "nonst", "The process is not stationary.");
            return Ok(None);
        }
        match process_acov(&s, hi) {
            Some(g) => g.iter().map(|x| x / g[0]).collect(),
            None => return Ok(None),
        }
    } else {
        match series(k, &a[0])? {
            Some((y, _)) if y.len() >= 2 => {
                if hi >= y.len() {
                    return Ok(None);
                }
                acf(&y, hi)
            }
            _ => return Ok(None),
        }
    };
    let vals: Vec<f64> = if partial {
        let p = pacf_from_acf(&rho);
        (lo..=hi).map(|h| p[h - 1]).collect()
    } else {
        (lo..=hi).map(|h| rho[h]).collect()
    };
    // a process's values are exact in principle: rounding noise is zero
    let vals: Vec<f64> = if spec_of(&a[0]).is_some() { vals.into_iter().map(|v| if v.abs() < 1e-12 { 0.0 } else { v }).collect() } else { vals };
    if single {
        return Ok(Some(Expr::Real(vals[0])));
    }
    Ok(Some(reals(&vals)))
}

/// Sample autocorrelations for the Ljung-Box and Box-Pierce tests.
pub fn ljung_box(y: &[f64], h: usize) -> (f64, f64) {
    let n = y.len() as f64;
    let r = acf(y, h);
    let lb = n * (n + 2.0) * (1..=h).map(|k| r[k] * r[k] / (n - k as f64)).sum::<f64>();
    let bp = n * (1..=h).map(|k| r[k] * r[k]).sum::<f64>();
    (lb, bp)
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    if !NAMES.contains(&name) {
        return None;
    }
    Some(match name {
        "TimeSeriesModelFit" => time_series_model_fit(k, e),
        "TimeSeriesForecast" => time_series_forecast(k, e),
        "RandomFunction" => random_function(k, e),
        "CorrelationFunction" => correlation(k, e, false),
        "PartialCorrelationFunction" => correlation(k, e, true),
        // processes evaluate to themselves (normalized when the coefficients are numbers)
        _ => return None,
    })
}
