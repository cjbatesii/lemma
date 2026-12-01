//! InterpolatingFunction: the result of NDSolve (and Interpolation). The
//! data are sample points with values and derivatives; between them the
//! function is the cubic Hermite interpolant, which matches both.
//!
//! InterpolatingFunction[{{a, b}}, {t1, t2, ...}, {y1, y2, ...}, {y1', y2', ...}]

use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::num;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug)]
pub struct Data {
    pub lo: f64,
    pub hi: f64,
    pub t: Vec<f64>,
    pub y: Vec<f64>,
    pub d: Vec<f64>,
    /// second derivatives, when known: quintic Hermite instead of cubic
    pub dd: Option<Vec<f64>>,
}

// quintic Hermite basis on [0, 1] (coefficients of s^0..s^5) for
// y0, h y0', h^2 y0'', h^2 y1'', h y1', y1
const Q: [[f64; 6]; 6] = [
    [1.0, 0.0, 0.0, -10.0, 15.0, -6.0],
    [0.0, 1.0, 0.0, -6.0, 8.0, -3.0],
    [0.0, 0.0, 0.5, -1.5, 1.5, -0.5],
    [0.0, 0.0, 0.0, 0.5, -1.0, 0.5],
    [0.0, 0.0, 0.0, -4.0, 7.0, -3.0],
    [0.0, 0.0, 0.0, 10.0, -15.0, 6.0],
];

impl Data {
    fn interval(&self, x: f64) -> usize {
        let n = self.t.len();
        if n < 2 {
            return 0;
        }
        let i = self.t.partition_point(|&v| v <= x);
        i.saturating_sub(1).min(n - 2)
    }

    /// k-th derivative at x (k = 0, 1, 2).
    pub fn eval(&self, x: f64, k: usize) -> f64 {
        let n = self.t.len();
        if n == 0 {
            return f64::NAN;
        }
        if n == 1 {
            return if k == 0 { self.y[0] } else if k == 1 { self.d[0] } else { 0.0 };
        }
        let i = self.interval(x);
        let (t0, t1) = (self.t[i], self.t[i + 1]);
        let h = t1 - t0;
        if h == 0.0 {
            return self.y[i];
        }
        let s = (x - t0) / h;
        if let Some(dd) = &self.dd {
            let w = [self.y[i], self.d[i] * h, dd[i] * h * h, dd[i + 1] * h * h, self.d[i + 1] * h, self.y[i + 1]];
            let mut p = [0.0f64; 6];
            for (wi, row) in w.iter().zip(Q.iter()) {
                for j in 0..6 {
                    p[j] += wi * row[j];
                }
            }
            // k-th derivative of the polynomial in s, divided by h^k
            let mut v = 0.0;
            for j in (k..6).rev() {
                let mut f = 1.0;
                for m in 0..k {
                    f *= (j - m) as f64;
                }
                v = v * s + p[j] * f;
            }
            return v / h.powi(k as i32);
        }
        let (y0, y1, d0, d1) = (self.y[i], self.y[i + 1], self.d[i] * h, self.d[i + 1] * h);
        match k {
            0 => {
                let (s2, s3) = (s * s, s * s * s);
                (2.0 * s3 - 3.0 * s2 + 1.0) * y0 + (s3 - 2.0 * s2 + s) * d0 + (-2.0 * s3 + 3.0 * s2) * y1 + (s3 - s2) * d1
            }
            1 => ((6.0 * s * s - 6.0 * s) * y0 + (3.0 * s * s - 4.0 * s + 1.0) * d0 + (-6.0 * s * s + 6.0 * s) * y1 + (3.0 * s * s - 2.0 * s) * d1) / h,
            2 => ((12.0 * s - 6.0) * y0 + (6.0 * s - 4.0) * d0 + (-12.0 * s + 6.0) * y1 + (6.0 * s - 2.0) * d1) / (h * h),
            3 => (12.0 * y0 + 6.0 * d0 - 12.0 * y1 + 6.0 * d1) / (h * h * h),
            _ => 0.0,
        }
    }

    pub fn inside(&self, x: f64) -> bool {
        let tol = 1e-10 * (self.hi - self.lo).abs().max(1e-300);
        x >= self.lo - tol && x <= self.hi + tol
    }
}

fn reals(e: &Expr) -> Option<Vec<f64>> {
    e.args().iter().map(num::num_f64).collect()
}

thread_local! {
    // parsed data of recently used functions; holding the expression keeps
    // its address from being reused while it is a key
    static CACHE: RefCell<Vec<(Expr, Rc<Data>)>> = RefCell::new(Vec::new());
}

fn same(a: &Expr, b: &Expr) -> bool {
    match (a, b) {
        (Expr::Fn(x), Expr::Fn(y)) => Rc::ptr_eq(x, y),
        _ => false,
    }
}

/// The data of an InterpolatingFunction[...] expression.
pub fn data(e: &Expr) -> Option<Rc<Data>> {
    if !e.has_head("InterpolatingFunction") || !(e.args().len() == 4 || e.args().len() == 5) {
        return None;
    }
    if let Some(d) = CACHE.with(|c| c.borrow().iter().find(|(k, _)| same(k, e)).map(|(_, d)| d.clone())) {
        return Some(d);
    }
    let a = e.args();
    let dom = a[0].args().first()?;
    let lo = num::num_f64(dom.args().first()?)?;
    let hi = num::num_f64(dom.args().get(1)?)?;
    let (t, y, d) = (reals(&a[1])?, reals(&a[2])?, reals(&a[3])?);
    if t.len() != y.len() || t.len() != d.len() || t.is_empty() {
        return None;
    }
    let dd = match a.get(4) {
        Some(v) => {
            let v = reals(v)?;
            if v.len() != t.len() {
                return None;
            }
            Some(v)
        }
        None => None,
    };
    let data = Rc::new(Data { lo, hi, t, y, d, dd });
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= 16 {
            c.remove(0);
        }
        c.push((e.clone(), data.clone()));
    });
    Some(data)
}

pub fn make(lo: f64, hi: f64, t: &[f64], y: &[f64], d: &[f64], dd: Option<&[f64]>) -> Expr {
    let list = |v: &[f64]| Expr::list(v.iter().map(|&x| Expr::Real(x)).collect());
    let mut args = vec![Expr::list(vec![Expr::list(vec![Expr::Real(lo), Expr::Real(hi)])]), list(t), list(y), list(d)];
    if let Some(dd) = dd {
        args.push(list(dd));
    }
    Expr::call("InterpolatingFunction", args)
}

/// Second derivatives from first derivatives at uneven points (three-point
/// differences), for functions whose second derivative is not computed.
pub fn slopes(t: &[f64], d: &[f64]) -> Vec<f64> {
    let n = t.len();
    let mut out = vec![0.0; n];
    if n < 2 {
        return out;
    }
    for i in 0..n {
        out[i] = if i == 0 {
            (d[1] - d[0]) / (t[1] - t[0])
        } else if i == n - 1 {
            (d[n - 1] - d[n - 2]) / (t[n - 1] - t[n - 2])
        } else {
            let (h0, h1) = (t[i] - t[i - 1], t[i + 1] - t[i]);
            if h0 == 0.0 || h1 == 0.0 {
                0.0
            } else {
                let (s0, s1) = ((d[i] - d[i - 1]) / h0, (d[i + 1] - d[i]) / h1);
                (s0 * h1 + s1 * h0) / (h0 + h1)
            }
        };
    }
    out
}

/// head[args] where head is InterpolatingFunction[...] or Derivative[k][InterpolatingFunction[...]].
pub fn apply(k: &mut Kernel, head: &Expr, args: &[Expr]) -> R<Option<Expr>> {
    let (order, f) = if head.has_head("InterpolatingFunction") {
        (0usize, head)
    } else if let Expr::Fn(n) = head {
        if n.head.has_head("Derivative") && n.args.len() == 1 && n.args[0].has_head("InterpolatingFunction") {
            match n.head.args().first().and_then(|x| x.as_i64()) {
                Some(o) if o >= 0 && n.head.args().len() == 1 => (o as usize, &n.args[0]),
                _ => return Ok(None),
            }
        } else {
            return Ok(None);
        }
    } else {
        return Ok(None);
    };
    if args.len() != 1 {
        return Ok(None);
    }
    let d = match data(f) {
        Some(d) => d,
        None => return Ok(None),
    };
    let at = |k: &mut Kernel, x: &Expr| -> R<Option<Expr>> {
        let v = match x {
            Expr::Int(_) | Expr::Rat(_) | Expr::Real(_) => num::num_f64(x),
            _ if crate::builtins::arith::numeric_q(k, x) => crate::builtins::arith::nvalue(k, x)?,
            _ => None,
        };
        let v = match v {
            Some(v) => v,
            None => return Ok(None),
        };
        if !d.inside(v) {
            k.message("InterpolatingFunction", "dmval", &format!("Input value {{{}}} lies outside the range of data in the interpolating function. Extrapolation will be used.", crate::format::standard(&Expr::Real(v))));
        }
        Ok(Some(Expr::Real(d.eval(v, order))))
    };
    if args[0].is_list() {
        let mut out = Vec::new();
        for x in args[0].args() {
            match at(k, x)? {
                Some(v) => out.push(v),
                None => return Ok(None),
            }
        }
        return Ok(Some(Expr::list(out)));
    }
    at(k, &args[0])
}


/// Interpolation[{{x1, y1}, {x2, y2}, ...}] or Interpolation[{y1, y2, ...}]
pub fn interpolation(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() != 1 || !a[0].is_list() || a[0].args().len() < 2 {
        return Ok(None);
    }
    let mut pts: Vec<(f64, f64)> = Vec::new();
    for (i, p) in a[0].args().iter().enumerate() {
        if p.is_list() && p.args().len() == 2 {
            match (crate::builtins::arith::nvalue(k, &p.args()[0])?, crate::builtins::arith::nvalue(k, &p.args()[1])?) {
                (Some(x), Some(y)) => pts.push((x, y)),
                _ => return Ok(None),
            }
        } else {
            match crate::builtins::arith::nvalue(k, p)? {
                Some(y) => pts.push(((i + 1) as f64, y)),
                None => return Ok(None),
            }
        }
    }
    pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    pts.dedup_by(|a, b| a.0 == b.0);
    let n = pts.len();
    if n < 2 {
        return Ok(None);
    }
    let t: Vec<f64> = pts.iter().map(|p| p.0).collect();
    let y: Vec<f64> = pts.iter().map(|p| p.1).collect();
    // slopes from neighbouring points (three-point differences)
    let mut d = vec![0.0; n];
    for i in 0..n {
        d[i] = if i == 0 {
            (y[1] - y[0]) / (t[1] - t[0])
        } else if i == n - 1 {
            (y[n - 1] - y[n - 2]) / (t[n - 1] - t[n - 2])
        } else {
            let (h0, h1) = (t[i] - t[i - 1], t[i + 1] - t[i]);
            let (s0, s1) = ((y[i] - y[i - 1]) / h0, (y[i + 1] - y[i]) / h1);
            (s0 * h1 + s1 * h0) / (h0 + h1)
        };
    }
    Ok(Some(make(t[0], t[n - 1], &t, &y, &d, None)))
}
