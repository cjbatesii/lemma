//! Exact and machine-number arithmetic used by the kernel.
//!
//! Integers are `IBig`, rationals `RBig` (always kept in lowest terms and
//! never with denominator 1), machine reals `f64`. Any operation that mixes
//! in a real produces a real; otherwise the result stays exact.

use crate::expr::Expr;
use dashu::base::{Abs, Gcd, Signed};
pub use dashu::integer::{IBig, UBig};
pub use dashu::rational::RBig;
use std::cmp::Ordering;

pub fn ib(i: i64) -> IBig {
    IBig::from(i)
}

pub fn ib_is_zero(i: &IBig) -> bool {
    *i == IBig::ZERO
}

pub fn ib_to_f64(i: &IBig) -> f64 {
    i.to_f64().value()
}

pub fn rat_to_f64(r: &RBig) -> f64 {
    r.to_f64().value()
}

pub fn ib_to_i64(i: &IBig) -> Option<i64> {
    i64::try_from(i).ok()
}

pub fn ib_abs(i: &IBig) -> IBig {
    i.clone().abs()
}

pub fn ib_gcd(a: &IBig, b: &IBig) -> IBig {
    if ib_is_zero(a) {
        return ib_abs(b);
    }
    if ib_is_zero(b) {
        return ib_abs(a);
    }
    IBig::from(a.gcd(b))
}

/// Normalise a rational: integers become `Expr::Int`.
pub fn mk_rat(r: RBig) -> Expr {
    if r.is_int() {
        Expr::Int(r.numerator().clone())
    } else {
        Expr::Rat(std::rc::Rc::new(r))
    }
}

pub fn rat(n: IBig, d: IBig) -> Expr {
    mk_rat(RBig::from_parts_signed(n, d))
}

pub fn to_rat(e: &Expr) -> Option<RBig> {
    match e {
        Expr::Int(i) => Some(RBig::from(i.clone())),
        Expr::Rat(r) => Some(RBig::clone(r)),
        _ => None,
    }
}

pub fn num_f64(e: &Expr) -> Option<f64> {
    match e {
        Expr::Int(i) => Some(ib_to_f64(i)),
        Expr::Rat(r) => Some(rat_to_f64(r)),
        Expr::Real(f) => Some(*f),
        _ => None,
    }
}

pub fn is_exact(e: &Expr) -> bool {
    matches!(e, Expr::Int(_) | Expr::Rat(_))
}

// ---------------------------------------------------------------------------
// Complex numbers
// ---------------------------------------------------------------------------

/// Real and imaginary parts of a number.
pub fn parts(e: &Expr) -> (Expr, Expr) {
    match e {
        Expr::Complex(c) => (c.0.clone(), c.1.clone()),
        Expr::Real(_) => (e.clone(), Expr::int(0)),
        _ => (e.clone(), Expr::int(0)),
    }
}

/// re + im I, normalised: a zero imaginary part gives a real; a machine
/// part makes both parts machine numbers.
pub fn complex(re: Expr, im: Expr) -> Expr {
    if is_exact_zero(&im) {
        return re;
    }
    if let Expr::Real(f) = im {
        if f == 0.0 {
            return match re {
                Expr::Real(_) => re,
                _ => Expr::Real(num_f64(&re).unwrap_or(0.0)),
            };
        }
    }
    let machine = matches!(re, Expr::Real(_)) || matches!(im, Expr::Real(_));
    if machine {
        let r = Expr::Real(num_f64(&re).unwrap_or(0.0));
        let i = Expr::Real(num_f64(&im).unwrap_or(0.0));
        return Expr::Complex(std::rc::Rc::new((r, i)));
    }
    Expr::Complex(std::rc::Rc::new((re, im)))
}

pub fn is_complex(e: &Expr) -> bool {
    matches!(e, Expr::Complex(_))
}

/// Machine value of a real or complex number.
pub fn to_c64(e: &Expr) -> Option<(f64, f64)> {
    match e {
        Expr::Complex(c) => Some((num_f64(&c.0)?, num_f64(&c.1)?)),
        _ => Some((num_f64(e)?, 0.0)),
    }
}

fn cadd(a: &Expr, b: &Expr) -> Expr {
    let (ar, ai) = parts(a);
    let (br, bi) = parts(b);
    complex(add(&ar, &br), add(&ai, &bi))
}

fn cmul(a: &Expr, b: &Expr) -> Expr {
    let (ar, ai) = parts(a);
    let (br, bi) = parts(b);
    complex(sub(&mul(&ar, &br), &mul(&ai, &bi)), add(&mul(&ar, &bi), &mul(&ai, &br)))
}

fn cdiv(a: &Expr, b: &Expr) -> Expr {
    let (br, bi) = parts(b);
    let den = add(&mul(&br, &br), &mul(&bi, &bi));
    let conj = complex(br, neg(&bi));
    let n = cmul(a, &conj);
    let (nr, ni) = parts(&n);
    complex(div(&nr, &den), div(&ni, &den))
}

pub fn add(a: &Expr, b: &Expr) -> Expr {
    if is_complex(a) || is_complex(b) {
        return cadd(a, b);
    }
    match (a, b) {
        (Expr::Int(x), Expr::Int(y)) => Expr::Int(x + y),
        (Expr::Real(_), _) | (_, Expr::Real(_)) => Expr::Real(num_f64(a).unwrap() + num_f64(b).unwrap()),
        _ => mk_rat(to_rat(a).unwrap() + to_rat(b).unwrap()),
    }
}

pub fn mul(a: &Expr, b: &Expr) -> Expr {
    if is_complex(a) || is_complex(b) {
        return cmul(a, b);
    }
    match (a, b) {
        (Expr::Int(x), Expr::Int(y)) => Expr::Int(x * y),
        (Expr::Real(_), _) | (_, Expr::Real(_)) => Expr::Real(num_f64(a).unwrap() * num_f64(b).unwrap()),
        _ => mk_rat(to_rat(a).unwrap() * to_rat(b).unwrap()),
    }
}

pub fn neg(a: &Expr) -> Expr {
    match a {
        Expr::Int(x) => Expr::Int(-x),
        Expr::Rat(r) => Expr::Rat(std::rc::Rc::new(-RBig::clone(r))),
        Expr::Real(f) => Expr::Real(-f),
        Expr::Complex(c) => complex(neg(&c.0), neg(&c.1)),
        _ => a.clone(),
    }
}

pub fn sub(a: &Expr, b: &Expr) -> Expr {
    add(a, &neg(b))
}

/// Exact or real division; caller must rule out division by exact zero.
pub fn div(a: &Expr, b: &Expr) -> Expr {
    if is_complex(a) || is_complex(b) {
        return cdiv(a, b);
    }
    match (a, b) {
        (Expr::Real(_), _) | (_, Expr::Real(_)) => Expr::Real(num_f64(a).unwrap() / num_f64(b).unwrap()),
        _ => mk_rat(to_rat(a).unwrap() / to_rat(b).unwrap()),
    }
}

pub fn cmp(a: &Expr, b: &Expr) -> Option<Ordering> {
    match (a, b) {
        (Expr::Int(x), Expr::Int(y)) => Some(x.cmp(y)),
        (Expr::Real(_), _) | (_, Expr::Real(_)) => num_f64(a)?.partial_cmp(&num_f64(b)?),
        _ => Some(to_rat(a)?.cmp(&to_rat(b)?)),
    }
}

pub fn is_zero(e: &Expr) -> bool {
    match e {
        Expr::Int(i) => ib_is_zero(i),
        Expr::Real(f) => *f == 0.0,
        _ => false,
    }
}

pub fn is_exact_zero(e: &Expr) -> bool {
    matches!(e, Expr::Int(i) if ib_is_zero(i))
}

pub fn is_exact_one(e: &Expr) -> bool {
    matches!(e, Expr::Int(i) if *i == IBig::ONE)
}

pub fn is_neg(e: &Expr) -> bool {
    match e {
        Expr::Int(i) => i.is_negative(),
        Expr::Rat(r) => r.numerator().is_negative(),
        Expr::Real(f) => *f < 0.0,
        _ => false,
    }
}

pub fn sign(e: &Expr) -> i32 {
    if is_zero(e) {
        0
    } else if is_neg(e) {
        -1
    } else {
        1
    }
}

pub fn abs(e: &Expr) -> Expr {
    if is_neg(e) {
        neg(e)
    } else {
        e.clone()
    }
}

pub fn floor(e: &Expr) -> Option<IBig> {
    match e {
        Expr::Int(i) => Some(i.clone()),
        Expr::Rat(r) => Some(r.floor()),
        Expr::Real(f) if f.is_finite() => Some(float_to_ibig(f.floor())),
        _ => None,
    }
}

pub fn ceil(e: &Expr) -> Option<IBig> {
    match e {
        Expr::Int(i) => Some(i.clone()),
        Expr::Rat(r) => Some(r.ceil()),
        Expr::Real(f) if f.is_finite() => Some(float_to_ibig(f.ceil())),
        _ => None,
    }
}

pub fn float_to_ibig(f: f64) -> IBig {
    if f.abs() < 9.0e15 {
        IBig::from(f as i64)
    } else {
        // exact conversion of a large integral double via its decimal form
        let s = format!("{:.0}", f);
        s.parse::<IBig>().unwrap_or(IBig::ZERO)
    }
}

/// Integer n-th root (floor) of a non-negative integer.
pub fn iroot(n: &IBig, k: usize) -> IBig {
    if n.is_negative() {
        return IBig::ZERO;
    }
    n.nth_root(k)
}

pub fn is_perfect_power(n: &IBig, k: usize) -> Option<IBig> {
    let r = iroot(n, k);
    if r.pow(k) == *n {
        Some(r)
    } else {
        None
    }
}

/// Floor division and modulus with the sign of the divisor (Mathematica's Mod).
pub fn floor_divmod(a: &IBig, b: &IBig) -> (IBig, IBig) {
    let q = a / b;
    let r = a - &q * b;
    if !ib_is_zero(&r) && (r.is_negative() != b.is_negative()) {
        (q - IBig::ONE, r + b)
    } else {
        (q, r)
    }
}

/// Mathematica-style formatting of a machine real (six significant digits).
pub fn format_real(f: f64) -> String {
    if f.is_nan() {
        return "Indeterminate".into();
    }
    if f.is_infinite() {
        return if f > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if f == 0.0 {
        return "0.".into();
    }
    let s = format!("{:.5e}", f);
    let (mant, exp) = s.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    if (-5..6).contains(&exp) {
        let decimals = (5 - exp).max(0) as usize;
        let mut t = format!("{:.*}", decimals, f);
        if t.contains('.') {
            while t.ends_with('0') {
                t.pop();
            }
        } else {
            t.push('.');
        }
        t
    } else {
        let mut m = mant.to_string();
        if m.contains('.') {
            while m.ends_with('0') {
                m.pop();
            }
        }
        format!("{}*10^{}", m, exp)
    }
}

/// Full-precision real formatting (InputForm / FullForm).
pub fn format_real_full(f: f64) -> String {
    if !f.is_finite() {
        return format_real(f);
    }
    let s = format!("{:?}", f);
    if let Some((m, e)) = s.split_once('e') {
        let m = if m.contains('.') { m.to_string() } else { format!("{}.", m) };
        format!("{}*^{}", m, e)
    } else if s.ends_with(".0") {
        s[..s.len() - 1].to_string()
    } else {
        s
    }
}
