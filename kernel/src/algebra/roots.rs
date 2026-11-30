//! Numerical roots of polynomials (Aberth-Ehrlich iteration in complex
//! machine arithmetic), and conversion of complex values to expressions.

use crate::expr::Expr;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C {
    pub re: f64,
    pub im: f64,
}

impl C {
    pub fn new(re: f64, im: f64) -> C {
        C { re, im }
    }
    fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
    fn sub(self, o: C) -> C {
        C::new(self.re - o.re, self.im - o.im)
    }
    fn mul(self, o: C) -> C {
        C::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
    fn div(self, o: C) -> C {
        let d = o.re * o.re + o.im * o.im;
        C::new((self.re * o.re + self.im * o.im) / d, (self.im * o.re - self.re * o.im) / d)
    }
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
}

/// Value and derivative of the polynomial (coefficients lowest first) at z.
fn eval(c: &[f64], z: C) -> (C, C) {
    let mut p = C::new(0.0, 0.0);
    let mut dp = C::new(0.0, 0.0);
    for &a in c.iter().rev() {
        dp = dp.mul(z).add(p);
        p = p.mul(z).add(C::new(a, 0.0));
    }
    (p, dp)
}

/// All complex roots, sorted: real roots ascending, then the others by
/// real part and imaginary part. Repeated roots appear repeatedly.
pub fn poly_roots(coeffs: &[f64]) -> Vec<C> {
    let mut c: Vec<f64> = coeffs.to_vec();
    while c.last() == Some(&0.0) {
        c.pop();
    }
    let mut out = Vec::new();
    // zero roots
    let z = c.iter().take_while(|&&x| x == 0.0).count();
    for _ in 0..z {
        out.push(C::new(0.0, 0.0));
    }
    let c: Vec<f64> = c[z..].to_vec();
    let n = c.len().saturating_sub(1);
    if n >= 1 {
        let lead = c[n];
        let radius = 1.0 + c[..n].iter().map(|a| (a / lead).abs()).fold(0.0, f64::max);
        let mut zs: Vec<C> = (0..n)
            .map(|k| {
                let a = 2.0 * std::f64::consts::PI * k as f64 / n as f64 + 0.4;
                C::new(radius * 0.5 * a.cos(), radius * 0.5 * a.sin())
            })
            .collect();
        for _ in 0..2000 {
            let mut worst = 0.0f64;
            for i in 0..n {
                let (p, dp) = eval(&c, zs[i]);
                if p.abs() == 0.0 {
                    continue;
                }
                let ratio = p.div(dp);
                let mut s = C::new(0.0, 0.0);
                for j in 0..n {
                    if j != i {
                        s = s.add(C::new(1.0, 0.0).div(zs[i].sub(zs[j])));
                    }
                }
                let w = ratio.div(C::new(1.0, 0.0).sub(ratio.mul(s)));
                if w.re.is_finite() && w.im.is_finite() {
                    zs[i] = zs[i].sub(w);
                    worst = worst.max(w.abs() / zs[i].abs().max(1e-300));
                }
            }
            if worst < 1e-15 {
                break;
            }
        }
        // a few Newton steps to polish
        for z in zs.iter_mut() {
            for _ in 0..3 {
                let (p, dp) = eval(&c, *z);
                if dp.abs() == 0.0 {
                    break;
                }
                let nz = z.sub(p.div(dp));
                if nz.re.is_finite() && nz.im.is_finite() {
                    *z = nz;
                }
            }
        }
        out.extend(zs);
    }
    for z in out.iter_mut() {
        let scale = z.abs().max(1.0);
        if z.im.abs() < 1e-10 * scale {
            z.im = 0.0;
        }
        if z.re.abs() < 1e-14 * scale {
            z.re = 0.0;
        }
    }
    out.sort_by(|a, b| {
        let ra = a.im != 0.0;
        let rb = b.im != 0.0;
        ra.cmp(&rb)
            .then(a.re.partial_cmp(&b.re).unwrap_or(std::cmp::Ordering::Equal))
            .then(a.im.partial_cmp(&b.im).unwrap_or(std::cmp::Ordering::Equal))
    });
    out
}

/// A complex value as a Lemma expression (re + im I).
pub fn to_expr(z: C) -> Expr {
    if z.im == 0.0 {
        return Expr::Real(z.re);
    }
    let im = Expr::call("Times", vec![Expr::Real(z.im), Expr::sym("I")]);
    if z.re == 0.0 {
        im
    } else {
        Expr::call("Plus", vec![Expr::Real(z.re), im])
    }
}
