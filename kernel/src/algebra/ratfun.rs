//! Rational functions: a numerator polynomial over a product of
//! denominator factors. Keeping the denominator as a product (rather than
//! multiplying it out) gives Together results like (2 x)/((-1 + x) (1 + x)).

use super::poly::{self, Poly};
use crate::expr::Expr;
use crate::num;

#[derive(Clone, Debug)]
pub struct RatFun {
    pub num: Poly,
    /// normalised (primitive, positive leading coefficient), non-constant
    pub den: Vec<(Poly, u32)>,
}

#[derive(Debug)]
pub struct DivZero;

impl RatFun {
    pub fn poly(p: Poly) -> RatFun {
        RatFun { num: p, den: vec![] }
    }

    fn den_product(&self, n: usize) -> Poly {
        let mut d = Poly::one(n);
        for (f, e) in &self.den {
            d = d.mul(&f.pow(*e));
        }
        d
    }

    pub fn mul(&self, o: &RatFun) -> RatFun {
        let mut den = self.den.clone();
        for (f, e) in &o.den {
            match den.iter_mut().find(|(g, _)| g == f) {
                Some((_, x)) => *x += e,
                None => den.push((f.clone(), *e)),
            }
        }
        let mut r = RatFun { num: self.num.mul(&o.num), den };
        r.cancel();
        r
    }

    pub fn inv(&self) -> Result<RatFun, DivZero> {
        let n = self.num.n;
        if self.num.is_zero() {
            return Err(DivZero);
        }
        let (c, p) = self.num.primitive();
        let num = self.den_product(n).scale(&num::div(&Expr::int(1), &c));
        let den = if p.is_const() { vec![] } else { vec![(p, 1)] };
        let mut r = RatFun { num, den };
        r.cancel();
        Ok(r)
    }

    pub fn pow(&self, k: u32) -> RatFun {
        RatFun { num: self.num.pow(k), den: self.den.iter().map(|(f, e)| (f.clone(), e * k)).collect() }
    }

    pub fn add(&self, o: &RatFun) -> RatFun {
        let n = self.num.n;
        if self.den.is_empty() && o.den.is_empty() {
            return RatFun::poly(self.num.add(&o.num));
        }
        // a coprime basis for all denominator factors
        let mut basis: Vec<Poly> = Vec::new();
        for (f, _) in self.den.iter().chain(o.den.iter()) {
            insert_coprime(&mut basis, f.clone());
        }
        let (ca, ea) = express(&self.den, &basis);
        let (cb, eb) = express(&o.den, &basis);
        let lcm: Vec<u32> = ea.iter().zip(&eb).map(|(a, b)| *a.max(b)).collect();
        let mut fa = Poly::one(n).scale(&num::div(&Expr::int(1), &ca));
        let mut fb = Poly::one(n).scale(&num::div(&Expr::int(1), &cb));
        for (i, q) in basis.iter().enumerate() {
            if lcm[i] > ea[i] {
                fa = fa.mul(&q.pow(lcm[i] - ea[i]));
            }
            if lcm[i] > eb[i] {
                fb = fb.mul(&q.pow(lcm[i] - eb[i]));
            }
        }
        let num = self.num.mul(&fa).add(&o.num.mul(&fb));
        let den = basis.into_iter().zip(lcm).filter(|(_, e)| *e > 0).collect();
        let mut r = RatFun { num, den };
        r.cancel();
        r
    }

    /// Remove common factors between numerator and denominator.
    pub fn cancel(&mut self) {
        let n = self.num.n;
        if self.num.is_zero() {
            self.den.clear();
            return;
        }
        let mut changed = true;
        while changed {
            changed = false;
            let mut i = 0;
            while i < self.den.len() {
                let (f, e) = self.den[i].clone();
                if let Some(q) = self.num.div_exact(&f) {
                    self.num = q;
                    if e == 1 {
                        self.den.remove(i);
                    } else {
                        self.den[i].1 -= 1;
                    }
                    changed = true;
                    continue;
                }
                let g = poly::gcd(&self.num, &f);
                if !g.is_const() {
                    // split f into g and f/g, then cancel g
                    let rest = f.div_exact(&g).unwrap();
                    let (c, rest) = rest.primitive();
                    // f^e = c^e g^e rest^e; the constant moves to the numerator
                    self.num = self.num.scale(&num::div(&Expr::int(1), &pow_num(&c, e)));
                    self.den[i] = (g, e);
                    if !rest.is_const() {
                        self.den.push((rest, e));
                    }
                    changed = true;
                    continue;
                }
                i += 1;
            }
        }
        let _ = n;
    }
}

fn pow_num(c: &Expr, e: u32) -> Expr {
    let mut r = Expr::int(1);
    for _ in 0..e {
        r = num::mul(&r, c);
    }
    r
}

/// Add p to a list of pairwise coprime polynomials, splitting as needed.
fn insert_coprime(basis: &mut Vec<Poly>, p: Poly) {
    let mut p = p.normalize();
    if p.is_const() {
        return;
    }
    let mut i = 0;
    while i < basis.len() {
        if basis[i] == p {
            return;
        }
        let g = poly::gcd(&basis[i], &p);
        if g.is_const() {
            i += 1;
            continue;
        }
        let b = basis.remove(i);
        let brest = b.div_exact(&g).unwrap();
        let prest = p.div_exact(&g).unwrap();
        insert_coprime(basis, g);
        insert_coprime(basis, brest);
        p = prest.normalize();
        if p.is_const() {
            return;
        }
        i = 0;
    }
    basis.push(p);
}

/// Write a product of factors over a coprime basis: (constant, exponents).
fn express(den: &[(Poly, u32)], basis: &[Poly]) -> (Expr, Vec<u32>) {
    let mut c = Expr::int(1);
    let mut ex = vec![0u32; basis.len()];
    for (f, e) in den {
        let mut f = f.clone();
        for (i, q) in basis.iter().enumerate() {
            while !f.is_const() {
                match f.div_exact(q) {
                    Some(r) => {
                        f = r;
                        ex[i] += e;
                    }
                    None => break,
                }
            }
        }
        c = num::mul(&c, &pow_num(&f.const_val(), *e));
    }
    (c, ex)
}

// ---------------------------------------------------------------------------
// Expressions
// ---------------------------------------------------------------------------

/// Rational function of an expression in the given variables (rational mode).
pub fn to_ratfun(e: &Expr, vars: &[Expr]) -> Result<RatFun, DivZero> {
    let n = vars.len();
    if e.is_numeric_atom() {
        return Ok(RatFun::poly(Poly::constant(n, e.clone())));
    }
    if let Some(i) = vars.iter().position(|v| v == e) {
        return Ok(RatFun::poly(Poly::var(n, i)));
    }
    if e.has_head("Plus") {
        let mut r = RatFun::poly(Poly::zero(n));
        for a in e.args() {
            r = r.add(&to_ratfun(a, vars)?);
        }
        return Ok(r);
    }
    if e.has_head("Times") {
        let mut r = RatFun::poly(Poly::one(n));
        for a in e.args() {
            r = r.mul(&to_ratfun(a, vars)?);
        }
        return Ok(r);
    }
    if e.has_head("Power") && e.args().len() == 2 {
        if let Some(k) = e.args()[1].as_i64() {
            let b = to_ratfun(&e.args()[0], vars)?;
            return Ok(if k >= 0 { b.pow(k as u32) } else { b.inv()?.pow((-k) as u32) });
        }
    }
    // not reachable when vars came from collect_vars
    Ok(RatFun::poly(Poly::zero(n)))
}

/// Unevaluated expression c N / (D1^e1 D2^e2 ...).
pub fn from_ratfun(r: &RatFun, vars: &[Expr]) -> Expr {
    let (c, p) = r.num.primitive();
    if r.num.is_zero() {
        return Expr::int(0);
    }
    let mut f = vec![c, poly::from_poly(&p, vars)];
    for (d, e) in &r.den {
        f.push(Expr::call("Power", vec![poly::from_poly(d, vars), Expr::int(-(*e as i64))]));
    }
    Expr::call("Times", f)
}

/// Numerator and denominator (as one polynomial) of an expression.
pub fn num_den(e: &Expr) -> Result<(Vec<Expr>, Poly, Poly), DivZero> {
    let vars = poly::vars_of(&[e], true);
    let r = to_ratfun(e, &vars)?;
    let n = vars.len();
    let mut d = Poly::one(n);
    for (f, k) in &r.den {
        d = d.mul(&f.pow(*k));
    }
    Ok((vars, r.num, d))
}
