//! Number theory: primes, factoring, divisors, modular arithmetic,
//! factorials and friends.

use super::{argc, argr};
use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::num::{self, ib, IBig};
use dashu::base::Signed;

fn none() -> R<Option<Expr>> {
    Ok(None)
}

fn int_arg(e: &Expr, i: usize) -> Option<IBig> {
    match e.args().get(i) {
        Some(Expr::Int(n)) => Some(n.clone()),
        _ => None,
    }
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    let a = e.args();
    Some(match name {
        "GCD" | "LCM" if a.iter().any(|x| matches!(x, Expr::Rat(_))) && a.iter().all(|x| matches!(x, Expr::Int(_) | Expr::Rat(_))) => {
            // rationals: GCD of the numerators over LCM of the denominators (LCM the other way)
            let other = if name == "GCD" { "LCM" } else { "GCD" };
            let nums = Expr::call(name, a.iter().map(|x| Expr::Int(num::to_rat(x).unwrap().numerator().clone())).collect());
            let dens = Expr::call(other, a.iter().map(|x| Expr::Int(IBig::from(num::to_rat(x).unwrap().denominator().clone()))).collect());
            k.eval(&Expr::call("Times", vec![nums, Expr::call("Power", vec![dens, Expr::int(-1)])])).map(Some)
        }
        "GCD" | "LCM" => {
            let mut acc: Option<IBig> = None;
            for x in a {
                let n = match x {
                    Expr::Int(n) => num::ib_abs(n),
                    _ => return Some(none()),
                };
                acc = Some(match acc {
                    None => n,
                    Some(p) if name == "GCD" => num::ib_gcd(&p, &n),
                    Some(p) if num::ib_is_zero(&p) || num::ib_is_zero(&n) => ib(0),
                    Some(p) => &p / num::ib_gcd(&p, &n) * n,
                });
            }
            Ok(Some(Expr::Int(acc.unwrap_or_else(|| ib(if name == "GCD" { 0 } else { 1 })))))
        }
        "ExtendedGCD" => {
            let (x, y) = match (int_arg(e, 0), int_arg(e, 1)) {
                (Some(x), Some(y)) if a.len() == 2 => (x, y),
                _ => return Some(none()),
            };
            let (g, s, t) = egcd(&x, &y);
            Ok(Some(Expr::list(vec![Expr::Int(g), Expr::list(vec![Expr::Int(s), Expr::Int(t)])])))
        }
        "PowerMod" => {
            if !argc(k, e, 3) {
                return Some(none());
            }
            let (b, x, m) = match (int_arg(e, 0), int_arg(e, 1), int_arg(e, 2)) {
                (Some(b), Some(x), Some(m)) if !num::ib_is_zero(&m) => (b, x, num::ib_abs(&m)),
                _ => return Some(none()),
            };
            let (b, x) = if x.is_negative() {
                match mod_inverse(&b, &m) {
                    Some(inv) => (inv, -x),
                    None => {
                        k.message("PowerMod", "ninv", "The base is not invertible modulo the modulus.");
                        return Some(none());
                    }
                }
            } else {
                (b, x)
            };
            Ok(Some(Expr::Int(pow_mod(&b, &x, &m))))
        }
        "PrimeQ" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            Ok(Some(Expr::boolean(match &a[0] {
                Expr::Int(n) => is_prime(&num::ib_abs(n)),
                _ => false,
            })))
        }
        "Prime" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            match a[0].as_i64() {
                Some(n) if (1..=50_000_000).contains(&n) => Ok(Some(Expr::int(nth_prime(n as usize) as i64))),
                Some(_) => {
                    k.message("Prime", "intpp", "Positive integer up to 5*10^7 expected.");
                    none()
                }
                None => none(),
            }
        }
        "PrimePi" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            let x = match num::floor(&a[0]) {
                Some(x) if a[0].is_number() => x,
                _ => return Some(none()),
            };
            match num::ib_to_i64(&x) {
                Some(n) if n < 2 => Ok(Some(Expr::int(0))),
                Some(n) if n <= 1_000_000_000 => Ok(Some(Expr::int(sieve(n as usize).len() as i64))),
                _ => none(),
            }
        }
        "NextPrime" => {
            let n = match int_arg(e, 0) {
                Some(n) => n,
                None => return Some(none()),
            };
            // NextPrime[n, m]: the m-th prime after n
            let times = match a.get(1).map(|m| m.as_i64()) {
                None => 1,
                Some(Some(m)) if (1..=1_000_000).contains(&m) && a.len() == 2 => m,
                _ => return Some(none()),
            };
            let mut c = n;
            for _ in 0..times {
                c = if c < ib(2) { ib(2) } else { c + ib(1) };
                while !is_prime(&c) {
                    if let Err(f) = k.check_abort() {
                        return Some(Err(f));
                    }
                    c += ib(1);
                }
            }
            Ok(Some(Expr::Int(c)))
        }
        "FactorInteger" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            let n = match &a[0] {
                Expr::Int(n) => n.clone(),
                Expr::Rat(r) => {
                    let mut f = factor_signed(r.numerator());
                    let d = IBig::from(r.denominator().clone());
                    for (p, x) in factor(&d) {
                        f.push((p, -(x as i64)));
                    }
                    f.sort_by(|x, y| x.0.cmp(&y.0));
                    return Some(Ok(Some(pairs(f))));
                }
                _ => return Some(none()),
            };
            if num::ib_is_zero(&n) {
                return Some(Ok(Some(Expr::list(vec![Expr::list(vec![Expr::int(0), Expr::int(1)])]))));
            }
            Ok(Some(pairs(factor_signed(&n))))
        }
        "Divisors" => {
            let n = match int_arg(e, 0) {
                Some(n) if !num::ib_is_zero(&n) => num::ib_abs(&n),
                _ => return Some(none()),
            };
            let mut d = divisors(&n);
            d.sort();
            Ok(Some(Expr::list(d.into_iter().map(Expr::Int).collect())))
        }
        "DivisorSigma" => {
            let (kk, n) = match (a.first().and_then(|x| x.as_i64()), int_arg(e, 1)) {
                (Some(k), Some(n)) if n > ib(0) && k >= 0 => (k as usize, n),
                _ => return Some(none()),
            };
            let s: IBig = divisors(&n).into_iter().map(|d| d.pow(kk)).fold(ib(0), |x, y| x + y);
            Ok(Some(Expr::Int(s)))
        }
        "EulerPhi" => {
            let n = match int_arg(e, 0) {
                Some(n) => num::ib_abs(&n),
                None => return Some(none()),
            };
            if num::ib_is_zero(&n) {
                return Some(Ok(Some(Expr::int(0))));
            }
            let mut r = n.clone();
            for (p, _) in factor(&n) {
                r = &r / &p * (&p - ib(1));
            }
            Ok(Some(Expr::Int(r)))
        }
        "MoebiusMu" => {
            let n = match int_arg(e, 0) {
                Some(n) if n > ib(0) => n,
                _ => return Some(none()),
            };
            let f = factor(&n);
            if f.iter().any(|(_, x)| *x > 1) {
                return Some(Ok(Some(Expr::int(0))));
            }
            Ok(Some(Expr::int(if f.len().is_multiple_of(2) { 1 } else { -1 })))
        }
        "JacobiSymbol" => {
            let (x, n) = match (int_arg(e, 0), int_arg(e, 1)) {
                (Some(x), Some(n)) if n > ib(0) && (&n % ib(2)) == ib(1) => (x, n),
                _ => return Some(none()),
            };
            Ok(Some(Expr::int(jacobi(&x, &n))))
        }
        "ChineseRemainder" => {
            if !argc(k, e, 2) || !a[0].is_list() || !a[1].is_list() || a[0].args().len() != a[1].args().len() {
                return Some(none());
            }
            let ints = |l: &Expr| -> Option<Vec<IBig>> { l.args().iter().map(|x| if let Expr::Int(i) = x { Some(i.clone()) } else { None }).collect() };
            let (rs, ms) = match (ints(&a[0]), ints(&a[1])) {
                (Some(r), Some(m)) => (r, m),
                _ => return Some(none()),
            };
            let mut x = ib(0);
            let mut m = ib(1);
            for (r, mi) in rs.iter().zip(ms.iter()) {
                // solve x + m t = r (mod mi)
                let g = num::ib_gcd(&m, mi);
                let diff = r - &x;
                if !num::ib_is_zero(&num::floor_divmod(&diff, &g).1) {
                    return Some(none());
                }
                let mi_g = mi / &g;
                let inv = mod_inverse(&(&m / &g), &mi_g).unwrap_or_else(|| ib(0));
                let t = num::floor_divmod(&(&diff / &g * inv), &mi_g).1;
                x += &m * t;
                m = &m * &mi_g;
                x = num::floor_divmod(&x, &m).1;
            }
            Ok(Some(Expr::Int(x)))
        }
        "Factorial" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            match &a[0] {
                Expr::Int(n) => {
                    if n.is_negative() {
                        return Some(Ok(Some(Expr::sym("ComplexInfinity"))));
                    }
                    match num::ib_to_i64(n) {
                        Some(n) if n <= 10_000_000 => Ok(Some(Expr::Int(factorial(n as u64)))),
                        _ => none(),
                    }
                }
                Expr::Real(f) => Ok(Some(Expr::Real(gamma(f + 1.0)))),
                // (1/2)! = Gamma[3/2]
                Expr::Rat(_) if num::num_f64(&a[0]).is_some_and(|v| (v - 0.5).fract() == 0.0 && v.abs() < 1000.0) => {
                    k.eval(&Expr::call("Gamma", vec![num::add(&a[0], &Expr::int(1))])).map(Some)
                }
                _ => none(),
            }
        }
        "Gamma" => {
            if !argc(k, e, 1) {
                return Some(none());
            }
            match &a[0] {
                Expr::Int(n) => {
                    if n.is_negative() || num::ib_is_zero(n) {
                        return Some(Ok(Some(Expr::sym("ComplexInfinity"))));
                    }
                    match num::ib_to_i64(n) {
                        Some(n) if n <= 10_000_000 => Ok(Some(Expr::Int(factorial(n as u64 - 1)))),
                        _ => none(),
                    }
                }
                Expr::Rat(_) if num::num_f64(&a[0]).is_some_and(|v| (v - 0.5).fract() == 0.0 && v > 0.0) => {
                    // Gamma[n + 1/2] = (2n)! / (4^n n!) Sqrt[Pi]
                    let n = (num::num_f64(&a[0]).unwrap() - 0.5) as u64;
                    let r = num::rat(factorial(2 * n), num::ib(4).pow(n as usize) * factorial(n));
                    Ok(Some(Expr::call("Times", vec![r, Expr::call("Power", vec![Expr::sym("Pi"), num::rat(num::ib(1), num::ib(2))])])))
                }
                Expr::Rat(_) if num::num_f64(&a[0]).is_some_and(|v| (v - 0.5).fract() == 0.0 && v < 0.0 && v > -1000.0) => {
                    // Gamma[x] = Gamma[x + 1]/x, down from the positive half-integers
                    let up = Expr::call("Gamma", vec![num::add(&a[0], &Expr::int(1))]);
                    k.eval(&Expr::call("Times", vec![up, Expr::call("Power", vec![a[0].clone(), Expr::int(-1)])])).map(Some)
                }
                Expr::Real(f) => {
                    if *f <= 0.0 && f.fract() == 0.0 {
                        return Some(Ok(Some(Expr::sym("ComplexInfinity"))));
                    }
                    Ok(Some(Expr::Real(gamma(*f))))
                }
                _ => none(),
            }
        }
        "Binomial" => {
            if !argc(k, e, 2) {
                return Some(none());
            }
            match (&a[0], &a[1]) {
                (Expr::Int(n), Expr::Int(r)) => {
                    if r.is_negative() {
                        return Some(Ok(Some(Expr::int(0))));
                    }
                    let rr = match num::ib_to_i64(r) {
                        Some(x) if x <= 10_000_000 => x,
                        _ => return Some(none()),
                    };
                    if !n.is_negative() && *r > *n {
                        return Some(Ok(Some(Expr::int(0))));
                    }
                    let mut num_ = ib(1);
                    let mut den = ib(1);
                    for i in 0..rr {
                        num_ *= n - ib(i);
                        den *= ib(i + 1);
                    }
                    Ok(Some(Expr::Int(num_ / den)))
                }
                _ => none(),
            }
        }
        "Fibonacci" => {
            let n = match a.first().and_then(|x| x.as_i64()) {
                Some(n) if a.len() == 1 && n.abs() <= 100_000_000 => n,
                _ => return Some(none()),
            };
            let (f, _) = fib(n.unsigned_abs());
            Ok(Some(Expr::Int(if n < 0 && n % 2 == 0 { -f } else { f })))
        }
        "IntegerDigits" => {
            if !argr(k, e, 1, 3) {
                return Some(none());
            }
            let n = match int_arg(e, 0) {
                Some(n) => num::ib_abs(&n),
                None => return Some(none()),
            };
            let base = a.get(1).and_then(|x| x.as_i64()).unwrap_or(10);
            if base < 2 {
                return Some(none());
            }
            let b = ib(base);
            let mut d = Vec::new();
            let mut m = n;
            if num::ib_is_zero(&m) {
                d.push(Expr::int(0));
            }
            while !num::ib_is_zero(&m) {
                let (q, r) = num::floor_divmod(&m, &b);
                d.push(Expr::Int(r));
                m = q;
            }
            if let Some(len) = a.get(2).and_then(|x| x.as_i64()) {
                d.resize(len.max(0) as usize, Expr::int(0));
            }
            d.reverse();
            Ok(Some(Expr::list(d)))
        }
        "FromDigits" => {
            if !argr(k, e, 1, 2) {
                return Some(none());
            }
            let base = a.get(1).and_then(|x| x.as_i64()).unwrap_or(10);
            if let Expr::Str(s) = &a[0] {
                return Some(Ok(IBig::from_str_radix(s, base as u32).ok().map(Expr::Int)));
            }
            if !a[0].is_list() {
                return Some(none());
            }
            let mut v = ib(0);
            for x in a[0].args() {
                match x {
                    Expr::Int(d) => v = v * ib(base) + d,
                    _ => return Some(none()),
                }
            }
            Ok(Some(Expr::Int(v)))
        }
        "IntegerString" => {
            let n = match int_arg(e, 0) {
                Some(n) => n,
                None => return Some(none()),
            };
            let base = a.get(1).and_then(|x| x.as_i64()).unwrap_or(10);
            if !(2..=36).contains(&base) {
                return Some(none());
            }
            let digits = num::ib_abs(&n).in_radix(base as u8).to_string();
            // IntegerString[n, b, len]: padded with zeros, or cut to its last len digits
            Ok(Some(Expr::string(&match a.get(2).map(|l| l.as_i64()) {
                None => digits,
                Some(Some(len)) if len >= 0 => {
                    let len = len as usize;
                    if digits.len() >= len { digits[digits.len() - len..].to_string() } else { "0".repeat(len - digits.len()) + &digits }
                }
                _ => return Some(none()),
            })))
        }
        _ => return None,
    })
}

fn pairs(f: Vec<(IBig, i64)>) -> Expr {
    Expr::list(f.into_iter().map(|(p, x)| Expr::list(vec![Expr::Int(p), Expr::int(x)])).collect())
}

fn factor_signed(n: &IBig) -> Vec<(IBig, i64)> {
    let mut out: Vec<(IBig, i64)> = Vec::new();
    if n.is_negative() {
        out.push((ib(-1), 1));
    }
    let m = num::ib_abs(n);
    if m == ib(1) && out.is_empty() {
        return vec![(ib(1), 1)];
    }
    for (p, x) in factor(&m) {
        out.push((p, x as i64));
    }
    out
}

pub fn egcd(a: &IBig, b: &IBig) -> (IBig, IBig, IBig) {
    let (mut r0, mut r1) = (a.clone(), b.clone());
    let (mut s0, mut s1) = (ib(1), ib(0));
    let (mut t0, mut t1) = (ib(0), ib(1));
    while !num::ib_is_zero(&r1) {
        let q = &r0 / &r1;
        let r2 = &r0 - &q * &r1;
        r0 = std::mem::replace(&mut r1, r2);
        let s2 = &s0 - &q * &s1;
        s0 = std::mem::replace(&mut s1, s2);
        let t2 = &t0 - &q * &t1;
        t0 = std::mem::replace(&mut t1, t2);
    }
    if r0.is_negative() {
        (-r0, -s0, -t0)
    } else {
        (r0, s0, t0)
    }
}

pub fn mod_inverse(a: &IBig, m: &IBig) -> Option<IBig> {
    let (g, s, _) = egcd(&num::floor_divmod(a, m).1, m);
    if g != ib(1) {
        return None;
    }
    Some(num::floor_divmod(&s, m).1)
}

pub fn pow_mod(b: &IBig, e: &IBig, m: &IBig) -> IBig {
    if *m == ib(1) {
        return ib(0);
    }
    let mut result = ib(1);
    let mut base = num::floor_divmod(b, m).1;
    let mut x = e.clone();
    let two = ib(2);
    while !num::ib_is_zero(&x) {
        if (&x % &two) == ib(1) {
            result = (&result * &base) % m;
        }
        base = (&base * &base) % m;
        x = &x / &two;
    }
    result
}

// ---------------------------------------------------------------------------
// Primality and factoring
// ---------------------------------------------------------------------------

fn mulmod64(a: u64, b: u64, m: u64) -> u64 {
    ((a as u128 * b as u128) % m as u128) as u64
}

fn powmod64(mut b: u64, mut e: u64, m: u64) -> u64 {
    let mut r = 1u64 % m;
    b %= m;
    while e > 0 {
        if e & 1 == 1 {
            r = mulmod64(r, b, m);
        }
        b = mulmod64(b, b, m);
        e >>= 1;
    }
    r
}

const SMALL_BASES: [u64; 12] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];

/// Deterministic Miller-Rabin for all 64-bit integers.
fn is_prime_u64(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    for p in SMALL_BASES {
        if n.is_multiple_of(p) {
            return n == p;
        }
    }
    let mut d = n - 1;
    let mut s = 0;
    while d.is_multiple_of(2) {
        d /= 2;
        s += 1;
    }
    'outer: for a in SMALL_BASES {
        let mut x = powmod64(a, d, n);
        if x == 1 || x == n - 1 {
            continue;
        }
        for _ in 1..s {
            x = mulmod64(x, x, n);
            if x == n - 1 {
                continue 'outer;
            }
        }
        return false;
    }
    true
}

/// Miller-Rabin; deterministic below 2^64, otherwise 24 prime bases.
pub fn is_prime(n: &IBig) -> bool {
    if let Ok(v) = u64::try_from(n) {
        return is_prime_u64(v);
    }
    if n.is_negative() {
        return false;
    }
    const BASES: [i64; 24] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89];
    for p in BASES {
        if (n % ib(p)) == ib(0) {
            return false;
        }
    }
    let one = ib(1);
    let nm1 = n - &one;
    let mut d = nm1.clone();
    let mut s = 0;
    while (&d % ib(2)) == ib(0) {
        d = &d / ib(2);
        s += 1;
    }
    'outer: for a in BASES {
        let mut x = pow_mod(&ib(a), &d, n);
        if x == one || x == nm1 {
            continue;
        }
        for _ in 1..s {
            x = (&x * &x) % n;
            if x == nm1 {
                continue 'outer;
            }
        }
        return false;
    }
    true
}

fn gcd64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// Pollard rho with batched gcds, for u64.
fn rho64(n: u64) -> u64 {
    if n.is_multiple_of(2) {
        return 2;
    }
    let mut c = 1u64;
    loop {
        let f = |x: u64| (mulmod64(x, x, n) + c) % n;
        let (mut x, mut y, mut d) = (2u64, 2u64, 1u64);
        let mut q = 1u64;
        let mut steps = 0;
        while d == 1 {
            x = f(x);
            y = f(f(y));
            q = mulmod64(q, x.abs_diff(y), n);
            steps += 1;
            if steps % 64 == 0 || q == 0 {
                d = if q == 0 { n } else { gcd64(q, n) };
            }
        }
        if d != n {
            return d;
        }
        // retry without batching
        let (mut x, mut y, mut d) = (2u64, 2u64, 1u64);
        while d == 1 {
            x = f(x);
            y = f(f(y));
            d = gcd64(x.abs_diff(y), n);
        }
        if d != n {
            return d;
        }
        c += 1;
    }
}

fn factor_u64(n: u64, out: &mut Vec<u64>) {
    if n == 1 {
        return;
    }
    if is_prime_u64(n) {
        out.push(n);
        return;
    }
    for p in [2u64, 3, 5, 7, 11, 13] {
        if n.is_multiple_of(p) {
            out.push(p);
            factor_u64(n / p, out);
            return;
        }
    }
    let d = rho64(n);
    factor_u64(d, out);
    factor_u64(n / d, out);
}

/// Pollard rho on big integers, with an iteration budget.
fn rho_big(n: &IBig, budget: usize) -> Option<IBig> {
    for c in 1..20i64 {
        let cc = ib(c);
        let f = |x: &IBig| (x * x + &cc) % n;
        let (mut x, mut y) = (ib(2), ib(2));
        let mut q = ib(1);
        for i in 1..budget {
            x = f(&x);
            y = f(&f(&y));
            q = (&q * num::ib_abs(&(&x - &y))) % n;
            if i % 128 == 0 {
                let d = num::ib_gcd(&q, n);
                if d != ib(1) && d != *n {
                    return Some(d);
                }
                if d == *n {
                    break;
                }
            }
        }
    }
    None
}

fn factor_big(n: &IBig, out: &mut Vec<IBig>) {
    if *n == ib(1) {
        return;
    }
    if let Ok(v) = u64::try_from(n) {
        let mut f = Vec::new();
        factor_u64(v, &mut f);
        out.extend(f.into_iter().map(IBig::from));
        return;
    }
    if is_prime(n) {
        out.push(n.clone());
        return;
    }
    match rho_big(n, 2_000_000) {
        Some(d) => {
            factor_big(&d, out);
            factor_big(&(n / &d), out);
        }
        // out of budget: leave the composite cofactor as is
        None => out.push(n.clone()),
    }
}

fn collect(mut v: Vec<IBig>) -> Vec<(IBig, usize)> {
    v.sort();
    let mut out: Vec<(IBig, usize)> = Vec::new();
    for p in v {
        match out.last_mut() {
            Some((q, x)) if *q == p => *x += 1,
            _ => out.push((p, 1)),
        }
    }
    out
}

fn strip_small(m: &mut IBig, limit: u32, v: &mut Vec<IBig>) {
    for p in 2u32..limit {
        if !is_prime_u64(p as u64) {
            continue;
        }
        let pp = ib(p as i64);
        while (&*m % &pp) == ib(0) {
            v.push(pp.clone());
            *m = &*m / &pp;
        }
    }
}

/// Prime factorisation of a positive integer, smallest prime first.
pub fn factor(n: &IBig) -> Vec<(IBig, usize)> {
    let mut v = Vec::new();
    let mut m = num::ib_abs(n);
    strip_small(&mut m, 1000, &mut v);
    factor_big(&m, &mut v);
    collect(v)
}

/// Cheaper factorisation for simplifying radicals: complete below 2^64,
/// otherwise small primes plus a perfect-power check of the cofactor.
pub fn factor_for_roots(n: &IBig) -> Vec<(IBig, usize)> {
    if u64::try_from(n).is_ok() {
        return factor(n);
    }
    let mut v = Vec::new();
    let mut m = n.clone();
    strip_small(&mut m, 10_000, &mut v);
    let mut out = collect(v);
    if m != ib(1) {
        let mut done = false;
        for kk in (2..64).rev() {
            if let Some(r) = num::is_perfect_power(&m, kk) {
                out.push((r, kk));
                done = true;
                break;
            }
        }
        if !done {
            out.push((m, 1));
        }
    }
    out
}

fn divisors(n: &IBig) -> Vec<IBig> {
    let mut d = vec![ib(1)];
    for (p, x) in factor(n) {
        let mut next = Vec::new();
        for q in &d {
            let mut pk = ib(1);
            for _ in 0..=x {
                next.push(q * &pk);
                pk *= &p;
            }
        }
        d = next;
    }
    d
}

fn jacobi(a: &IBig, n: &IBig) -> i64 {
    let mut a = num::floor_divmod(a, n).1;
    let mut n = n.clone();
    let mut t = 1;
    let (zero, two) = (ib(0), ib(2));
    while a != zero {
        while (&a % &two) == zero {
            a = &a / &two;
            let r = &n % ib(8);
            if r == ib(3) || r == ib(5) {
                t = -t;
            }
        }
        std::mem::swap(&mut a, &mut n);
        if (&a % ib(4)) == ib(3) && (&n % ib(4)) == ib(3) {
            t = -t;
        }
        a = &a % &n;
    }
    if n == ib(1) {
        t
    } else {
        0
    }
}

pub fn sieve(limit: usize) -> Vec<usize> {
    if limit < 2 {
        return vec![];
    }
    let mut is = vec![true; limit + 1];
    is[0] = false;
    is[1] = false;
    let mut i = 2;
    while i * i <= limit {
        if is[i] {
            let mut j = i * i;
            while j <= limit {
                is[j] = false;
                j += i;
            }
        }
        i += 1;
    }
    is.iter().enumerate().filter(|(_, &b)| b).map(|(i, _)| i).collect()
}

fn nth_prime(n: usize) -> usize {
    let nf = n as f64;
    let limit = if n < 6 { 15 } else { (nf * (nf.ln() + nf.ln().ln())) as usize + 10 };
    sieve(limit)[n - 1]
}

fn factorial(n: u64) -> IBig {
    // product tree keeps big multiplications balanced
    fn prod(a: u64, b: u64) -> IBig {
        if b < a {
            return ib(1);
        }
        if b - a < 16 {
            let mut r = ib(1);
            for i in a..=b {
                r *= IBig::from(i);
            }
            return r;
        }
        let m = (a + b) / 2;
        prod(a, m) * prod(m + 1, b)
    }
    prod(1, n)
}

/// Fast doubling: returns (F(n), F(n+1)).
fn fib(n: u64) -> (IBig, IBig) {
    if n == 0 {
        return (ib(0), ib(1));
    }
    let (a, b) = fib(n / 2);
    let c = &a * (&b * ib(2) - &a);
    let d = &a * &a + &b * &b;
    if n.is_multiple_of(2) {
        (c, d)
    } else {
        let s = &c + &d;
        (d, s)
    }
}

/// Lanczos approximation of the Gamma function.
pub fn gamma(x: f64) -> f64 {
    if x < 0.5 {
        return std::f64::consts::PI / ((std::f64::consts::PI * x).sin() * gamma(1.0 - x));
    }
    const G: f64 = 7.0;
    const C: [f64; 9] = [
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
    let x = x - 1.0;
    let mut a = C[0];
    let t = x + G + 0.5;
    for (i, c) in C.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    (2.0 * std::f64::consts::PI).sqrt() * t.powf(x + 0.5) * (-t).exp() * a
}
