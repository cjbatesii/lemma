//! Dormand–Prince 5(4): an adaptive Runge–Kutta method with error control.
//! Each accepted step records the state and its derivative, which is what
//! the Hermite interpolant of an InterpolatingFunction needs.

use crate::eval::{Kernel, R};

pub type Rhs<'a> = dyn FnMut(&mut Kernel, f64, &[f64], &mut [f64]) -> R<()> + 'a;

pub struct Path {
    pub t: Vec<f64>,
    pub y: Vec<Vec<f64>>,
    pub f: Vec<Vec<f64>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stop {
    Done,
    /// too many steps; integration ended at this point
    MaxSteps(f64),
    /// the step size went to zero (a singularity, or a stiff system)
    Tiny(f64),
}

const C: [f64; 7] = [0.0, 1.0 / 5.0, 3.0 / 10.0, 4.0 / 5.0, 8.0 / 9.0, 1.0, 1.0];
const A: [[f64; 6]; 7] = [
    [0.0; 6],
    [1.0 / 5.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [3.0 / 40.0, 9.0 / 40.0, 0.0, 0.0, 0.0, 0.0],
    [44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0, 0.0, 0.0, 0.0],
    [19372.0 / 6561.0, -25360.0 / 2187.0, 64448.0 / 6561.0, -212.0 / 729.0, 0.0, 0.0],
    [9017.0 / 3168.0, -355.0 / 33.0, 46732.0 / 5247.0, 49.0 / 176.0, -5103.0 / 18656.0, 0.0],
    [35.0 / 384.0, 0.0, 500.0 / 1113.0, 125.0 / 192.0, -2187.0 / 6784.0, 11.0 / 84.0],
];
// 5th order weights are the last row of A; the error weights are the
// difference to the embedded 4th order solution
const E: [f64; 7] = [71.0 / 57600.0, 0.0, -71.0 / 16695.0, 71.0 / 1920.0, -17253.0 / 339200.0, 22.0 / 525.0, -1.0 / 40.0];

fn finite(v: &[f64]) -> bool {
    v.iter().all(|x| x.is_finite())
}

/// Integrate y' = f(t, y) from t0 to t1 (either direction).
#[allow(clippy::too_many_arguments)] // the integrator's settings, as NDSolve passes them
pub fn integrate(k: &mut Kernel, f: &mut Rhs, t0: f64, y0: &[f64], t1: f64, rtol: f64, atol: f64, max_steps: usize) -> R<(Path, Stop)> {
    let n = y0.len();
    let dir = if t1 >= t0 { 1.0 } else { -1.0 };
    let mut t = t0;
    let mut y = y0.to_vec();
    let mut f0 = vec![0.0; n];
    f(k, t, &y, &mut f0)?;
    let mut path = Path { t: vec![t], y: vec![y.clone()], f: vec![f0.clone()] };
    if t0 == t1 {
        return Ok((path, Stop::Done));
    }
    if !finite(&f0) {
        return Ok((path, Stop::Tiny(t)));
    }
    let span = (t1 - t0).abs();
    // starting step (Hairer, Norsett & Wanner, II.4): from the sizes of y and
    // y', refined by the change of y' over a trial Euler step
    let norm = |v: &[f64], y: &[f64]| -> f64 {
        (v.iter().zip(y).map(|(a, b)| (a / (atol + rtol * b.abs())).powi(2)).sum::<f64>() / n.max(1) as f64).sqrt()
    };
    let d0 = norm(&y, &y);
    let d1 = norm(&f0, &y);
    let h0 = if d0 < 1e-5 || d1 < 1e-5 { 1e-6 } else { 0.01 * d0 / d1 };
    let h0 = h0.min(span);
    let y1: Vec<f64> = (0..n).map(|i| y[i] + dir * h0 * f0[i]).collect();
    let mut f1 = vec![0.0; n];
    f(k, t + dir * h0, &y1, &mut f1)?;
    let df: Vec<f64> = (0..n).map(|i| f1[i] - f0[i]).collect();
    let d2 = norm(&df, &y) / h0;
    let h1 = if d1.max(d2) <= 1e-15 { (h0 * 1e-3).max(1e-6) } else { (0.01 / d1.max(d2)).powf(0.2) };
    let mut h = if d2.is_finite() { (100.0 * h0).min(h1) } else { h0 };
    h = h.clamp(span * 1e-12, span * 0.1);
    let mut kk = vec![vec![0.0; n]; 7];
    let mut tmp = vec![0.0; n];
    let mut steps = 0;
    let mut rejected = 0;
    while (t1 - t) * dir > 0.0 {
        k.check_abort()?;
        if steps >= max_steps {
            return Ok((path, Stop::MaxSteps(t)));
        }
        if (t + dir * h - t1) * dir > 0.0 || (t1 - (t + dir * h)) * dir < 1e-12 * span {
            h = (t1 - t).abs();
        }
        if h <= 1e-13 * t.abs().max(span) {
            return Ok((path, Stop::Tiny(t)));
        }
        kk[0].copy_from_slice(&f0);
        let mut bad = false;
        for s in 1..7 {
            for i in 0..n {
                let mut acc = y[i];
                for j in 0..s {
                    acc += dir * h * A[s][j] * kk[j][i];
                }
                tmp[i] = acc;
            }
            let (head, tail) = kk.split_at_mut(s);
            let _ = head;
            f(k, t + dir * h * C[s], &tmp, &mut tail[0])?;
            if !finite(&tail[0]) {
                bad = true;
                break;
            }
        }
        if bad {
            h *= 0.25;
            rejected += 1;
            continue;
        }
        // the 5th order solution is tmp after the last stage (FSAL)
        let ynew = tmp.clone();
        let mut err = 0.0;
        for i in 0..n {
            let mut e = 0.0;
            for s in 0..7 {
                e += E[s] * kk[s][i];
            }
            let e = dir * h * e;
            let sc = atol + rtol * y[i].abs().max(ynew[i].abs());
            err += (e / sc).powi(2);
        }
        let err = (err / n.max(1) as f64).sqrt();
        if err <= 1.0 {
            t += dir * h;
            y = ynew;
            f0 = kk[6].clone();
            path.t.push(t);
            path.y.push(y.clone());
            path.f.push(f0.clone());
            steps += 1;
            let fac = if err == 0.0 { 5.0 } else { (0.9 * err.powf(-0.2)).clamp(0.2, 5.0) };
            h *= fac;
        } else {
            rejected += 1;
            h *= (0.9 * err.powf(-0.2)).clamp(0.1, 0.9);
        }
        if rejected > 50 * (steps + 10) {
            return Ok((path, Stop::Tiny(t)));
        }
    }
    Ok((path, Stop::Done))
}
