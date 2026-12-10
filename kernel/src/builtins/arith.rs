//! Plus, Times, Power and the elementary functions, comparisons and N.

use super::{argc, argr, c};
use crate::eval::{attr, Kernel, R};
use crate::expr::{order, Expr};
use crate::num::{self, ib, IBig, RBig};
use dashu::base::{BitTest, Signed};
use std::cmp::Ordering;
use std::collections::HashMap;

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    let a = e.args();
    // arithmetic on power series: s^2, s + O[x]^3, 1/s
    if matches!(name, "Plus" | "Times" | "Power") && a.iter().any(|x| x.has_head("SeriesData")) {
        match crate::algebra::series::arith(k, name, a) {
            Ok(Some(r)) => return Some(Ok(Some(r))),
            Ok(None) => {}
            Err(err) => return Some(Err(err)),
        }
    }
    // O[x] and O[x - a] are series with no terms
    if name == "O" && a.len() == 1 {
        let (x, x0) = if let Expr::Sym(_) = &a[0] {
            (a[0].clone(), Expr::int(0))
        } else if a[0].has_head("Plus") && a[0].args().len() == 2 && matches!(a[0].args()[1], Expr::Sym(_)) && a[0].args()[0].is_number() {
            (a[0].args()[1].clone(), num::neg(&a[0].args()[0]))
        } else {
            return Some(Ok(None));
        };
        return Some(Ok(Some(c("SeriesData", vec![x, x0, Expr::list(vec![]), Expr::int(1), Expr::int(1), Expr::int(1)]))));
    }
    if (name == "Plus" || name == "Times") && a.len() >= 2 {
        // a machine number makes the exact numeric quantities beside it
        // machine numbers too: 1.5 + Pi is 4.64159
        let machine = |x: &Expr| matches!(x, Expr::Real(_)) || matches!(x, Expr::Complex(z) if matches!(z.0, Expr::Real(_)));
        if a.iter().any(machine) && a.iter().any(|x| !x.is_numeric_atom() && !x.is_sym("Infinity") && !x.is_sym("ComplexInfinity") && numeric_q(k, x)) {
            let mut b = Vec::with_capacity(a.len());
            for x in a {
                if !x.is_numeric_atom() && numeric_q(k, x) {
                    k.quiet += 1;
                    let v = to_numeric(k, x);
                    k.quiet -= 1;
                    match v {
                        Ok(v) if v.is_numeric_atom() => b.push(v),
                        Ok(_) => b.push(x.clone()),
                        Err(err) => return Some(Err(err)),
                    }
                } else {
                    b.push(x.clone());
                }
            }
            if b != a {
                return Some(Ok(Some(c(name, b))));
            }
        }
    }
    Some(match name {
        "Plus" => Ok(plus(a)),
        "Times" => Ok(times(k, a)),
        "Power" => match a.len() {
            0 => Ok(Some(Expr::int(1))),
            1 => Ok(Some(a[0].clone())),
            2 => Ok(power(k, &a[0], &a[1])),
            _ => {
                // right-associative: a^b^c
                let mut r = a[a.len() - 1].clone();
                for x in a[..a.len() - 1].iter().rev() {
                    r = c("Power", vec![x.clone(), r]);
                }
                Ok(Some(r))
            }
        },
        "Minus" if a.len() == 1 => Ok(Some(c("Times", vec![Expr::int(-1), a[0].clone()]))),
        "Subtract" if a.len() == 2 => Ok(Some(c("Plus", vec![a[0].clone(), c("Times", vec![Expr::int(-1), a[1].clone()])]))),
        "Divide" if a.len() == 2 => Ok(Some(c("Times", vec![a[0].clone(), c("Power", vec![a[1].clone(), Expr::int(-1)])]))),
        "Sqrt" => {
            if !argc(k, e, 1) {
                return Some(Ok(None));
            }
            Ok(Some(c("Power", vec![a[0].clone(), half()])))
        }
        "Exp" => {
            if !argc(k, e, 1) {
                return Some(Ok(None));
            }
            Ok(Some(c("Power", vec![Expr::sym("E"), a[0].clone()])))
        }
        "Log" => log(k, e),
        // Boole[True] = 1, Boole[False] = 0 (listable)
        "Boole" if e.args().len() == 1 && (e.args()[0].is_sym("True") || e.args()[0].is_sym("False")) => Ok(Some(Expr::int(if e.args()[0].is_sym("True") { 1 } else { 0 }))),
        // Log10[x] and Log2[x] are Log[10, x] and Log[2, x], as in Mathematica
        // Log10[0] is -Infinity, not -Infinity/Log[10]
        "Log10" | "Log2" if e.args().len() == 1 && num::is_zero(&e.args()[0]) => Ok(Some(c("Times", vec![Expr::int(-1), Expr::sym("Infinity")]))),
        "Log10" | "Log2" if e.args().len() == 1 => Ok(Some(c("Log", vec![Expr::int(if name == "Log10" { 10 } else { 2 }), e.args()[0].clone()]))),
        "Sin" | "Cos" | "Tan" | "Cot" | "Sec" | "Csc" => trig(k, name, e),
        "ArcSin" | "ArcCos" | "ArcTan" | "Sinh" | "Cosh" | "Tanh" | "Coth" | "Sech" | "Csch" | "ArcSinh" | "ArcCosh" | "ArcTanh" => inverse_trig(k, name, e),
        "Abs" => {
            if let Some(Expr::Complex(cc)) = a.first() {
                if a.len() == 1 {
                    let (re, im) = (cc.0.clone(), cc.1.clone());
                    if let (Expr::Real(x), Expr::Real(y)) = (&re, &im) {
                        return Some(Ok(Some(Expr::Real(x.hypot(*y)))));
                    }
                    return Some(Ok(Some(c("Sqrt", vec![num::add(&num::mul(&re, &re), &num::mul(&im, &im))]))));
                }
            }
            if a.len() == 1 && !a[0].is_numeric_atom() && real_numeric(k, &a[0]) {
                // Abs[-Sqrt[2]] = Sqrt[2]
                return Some(match nvalue(k, &a[0]) {
                    Ok(Some(v)) if v > 0.0 => Ok(Some(a[0].clone())),
                    Ok(Some(v)) if v < 0.0 => Ok(Some(c("Times", vec![Expr::int(-1), a[0].clone()]))),
                    Ok(_) => Ok(None),
                    Err(err) => Err(err),
                });
            }
            unary_num(k, e, |x| Some(num::abs(x)))
        }
        "Re" | "Im" | "Conjugate" => {
            if !argc(k, e, 1) {
                return Some(Ok(None));
            }
            if !a[0].is_numeric_atom() && real_numeric(k, &a[0]) {
                // real constants like Sqrt[2] or Pi/4
                return Some(Ok(Some(if name == "Im" { Expr::int(0) } else { a[0].clone() })));
            }
            if !a[0].is_numeric_atom() {
                return Some(Ok(None));
            }
            let (re, im) = num::parts(&a[0]);
            Ok(Some(match name {
                "Re" => re,
                "Im" => im,
                _ => num::complex(re, num::neg(&im)),
            }))
        }
        "Arg" => {
            if !argc(k, e, 1) || !a[0].is_numeric_atom() {
                return Some(Ok(None));
            }
            let (re, im) = num::parts(&a[0]);
            if num::is_zero(&im) {
                return Some(Ok(Some(if num::is_neg(&re) { Expr::sym("Pi") } else { Expr::int(0) })));
            }
            Ok(Some(c("ArcTan", vec![re, im])))
        }
        "Sign" => unary_num(k, e, |x| Some(Expr::int(num::sign(x) as i64))),
        "Chop" => {
            if !argr(k, e, 1, 2) {
                return Some(Ok(None));
            }
            let d = if a.len() == 2 {
                match num::num_f64(&a[1]) {
                    Some(d) => d,
                    None => return Some(Ok(None)),
                }
            } else {
                1e-10
            };
            Ok(Some(chop(&a[0], d)))
        }
        "Floor" | "Ceiling" if a.len() == 2 => {
            // Floor[x, a]: the multiple of a at or below x (Ceiling: at or above)
            if num::is_zero(&a[1]) || !(numeric_q(k, &a[0]) && numeric_q(k, &a[1])) {
                return Some(Ok(None));
            }
            let q = match k.eval(&c(name, vec![c("Times", vec![a[0].clone(), c("Power", vec![a[1].clone(), Expr::int(-1)])])])) {
                Ok(q) => q,
                Err(err) => return Some(Err(err)),
            };
            if !matches!(q, Expr::Int(_)) {
                return Some(Ok(None));
            }
            k.eval(&c("Times", vec![q, a[1].clone()])).map(Some)
        }
        "Floor" => rounding(k, e, num::floor),
        "Ceiling" => rounding(k, e, num::ceil),
        "Round" => rounding(k, e, round_half_even),
        "IntegerPart" => rounding(k, e, |x| if num::is_neg(x) { num::ceil(x) } else { num::floor(x) }),
        "FractionalPart" => unary_num(k, e, |x| {
            let ip = if num::is_neg(x) { num::ceil(x)? } else { num::floor(x)? };
            Some(num::sub(x, &Expr::Int(ip)))
        }),
        "Mod" => modulo(k, e),
        "Quotient" => quotient(k, e),
        "Max" | "Min" => maxmin(k, name == "Max", a),
        "Numerator" | "Denominator" => numer_denom(k, name == "Numerator", e),
        "N" => {
            if !argr(k, e, 1, 2) {
                return Some(Ok(None));
            }
            if a.len() == 2 {
                if let Some(p) = num::num_f64(&a[1]) {
                    if p > 16.0 {
                        k.message("N", "prec", "Arbitrary-precision N is planned for a later round; using machine precision.");
                    }
                }
            }
            to_numeric(k, &a[0]).map(Some)
        }
        "Equal" | "Unequal" => equal(k, name == "Equal", a),
        "Less" | "Greater" | "LessEqual" | "GreaterEqual" => inequality(k, name, a),
        "NumericQ" => {
            if !argc(k, e, 1) {
                return Some(Ok(None));
            }
            Ok(Some(Expr::boolean(numeric_q(k, &a[0]))))
        }
        "Positive" | "Negative" | "NonNegative" | "NonPositive" => {
            if !argc(k, e, 1) {
                return Some(Ok(None));
            }
            match nvalue(k, &a[0]) {
                Ok(Some(v)) => Ok(Some(Expr::boolean(match name {
                    "Positive" => v > 0.0,
                    "Negative" => v < 0.0,
                    "NonNegative" => v >= 0.0,
                    _ => v <= 0.0,
                }))),
                Ok(None) => Ok(None),
                Err(f) => Err(f),
            }
        }
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// Plus
// ---------------------------------------------------------------------------

fn split_coeff(a: &Expr) -> (Expr, Expr) {
    if a.has_head("Times") && a.args().len() >= 2 && a.args()[0].is_numeric_atom() {
        let rest = &a.args()[1..];
        let r = if rest.len() == 1 { rest[0].clone() } else { c("Times", rest.to_vec()) };
        (a.args()[0].clone(), r)
    } else {
        (Expr::int(1), a.clone())
    }
}

fn mul_coef(cf: &Expr, r: Expr) -> Expr {
    if num::is_exact_one(cf) {
        return r;
    }
    if r.has_head("Times") {
        let mut v = vec![cf.clone()];
        v.extend(r.args().iter().cloned());
        c("Times", v)
    } else {
        c("Times", vec![cf.clone(), r])
    }
}

fn is_neg_infinity(a: &Expr) -> bool {
    a.has_head("Times")
        && a.args().len() == 2
        && a.args()[1].is_sym("Infinity")
        && a.args()[0].is_number()
        && num::is_neg(&a.args()[0])
}

pub fn plus(args: &[Expr]) -> Option<Expr> {
    if args.is_empty() {
        return Some(Expr::int(0));
    }
    if args.len() == 1 {
        return Some(args[0].clone());
    }
    let mut numsum: Option<Expr> = None;
    let (mut pinf, mut ninf, mut cinf) = (false, false, false);
    let mut terms: Vec<(Expr, Expr)> = Vec::new();
    let mut index: HashMap<Expr, usize> = HashMap::new();
    for a in args {
        if a.is_numeric_atom() {
            numsum = Some(match numsum {
                None => a.clone(),
                Some(s) => num::add(&s, a),
            });
            continue;
        }
        if a.is_sym("Indeterminate") {
            return Some(Expr::sym("Indeterminate"));
        }
        if a.is_sym("ComplexInfinity") {
            cinf = true;
            continue;
        }
        if a.is_sym("Infinity") {
            pinf = true;
            continue;
        }
        if is_neg_infinity(a) {
            ninf = true;
            continue;
        }
        let (cf, r) = split_coeff(a);
        match index.get(&r) {
            Some(&i) => terms[i].1 = num::add(&terms[i].1, &cf),
            None => {
                index.insert(r.clone(), terms.len());
                terms.push((r, cf));
            }
        }
    }
    if (pinf && ninf) || (cinf && (pinf || ninf)) {
        return Some(Expr::sym("Indeterminate"));
    }
    let mut out = Vec::new();
    for (r, cf) in terms {
        if num::is_exact_zero(&cf) {
            continue;
        }
        if let Expr::Real(z) = cf {
            if z == 0.0 {
                // 1.5 x - 1.5 x leaves 0., as Mathematica does
                numsum = Some(match numsum {
                    None => Expr::Real(0.0),
                    Some(s) => num::add(&s, &Expr::Real(0.0)),
                });
                continue;
            }
        }
        out.push(mul_coef(&cf, r));
    }
    let infinite = pinf || ninf || cinf;
    if pinf {
        out.push(Expr::sym("Infinity"));
    }
    if ninf {
        out.push(c("Times", vec![Expr::int(-1), Expr::sym("Infinity")]));
    }
    if cinf {
        out.push(Expr::sym("ComplexInfinity"));
    }
    if let Some(s) = numsum {
        if !infinite && !(num::is_exact_zero(&s) && !out.is_empty()) {
            out.push(s);
        }
    }
    out.sort_by(order);
    Some(match out.len() {
        0 => Expr::int(0),
        1 => out.pop().unwrap(),
        _ => c("Plus", out),
    })
}

// ---------------------------------------------------------------------------
// Times
// ---------------------------------------------------------------------------

fn split_power(a: &Expr) -> (Expr, Expr) {
    if a.has_head("Power") && a.args().len() == 2 {
        (a.args()[0].clone(), a.args()[1].clone())
    } else {
        (a.clone(), Expr::int(1))
    }
}

fn add_exprs(a: &Expr, b: &Expr) -> Expr {
    if a.is_number() && b.is_number() {
        return num::add(a, b);
    }
    let mut v = Vec::new();
    for x in [a, b] {
        if x.has_head("Plus") {
            v.extend(x.args().iter().cloned());
        } else {
            v.push(x.clone());
        }
    }
    plus(&v).unwrap()
}

pub fn times(k: &mut Kernel, args: &[Expr]) -> Option<Expr> {
    if args.is_empty() {
        return Some(Expr::int(1));
    }
    if args.len() == 1 {
        return Some(args[0].clone());
    }
    let mut prod = Expr::int(1);
    let mut zero = false;
    let mut infinite = false;
    let mut groups: Vec<(Expr, Expr)> = Vec::new();
    let mut index: HashMap<Expr, usize> = HashMap::new();
    for a in args {
        if a.is_numeric_atom() {
            if num::is_exact_zero(a) {
                zero = true;
            }
            prod = num::mul(&prod, a);
            continue;
        }
        if a.is_sym("Indeterminate") {
            return Some(a.clone());
        }
        if a.is_sym("Infinity") || a.is_sym("ComplexInfinity") {
            infinite = true;
        }
        let (b, x) = split_power(a);
        match index.get(&b) {
            Some(&i) => groups[i].1 = add_exprs(&groups[i].1, &x),
            None => {
                index.insert(b.clone(), groups.len());
                groups.push((b, x));
            }
        }
    }
    if zero {
        if infinite {
            k.message("Infinity", "indet", "Indeterminate expression 0 Infinity encountered.");
            return Some(Expr::sym("Indeterminate"));
        }
        return Some(Expr::int(0));
    }
    if let Expr::Real(z) = prod {
        if z == 0.0 {
            return Some(Expr::Real(0.0));
        }
    }
    let mut factors: Vec<Expr> = Vec::new();
    for (b, x) in groups {
        let p = if num::is_exact_one(&x) {
            b.clone()
        } else {
            match power(k, &b, &x) {
                Some(v) => v,
                None => c("Power", vec![b.clone(), x.clone()]),
            }
        };
        push_factor(&mut prod, &mut factors, p);
    }
    combine_numeric_roots(k, &mut prod, &mut factors);
    if infinite {
        if num::is_neg(&prod) {
            prod = Expr::int(-1);
        } else if prod.is_number() && !num::is_zero(&prod) {
            prod = Expr::int(1);
        }
    }
    if num::is_exact_zero(&prod) {
        return Some(Expr::int(0));
    }
    factors.sort_by(order);
    // -(a + b) distributes
    if factors.len() == 1 && factors[0].has_head("Plus") && matches!(&prod, Expr::Int(i) if *i == ib(-1)) {
        let mut flat = Vec::new();
        for t in factors[0].args() {
            let t = times(k, &[Expr::int(-1), t.clone()]).unwrap();
            if t.has_head("Plus") {
                flat.extend(t.args().iter().cloned());
            } else {
                flat.push(t);
            }
        }
        return plus(&flat);
    }
    let one = num::is_exact_one(&prod);
    Some(match (factors.len(), one) {
        (0, _) => prod,
        (1, true) => factors.pop().unwrap(),
        (_, true) => c("Times", factors),
        _ => {
            let mut v = vec![prod];
            v.extend(factors);
            c("Times", v)
        }
    })
}

fn push_factor(prod: &mut Expr, factors: &mut Vec<Expr>, p: Expr) {
    if p.is_numeric_atom() {
        *prod = num::mul(prod, &p);
    } else if p.has_head("Times") {
        for f in p.args() {
            push_factor(prod, factors, f.clone());
        }
    } else {
        factors.push(p);
    }
}

/// Sqrt[2] Sqrt[3] -> Sqrt[6]: merge numeric bases that share an exponent.
fn combine_numeric_roots(k: &mut Kernel, prod: &mut Expr, factors: &mut Vec<Expr>) {
    let mut changed = false;
    // 10/Sqrt[10] -> Sqrt[10], Sqrt[2]/2 -> 1/Sqrt[2]: an integer base that divides
    // the coefficient moves its exponent one step toward the other sign
    if let Some(mut q) = num::to_rat(prod) {
        for i in 0..factors.len() {
            if !factors[i].has_head("Power") {
                continue;
            }
            let (b, x) = (factors[i].args()[0].clone(), factors[i].args()[1].clone());
            let (bi, xr) = match (&b, &x) {
                (Expr::Int(bi), Expr::Rat(_)) if *bi > num::ib(1) => (bi.clone(), num::to_rat(&x).unwrap()),
                _ => continue,
            };
            let numer = q.numerator().clone();
            let denom = IBig::from(q.denominator().clone());
            let neg = xr < RBig::ZERO;
            let target = if neg { &numer } else { &denom };
            if (target % &bi) != ib(0) {
                continue;
            }
            let (newq, newx) = if neg { (q.clone() / RBig::from(bi.clone()), xr + RBig::ONE) } else { (q.clone() * RBig::from(bi.clone()), xr - RBig::ONE) };
            q = newq;
            let nx = num::mk_rat(newx);
            factors[i] = power(k, &b, &nx).unwrap_or_else(|| c("Power", vec![b, nx]));
            changed = true;
        }
        if changed {
            *prod = num::mk_rat(q);
            let mut i = 0;
            while i < factors.len() {
                if factors[i].is_numeric_atom() {
                    let f = factors.remove(i);
                    *prod = num::mul(prod, &f);
                } else {
                    i += 1;
                }
            }
        }
    }
    let mut by_exp: Vec<(Expr, Vec<usize>)> = Vec::new();
    for (i, f) in factors.iter().enumerate() {
        // positive bases only: (-1)^(1/3) (-8)^(1/3) is not 8^(1/3)
        // Sqrt[5]/Sqrt[2] -> Sqrt[5/2]: exponents equal up to sign share a group
        if f.has_head("Power") && num::is_exact(&f.args()[0]) && !num::is_neg(&f.args()[0]) && matches!(f.args()[1], Expr::Rat(_)) {
            let x = num::abs(&f.args()[1]);
            match by_exp.iter_mut().find(|(e, _)| *e == x) {
                Some((_, v)) => v.push(i),
                None => by_exp.push((x, vec![i])),
            }
        }
    }
    let mut remove = Vec::new();
    let mut add = Vec::new();
    for (x, idx) in by_exp {
        if idx.len() < 2 {
            continue;
        }
        let mut base = Expr::int(1);
        for &i in &idx {
            let b = &factors[i].args()[0];
            base = if num::is_neg(&factors[i].args()[1]) { num::div(&base, b) } else { num::mul(&base, b) };
            remove.push(i);
        }
        let p = power(k, &base, &x).unwrap_or_else(|| c("Power", vec![base, x]));
        add.push(p);
    }
    if remove.is_empty() {
        return;
    }
    remove.sort_unstable();
    for i in remove.into_iter().rev() {
        factors.remove(i);
    }
    for p in add {
        push_factor(prod, factors, p);
    }
}

// ---------------------------------------------------------------------------
// Power
// ---------------------------------------------------------------------------

fn half() -> Expr {
    num::rat(ib(1), ib(2))
}

pub fn power(k: &mut Kernel, b: &Expr, x: &Expr) -> Option<Expr> {
    if num::is_exact_zero(x) {
        if num::is_exact_zero(b) {
            k.message("Power", "indet", "Indeterminate expression 0^0 encountered.");
            return Some(Expr::sym("Indeterminate"));
        }
        return Some(Expr::int(1));
    }
    if num::is_exact_one(x) {
        return Some(b.clone());
    }
    if num::is_exact_one(b) {
        return Some(Expr::int(1));
    }
    if b.is_number() && x.is_number() {
        return numeric_power(k, b, x);
    }
    if b.is_numeric_atom() && x.is_numeric_atom() {
        return complex_power(b, x);
    }
    if b.is_sym("E") {
        // E^(q I Pi) is exact for the angles Sin and Cos know
        if x.has_head("Times") && x.args().len() == 2 && x.args()[1].is_sym("Pi") {
            if let Expr::Complex(cq) = &x.args()[0] {
                if num::is_exact_zero(&cq.0) && num::is_exact(&cq.1) {
                    let ang = c("Times", vec![cq.1.clone(), Expr::sym("Pi")]);
                    let cs = c("Cos", vec![ang.clone()]);
                    let sn = c("Sin", vec![ang]);
                    if let (Ok(cv), Ok(sv)) = (k.eval(&cs), k.eval(&sn)) {
                        if !cv.has_head("Cos") && !sv.has_head("Sin") {
                            return Some(c("Plus", vec![cv, c("Times", vec![Expr::sym("I"), sv])]));
                        }
                    }
                }
            }
        }
        if let Expr::Complex(_) = x {
            if let Some((xr, xi)) = num::to_c64(x) {
                if matches!(x, Expr::Complex(cc) if matches!(cc.0, Expr::Real(_))) {
                    let m = xr.exp();
                    return Some(num::complex(Expr::Real(m * xi.cos()), Expr::Real(m * xi.sin())));
                }
            }
        }
    }
    if b.is_sym("I") {
        if let Some(n) = x.as_i64() {
            return Some(match n.rem_euclid(4) {
                0 => Expr::int(1),
                1 => Expr::sym("I"),
                2 => Expr::int(-1),
                _ => c("Times", vec![Expr::int(-1), Expr::sym("I")]),
            });
        }
    }
    if b.is_sym("E") {
        if let Expr::Real(f) = x {
            return Some(Expr::Real(f.exp()));
        }
        if x.has_head("Log") && x.args().len() == 1 {
            return Some(x.args()[0].clone());
        }
        // E^(c Log[z] + rest) = z^c E^rest for numbers c
        let log_term = |t: &Expr| -> Option<(Expr, Expr)> {
            if t.has_head("Log") && t.args().len() == 1 {
                return Some((Expr::int(1), t.args()[0].clone()));
            }
            if t.has_head("Times") && t.args().len() == 2 && t.args()[0].is_number() && !matches!(t.args()[0], Expr::Complex(_)) && t.args()[1].has_head("Log") && t.args()[1].args().len() == 1 {
                return Some((t.args()[0].clone(), t.args()[1].args()[0].clone()));
            }
            None
        };
        if let Some((cc, z)) = log_term(x) {
            return Some(c("Power", vec![z, cc]));
        }
        if x.has_head("Plus") && x.args().iter().any(|t| log_term(t).is_some()) {
            let mut fs = Vec::new();
            let mut rest = Vec::new();
            for t in x.args() {
                match log_term(t) {
                    Some((cc, z)) => fs.push(c("Power", vec![z, cc])),
                    None => rest.push(t.clone()),
                }
            }
            fs.push(c("Power", vec![Expr::sym("E"), c("Plus", rest)]));
            return Some(c("Times", fs));
        }
    }
    if let Expr::Real(f) = x {
        if let Some(v) = constant_value(b) {
            return Some(Expr::Real(v.powf(*f)));
        }
    }
    if let Expr::Real(bf) = b {
        if let Some(v) = constant_value(x) {
            return Some(Expr::Real(bf.powf(v)));
        }
    }
    // (b^e)^n with integer n
    if b.has_head("Power") && b.args().len() == 2 && matches!(x, Expr::Int(_)) {
        let e2 = mul_exprs(k, &b.args()[1], x);
        return Some(c("Power", vec![b.args()[0].clone(), e2]));
    }
    if b.has_head("Times") {
        if matches!(x, Expr::Int(_)) {
            let fs: Vec<Expr> = b.args().iter().map(|f| c("Power", vec![f.clone(), x.clone()])).collect();
            return Some(c("Times", fs));
        }
        // pull out a positive numeric coefficient: Sqrt[4 x] -> 2 Sqrt[x]
        let a = b.args();
        if a[0].is_number() && !num::is_neg(&a[0]) {
            let rest = if a.len() == 2 { a[1].clone() } else { c("Times", a[1..].to_vec()) };
            return Some(c("Times", vec![c("Power", vec![a[0].clone(), x.clone()]), c("Power", vec![rest, x.clone()])]));
        }
    }
    if num::is_exact_zero(b) && x.is_number() {
        if num::is_neg(x) {
            k.message("Power", "infy", "Infinite expression 1/0 encountered.");
            return Some(Expr::sym("ComplexInfinity"));
        }
        return Some(Expr::int(0));
    }
    if (b.is_sym("Infinity") || b.is_sym("ComplexInfinity")) && x.is_number() {
        return Some(if num::is_neg(x) { Expr::int(0) } else { b.clone() });
    }
    None
}

fn mul_exprs(k: &mut Kernel, a: &Expr, b: &Expr) -> Expr {
    if a.is_number() && b.is_number() {
        return num::mul(a, b);
    }
    times(k, &[a.clone(), b.clone()]).unwrap()
}

/// Value of a numeric constant symbol (Pi, E, ...).
pub fn constant_value(e: &Expr) -> Option<f64> {
    match e.sym_name()? {
        "Pi" => Some(std::f64::consts::PI),
        "E" => Some(std::f64::consts::E),
        "Degree" => Some(std::f64::consts::PI / 180.0),
        "GoldenRatio" => Some((1.0 + 5f64.sqrt()) / 2.0),
        "EulerGamma" => Some(std::f64::consts::EULER_GAMMA),
        "Catalan" => Some(0.915_965_594_177_219),
        _ => None,
    }
}

fn numeric_power(k: &mut Kernel, b: &Expr, x: &Expr) -> Option<Expr> {
    if matches!(b, Expr::Real(_)) || matches!(x, Expr::Real(_)) {
        let (bf, xf) = (num::num_f64(b)?, num::num_f64(x)?);
        if bf == 0.0 && xf < 0.0 {
            k.message("Power", "infy", "Infinite expression 1/0 encountered.");
            return Some(Expr::sym("ComplexInfinity"));
        }
        if bf < 0.0 && xf.fract() != 0.0 && (matches!(b, Expr::Real(_)) || matches!(x, Expr::Real(_))) {
            return complex_power(&Expr::Real(bf), &Expr::Real(xf));
        }
        if bf < 0.0 && xf.fract() != 0.0 {
            if xf.fract().abs() == 0.5 {
                // (-a)^(n + 1/2) = a^(n+1/2) * I^(2n+1)
                let m = (-bf).powf(xf);
                let quarter = ((2.0 * xf).round() as i64).rem_euclid(4);
                return Some(match quarter {
                    1 => c("Times", vec![Expr::Real(m), Expr::sym("I")]),
                    _ => c("Times", vec![Expr::Real(-m), Expr::sym("I")]),
                });
            }
            // general complex results arrive with complex numbers in a later round
            return None;
        }
        return Some(Expr::Real(bf.powf(xf)));
    }
    match x {
        Expr::Int(n) => {
            if num::is_exact_zero(b) {
                if n.is_negative() {
                    k.message("Power", "infy", "Infinite expression 1/0 encountered.");
                    return Some(Expr::sym("ComplexInfinity"));
                }
                return Some(Expr::int(0));
            }
            let mag = num::ib_abs(n);
            let e = match usize::try_from(&mag) {
                Ok(e) => e,
                Err(_) => {
                    k.message("General", "ovfl", "Overflow occurred in computation.");
                    return None;
                }
            };
            let br = num::to_rat(b)?;
            let bits = (br.numerator().bit_len().max(br.denominator().bit_len()) as f64) * e as f64;
            if bits > 4.0e9 {
                k.message("General", "ovfl", "Overflow occurred in computation.");
                return None;
            }
            let pn = br.numerator().pow(e);
            let pd = IBig::from(br.denominator().pow(e));
            Some(if n.is_negative() { num::rat(pd, pn) } else { num::rat(pn, pd) })
        }
        Expr::Rat(r) => {
            if num::is_exact_zero(b) {
                // 0^(p/q): 0 for positive exponents, ComplexInfinity for negative
                if r.numerator().is_negative() {
                    k.message("Power", "infy", "Infinite expression 1/0 encountered.");
                    return Some(Expr::sym("ComplexInfinity"));
                }
                return Some(Expr::int(0));
            }
            if let Expr::Rat(br) = b {
                // (p/q)^x = p^x q^-x
                let p = Expr::Int(br.numerator().clone());
                let q = Expr::Int(IBig::from(br.denominator().clone()));
                return Some(c("Times", vec![c("Power", vec![p, x.clone()]), c("Power", vec![q, num::neg(x)])]));
            }
            let n = match b {
                Expr::Int(i) => i.clone(),
                _ => return None,
            };
            let p = r.numerator().clone();
            let q = IBig::from(r.denominator().clone());
            if n.is_negative() {
                if q == ib(2) && n != ib(-1) {
                    // (-n)^(p/2) = I^p n^(p/2)
                    let pos = Expr::Int(-n);
                    return Some(c("Times", vec![c("Power", vec![Expr::sym("I"), Expr::Int(p)]), c("Power", vec![pos, x.clone()])]));
                }
                if q == ib(2) && n == ib(-1) {
                    // (-1)^(p/2) = I^p
                    return Some(c("Power", vec![Expr::sym("I"), Expr::Int(p)]));
                }
                if n == ib(-1) {
                    // reduce the exponent into (0, 1): (-1)^(4/3) = -(-1)^(1/3)
                    let two = RBig::from(2);
                    let r: RBig = RBig::clone(r);
                    let mut red = r.clone() - RBig::from((r.clone() / two.clone()).floor()) * two;
                    let mut neg = false;
                    if red > RBig::ONE {
                        red -= RBig::ONE;
                        neg = true;
                    }
                    if red == r {
                        return None;
                    }
                    let pw = c("Power", vec![Expr::int(-1), num::mk_rat(red)]);
                    return Some(if neg { c("Times", vec![Expr::int(-1), pw]) } else { pw });
                }
                return None;
            }
            root_power(&n, &p, &q)
        }
        _ => None,
    }
}

/// n^(p/q) for a positive integer n, pulling out perfect powers.
fn root_power(n: &IBig, p: &IBig, q: &IBig) -> Option<Expr> {
    let qq = usize::try_from(q).ok()?;
    // integer part of the exponent (toward zero)
    let w = p / q;
    let r = p - &w * q;
    let rr = usize::try_from(&num::ib_abs(&r)).ok()?;
    let wi = i64::try_from(&w).ok()?;
    let mut outside = RBig::from(1);
    if wi != 0 {
        let m = n.pow(wi.unsigned_abs() as usize);
        outside = if wi > 0 { RBig::from(m) } else { RBig::from_parts_signed(ib(1), m) };
    }
    if rr == 0 {
        return Some(num::mk_rat(outside));
    }
    let fac = crate::builtins::numtheory::factor_for_roots(n);
    let mut out_int = ib(1);
    let mut inside: Vec<(IBig, usize)> = Vec::new();
    for (prime, a) in fac {
        let total = a * rr;
        let o = total / qq;
        let i = total % qq;
        if o > 0 {
            out_int *= prime.pow(o);
        }
        if i > 0 {
            inside.push((prime, i));
        }
    }
    let neg = r.is_negative();
    let out_expr = if neg { num::mk_rat(outside / RBig::from(out_int)) } else { num::mk_rat(outside * RBig::from(out_int)) };
    if inside.is_empty() {
        return Some(out_expr);
    }
    // what is left inside is s^(g/q) where g divides every remaining exponent
    let mut g = 0;
    for (_, i) in &inside {
        g = gcd_usize(g, *i);
    }
    let mut s = ib(1);
    for (prime, i) in &inside {
        s *= prime.pow(i / g);
    }
    let ex_num = if neg { -(g as i64) } else { g as i64 };
    let ex = num::rat(ib(ex_num), ib(qq as i64));
    let root = c("Power", vec![Expr::Int(s), ex]);
    if num::is_exact_one(&out_expr) {
        Some(root)
    } else {
        Some(c("Times", vec![out_expr, root]))
    }
}

fn gcd_usize(a: usize, b: usize) -> usize {
    if b == 0 {
        a
    } else {
        gcd_usize(b, a % b)
    }
}

// ---------------------------------------------------------------------------
// Elementary functions
// ---------------------------------------------------------------------------

fn unary_num(k: &mut Kernel, e: &Expr, f: impl Fn(&Expr) -> Option<Expr>) -> R<Option<Expr>> {
    if !argc(k, e, 1) {
        return Ok(None);
    }
    let x = &e.args()[0];
    if x.is_number() {
        return Ok(f(x));
    }
    Ok(None)
}

fn round_half_even(x: &Expr) -> Option<IBig> {
    let fl = num::floor(x)?;
    let frac = num::sub(x, &Expr::Int(fl.clone()));
    let h = if matches!(x, Expr::Real(_)) { Expr::Real(0.5) } else { half() };
    match num::cmp(&frac, &h)? {
        Ordering::Less => Some(fl),
        Ordering::Greater => Some(fl + ib(1)),
        Ordering::Equal => {
            if (&fl % ib(2)) == ib(0) {
                Some(fl)
            } else {
                Some(fl + ib(1))
            }
        }
    }
}

fn rounding(k: &mut Kernel, e: &Expr, f: impl Fn(&Expr) -> Option<IBig>) -> R<Option<Expr>> {
    if !argc(k, e, 1) {
        return Ok(None);
    }
    let x = &e.args()[0];
    if x.is_number() {
        return Ok(f(x).map(Expr::Int));
    }
    if numeric_q(k, x) {
        let v = to_numeric(k, x)?;
        if let Expr::Real(_) = v {
            return Ok(f(&v).map(Expr::Int));
        }
    }
    Ok(None)
}

fn modulo(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    if e.args().len() == 3 {
        // Mod[m, n, d]: the result lies between d and d + n
        let (m, n, d) = (&e.args()[0], &e.args()[1], &e.args()[2]);
        if !(m.is_number() && n.is_number() && d.is_number()) || num::is_zero(n) {
            return Ok(None);
        }
        let shifted = num::sub(m, d);
        let r = match modulo(k, &Expr::new(e.head(), vec![shifted, n.clone()]))? {
            Some(r) => r,
            None => return Ok(None),
        };
        return Ok(Some(num::add(&r, d)));
    }
    if !argc(k, e, 2) {
        return Ok(None);
    }
    let (m, n) = (&e.args()[0], &e.args()[1]);
    if !(m.is_number() && n.is_number()) {
        return Ok(None);
    }
    if num::is_zero(n) {
        k.message("Mod", "indet", "Indeterminate expression Mod[_, 0] encountered.");
        return Ok(Some(Expr::sym("Indeterminate")));
    }
    if let (Expr::Int(a), Expr::Int(b)) = (m, n) {
        return Ok(Some(Expr::Int(num::floor_divmod(a, b).1)));
    }
    let q = num::div(m, n);
    let fl = Expr::Int(num::floor(&q).unwrap());
    Ok(Some(num::sub(m, &num::mul(n, &fl))))
}

fn quotient(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    if !argc(k, e, 2) {
        return Ok(None);
    }
    let (m, n) = (&e.args()[0], &e.args()[1]);
    if !(m.is_number() && n.is_number()) {
        return Ok(None);
    }
    if num::is_zero(n) {
        k.message("Quotient", "infy", "Infinite expression Quotient[_, 0] encountered.");
        return Ok(Some(Expr::sym("ComplexInfinity")));
    }
    Ok(num::floor(&num::div(m, n)).map(Expr::Int))
}

fn maxmin(k: &mut Kernel, is_max: bool, a: &[Expr]) -> R<Option<Expr>> {
    fn flat(v: &mut Vec<Expr>, e: &Expr) {
        if e.is_list() {
            for x in e.args() {
                flat(v, x);
            }
        } else {
            v.push(e.clone());
        }
    }
    let mut items = Vec::new();
    for x in a {
        flat(&mut items, x);
    }
    // the latest or earliest of some dates
    if !items.is_empty() && items.iter().all(|x| x.has_head("DateObject")) {
        let mut best = items[0].clone();
        for x in &items[1..] {
            match crate::stats::dates::compare(x, &best) {
                Some(std::cmp::Ordering::Greater) if is_max => best = x.clone(),
                Some(std::cmp::Ordering::Less) if !is_max => best = x.clone(),
                Some(_) => {}
                None => return Ok(None),
            }
        }
        return Ok(Some(best));
    }
    if items.is_empty() {
        return Ok(Some(if is_max { c("Times", vec![Expr::int(-1), Expr::sym("Infinity")]) } else { Expr::sym("Infinity") }));
    }
    let mut best: Option<(Expr, f64)> = None;
    let mut others = Vec::new();
    for x in items {
        match nvalue(k, &x)? {
            Some(v) => {
                let better = match &best {
                    None => true,
                    Some((bx, bv)) => {
                        let ord = if x.is_number() && bx.is_number() {
                            num::cmp(&x, bx).unwrap_or(Ordering::Equal)
                        } else {
                            v.partial_cmp(bv).unwrap_or(Ordering::Equal)
                        };
                        if is_max {
                            ord == Ordering::Greater
                        } else {
                            ord == Ordering::Less
                        }
                    }
                };
                if better {
                    best = Some((x, v));
                }
            }
            None => {
                if !others.contains(&x) {
                    others.push(x);
                }
            }
        }
    }
    if others.is_empty() {
        return Ok(best.map(|b| b.0));
    }
    let mut v: Vec<Expr> = best.into_iter().map(|b| b.0).collect();
    v.extend(others);
    if v.len() == 1 {
        return Ok(Some(v.pop().unwrap()));
    }
    v.sort_by(order);
    Ok(Some(c(if is_max { "Max" } else { "Min" }, v)))
}

fn numer_denom(k: &mut Kernel, numer: bool, e: &Expr) -> R<Option<Expr>> {
    if !argc(k, e, 1) {
        return Ok(None);
    }
    let x = &e.args()[0];
    match x {
        Expr::Int(_) | Expr::Real(_) => return Ok(Some(if numer { x.clone() } else { Expr::int(1) })),
        Expr::Rat(r) => {
            return Ok(Some(if numer { Expr::Int(r.numerator().clone()) } else { Expr::Int(IBig::from(r.denominator().clone())) }))
        }
        _ => {}
    }
    let factors: Vec<Expr> = if x.has_head("Times") { x.args().to_vec() } else { vec![x.clone()] };
    let mut nf = Vec::new();
    let mut df = Vec::new();
    for f in factors {
        match &f {
            Expr::Rat(r) => {
                nf.push(Expr::Int(r.numerator().clone()));
                df.push(Expr::Int(IBig::from(r.denominator().clone())));
            }
            _ if f.has_head("Power") && f.args()[1].is_number() && num::is_neg(&f.args()[1]) => {
                df.push(c("Power", vec![f.args()[0].clone(), num::neg(&f.args()[1])]));
            }
            _ => nf.push(f),
        }
    }
    Ok(Some(c("Times", if numer { nf } else { df })))
}

fn log(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    if !argr(k, e, 1, 2) {
        return Ok(None);
    }
    let a = e.args();
    if a.len() == 2 {
        let (b, z) = (&a[0], &a[1]);
        if let (Expr::Int(bi), Expr::Int(zi)) = (b, z) {
            if *bi > ib(1) && *zi > ib(0) {
                let mut p = ib(1);
                let mut n = 0i64;
                while p < *zi {
                    p *= bi;
                    n += 1;
                }
                if p == *zi {
                    return Ok(Some(Expr::int(n)));
                }
            }
        }
        if let (Some(bf), Some(zf)) = (num::num_f64(b), num::num_f64(z)) {
            if matches!(b, Expr::Real(_)) || matches!(z, Expr::Real(_)) {
                return Ok(Some(Expr::Real(zf.ln() / bf.ln())));
            }
        }
        return Ok(Some(c("Times", vec![c("Log", vec![z.clone()]), c("Power", vec![c("Log", vec![b.clone()]), Expr::int(-1)])])));
    }
    let x = &a[0];
    if let Some(z) = machine_complex(x) {
        return Ok(Some(z.ln().expr()));
    }
    if let Expr::Complex(cc) = x {
        // exact: Log[I] = I Pi/2, Log[-I] = -I Pi/2
        if num::is_exact_zero(&cc.0) && (num::is_exact_one(&cc.1) || num::is_exact_one(&num::neg(&cc.1))) {
            let s = if num::is_exact_one(&cc.1) { 1 } else { -1 };
            return Ok(Some(c("Times", vec![num::rat(ib(s), ib(2)), Expr::sym("I"), Expr::sym("Pi")])));
        }
    }
    if let Expr::Int(n) = x {
        // Log[-n] = Log[n] + I Pi
        if num::is_neg(x) {
            return Ok(Some(c("Plus", vec![c("Log", vec![Expr::Int(-n)]), c("Times", vec![Expr::sym("I"), Expr::sym("Pi")])])));
        }
    }
    match x {
        Expr::Real(f) => {
            if *f > 0.0 {
                return Ok(Some(Expr::Real(f.ln())));
            }
            if *f < 0.0 {
                return Ok(Some(c("Plus", vec![Expr::Real((-f).ln()), c("Times", vec![Expr::Real(std::f64::consts::PI), Expr::sym("I")])])));
            }
            return Ok(Some(c("Times", vec![Expr::int(-1), Expr::sym("Infinity")])));
        }
        Expr::Int(i) => {
            if *i == ib(1) {
                return Ok(Some(Expr::int(0)));
            }
            if *i == ib(0) {
                return Ok(Some(c("Times", vec![Expr::int(-1), Expr::sym("Infinity")])));
            }
        }
        Expr::Rat(r)
            if r.numerator() == &ib(1) => {
                return Ok(Some(c("Times", vec![Expr::int(-1), c("Log", vec![Expr::Int(IBig::from(r.denominator().clone()))])])));
            }
        _ => {}
    }
    if x.is_sym("E") {
        return Ok(Some(Expr::int(1)));
    }
    if x.has_head("Power") && x.args()[0].is_sym("E") && x.args()[1].is_number() {
        return Ok(Some(x.args()[1].clone()));
    }
    if x.is_sym("Infinity") {
        return Ok(Some(x.clone()));
    }
    Ok(None)
}

/// Rational multiple of Pi, if the argument is one.
fn pi_multiple(x: &Expr) -> Option<RBig> {
    if num::is_exact_zero(x) {
        return Some(RBig::from(0));
    }
    if x.is_sym("Pi") {
        return Some(RBig::from(1));
    }
    if x.has_head("Times") && x.args().len() == 2 && x.args()[1].is_sym("Pi") {
        return num::to_rat(&x.args()[0]);
    }
    None
}

/// Exact Sin[r Pi] for denominators 1, 2, 3, 4, 6.
fn sin_pi(k: &mut Kernel, r: &RBig) -> R<Option<Expr>> {
    let mut r = r.clone() - RBig::from((r.clone() / RBig::from(2)).floor() * IBig::from(2));
    let mut sign = 1i64;
    if r >= RBig::from(1) {
        r -= RBig::from(1);
        sign = -1;
    }
    let num = r.numerator().clone();
    let den = IBig::from(r.denominator().clone());
    let key = (i64::try_from(&num).unwrap_or(-1), i64::try_from(&den).unwrap_or(-1));
    let h = half();
    let v = match key {
        (0, _) => Expr::int(0),
        (1, 6) | (5, 6) => h,
        (1, 4) | (3, 4) => c("Power", vec![Expr::int(2), num::rat(ib(-1), ib(2))]),
        (1, 3) | (2, 3) => c("Times", vec![h, c("Power", vec![Expr::int(3), half()])]),
        (1, 2) => Expr::int(1),
        _ => return Ok(None),
    };
    let v = if sign < 0 { c("Times", vec![Expr::int(-1), v]) } else { v };
    k.eval(&v).map(Some)
}

fn is_negated(x: &Expr) -> bool {
    (x.is_number() && num::is_neg(x)) || (x.has_head("Times") && x.args()[0].is_number() && num::is_neg(&x.args()[0]))
}

fn trig(k: &mut Kernel, name: &str, e: &Expr) -> R<Option<Expr>> {
    if !argc(k, e, 1) {
        return Ok(None);
    }
    let x = &e.args()[0];
    if let Some(z) = machine_complex(x) {
        let v = match name {
            "Sin" => z.sin(),
            "Cos" => z.cos(),
            "Tan" => z.sin().div(z.cos()),
            "Cot" => z.cos().div(z.sin()),
            "Sec" => Cx::new(1.0, 0.0).div(z.cos()),
            _ => Cx::new(1.0, 0.0).div(z.sin()),
        };
        return Ok(Some(v.expr()));
    }
    if let Expr::Real(f) = x {
        let v = match name {
            "Sin" => f.sin(),
            "Cos" => f.cos(),
            "Tan" => f.tan(),
            "Cot" => 1.0 / f.tan(),
            "Sec" => 1.0 / f.cos(),
            _ => 1.0 / f.sin(),
        };
        return Ok(Some(Expr::Real(v)));
    }
    if let Some(r) = pi_multiple(x) {
        let s = sin_pi(k, &r)?;
        let co = sin_pi(k, &(r.clone() + RBig::from_parts_signed(ib(1), ib(2))))?;
        if let (Some(s), Some(co)) = (s, co) {
            let div = |k: &mut Kernel, a: Expr, b: Expr| -> R<Option<Expr>> {
                if num::is_exact_zero(&b) {
                    return Ok(Some(Expr::sym("ComplexInfinity")));
                }
                k.eval(&c("Times", vec![a, c("Power", vec![b, Expr::int(-1)])])).map(Some)
            };
            return match name {
                "Sin" => Ok(Some(s)),
                "Cos" => Ok(Some(co)),
                "Tan" => div(k, s, co),
                "Cot" => div(k, co, s),
                "Sec" => div(k, Expr::int(1), co),
                _ => div(k, Expr::int(1), s),
            };
        }
    }
    // Sin[30 Degree]: exact when the angle is a multiple of Pi/12 (Sin[7 Degree] stays)
    let deg = if x.is_sym("Degree") {
        Some(RBig::from(1))
    } else if x.has_head("Times") && x.args().len() == 2 && x.args()[1].is_sym("Degree") {
        num::to_rat(&x.args()[0])
    } else {
        None
    };
    if let Some(d) = deg {
        let r = d / RBig::from(180);
        let y = k.eval(&c("Times", vec![num::mk_rat(r), Expr::sym("Pi")]))?;
        if let Some(v) = trig(k, name, &c(name, vec![y]))? {
            if !v.has_head(name) && !(v.has_head("Times") && v.args().iter().any(|f| f.has_head(name))) {
                return Ok(Some(v));
            }
        }
    }
    if is_negated(x) {
        let nx = k.eval(&c("Times", vec![Expr::int(-1), x.clone()]))?;
        let f = c(name, vec![nx]);
        return Ok(Some(if name == "Cos" || name == "Sec" { f } else { c("Times", vec![Expr::int(-1), f]) }));
    }
    Ok(None)
}

fn inverse_trig(k: &mut Kernel, name: &str, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if name == "ArcTan" && a.len() == 2 {
        if let (Some(x), Some(y)) = (num::num_f64(&a[0]), num::num_f64(&a[1])) {
            if matches!(a[0], Expr::Real(_)) || matches!(a[1], Expr::Real(_)) {
                return Ok(Some(Expr::Real(y.atan2(x))));
            }
        }
        // exact: ArcTan[x, y] is the angle of the point (x, y)
        let (x, y) = (&a[0], &a[1]);
        if let (Some(xv), Some(yv)) = (nvalue(k, x)?, nvalue(k, y)?) {
            let pi = Expr::sym("Pi");
            if xv == 0.0 {
                if yv == 0.0 {
                    return Ok(None);
                }
                let s = if yv > 0.0 { 1 } else { -1 };
                return Ok(Some(c("Times", vec![num::rat(ib(s), ib(2)), pi])));
            }
            let base = c("ArcTan", vec![c("Times", vec![y.clone(), c("Power", vec![x.clone(), Expr::int(-1)])])]);
            if xv > 0.0 {
                return Ok(Some(base));
            }
            let shift = if yv >= 0.0 { pi } else { c("Times", vec![Expr::int(-1), pi]) };
            return Ok(Some(c("Plus", vec![base, shift])));
        }
        return Ok(None);
    }
    if !argc(k, e, 1) {
        return Ok(None);
    }
    let x = &a[0];
    if let Some(z) = machine_complex(x) {
        let one = Cx::new(1.0, 0.0);
        let v = match name {
            "Sinh" => Some(z.sinh()),
            "Cosh" => Some(z.cosh()),
            "Tanh" => Some(z.sinh().div(z.cosh())),
            "Coth" => Some(z.cosh().div(z.sinh())),
            "Sech" => Some(one.div(z.cosh())),
            "Csch" => Some(one.div(z.sinh())),
            _ => None,
        };
        if let Some(v) = v {
            return Ok(Some(v.expr()));
        }
    }
    if let Expr::Real(f) = x {
        let v = match name {
            "ArcSin" => f.asin(),
            "ArcCos" => f.acos(),
            "ArcTan" => f.atan(),
            "Sinh" => f.sinh(),
            "Cosh" => f.cosh(),
            "Tanh" => f.tanh(),
            "ArcSinh" => f.asinh(),
            "ArcCosh" => f.acosh(),
            "ArcTanh" => f.atanh(),
            "Coth" => 1.0 / f.tanh(),
            "Sech" => 1.0 / f.cosh(),
            _ => 1.0 / f.sinh(),
        };
        if v.is_nan() {
            return Ok(None);
        }
        return Ok(Some(Expr::Real(v)));
    }
    if num::is_exact_zero(x) {
        return Ok(match name {
            "ArcCos" => Some(c("Times", vec![half(), Expr::sym("Pi")])),
            "Cosh" | "Sech" => Some(Expr::int(1)),
            "Coth" | "Csch" => Some(Expr::sym("ComplexInfinity")),
            "ArcCosh" => Some(c("Times", vec![half(), Expr::sym("I"), Expr::sym("Pi")])),
            _ => Some(Expr::int(0)),
        });
    }
    if name == "ArcSin" || name == "ArcCos" {
        // the angles of the standard triangles
        let table = [
            (c("Times", vec![half(), Expr::int(1)]), 6i64),
            (c("Power", vec![Expr::int(2), num::rat(ib(-1), ib(2))]), 4),
            (c("Times", vec![half(), c("Power", vec![Expr::int(3), half()])]), 3),
        ];
        let neg = is_negated(x);
        let ax = if neg { k.eval(&c("Times", vec![Expr::int(-1), x.clone()]))? } else { x.clone() };
        for (v, d) in table {
            let v = k.eval(&v)?;
            if ax == v {
                // ArcSin[v] = Pi/d, ArcCos[v] = Pi/2 - Pi/d
                let q = if name == "ArcSin" { num::rat(ib(1), ib(d)) } else { num::rat(ib(d - 2), ib(2 * d)) };
                let q = if neg { if name == "ArcSin" { num::rat(ib(-1), ib(d)) } else { num::rat(ib(d + 2), ib(2 * d)) } } else { q };
                return Ok(Some(k.eval(&c("Times", vec![q, Expr::sym("Pi")]))?));
            }
        }
        if name == "ArcCos" && num::is_exact(x) && neg && num::is_exact_one(&ax) {
            return Ok(Some(Expr::sym("Pi")));
        }
    }
    if name == "ArcTan" {
        // ArcTan[Sqrt[3]] = Pi/3, ArcTan[1/Sqrt[3]] = Pi/6
        let sq3 = c("Power", vec![Expr::int(3), half()]);
        let isq3 = c("Power", vec![Expr::int(3), num::rat(ib(-1), ib(2))]);
        if *x == sq3 {
            return Ok(Some(c("Times", vec![num::rat(ib(1), ib(3)), Expr::sym("Pi")])));
        }
        if *x == isq3 {
            return Ok(Some(c("Times", vec![num::rat(ib(1), ib(6)), Expr::sym("Pi")])));
        }
    }
    if matches!(name, "ArcSin" | "ArcTan" | "Sinh" | "Tanh" | "ArcSinh" | "ArcTanh") && is_negated(x) {
        // odd functions
        let nx = k.eval(&c("Times", vec![Expr::int(-1), x.clone()]))?;
        return Ok(Some(c("Times", vec![Expr::int(-1), c(name, vec![nx])])));
    }
    if num::is_exact_one(x) {
        let v = match name {
            "ArcSin" => Some(c("Times", vec![half(), Expr::sym("Pi")])),
            "ArcCos" => Some(Expr::int(0)),
            "ArcTan" => Some(c("Times", vec![num::rat(ib(1), ib(4)), Expr::sym("Pi")])),
            "ArcCosh" => Some(Expr::int(0)),
            "ArcTanh" => Some(Expr::sym("Infinity")),
            _ => None,
        };
        return Ok(v);
    }
    Ok(None)
}

// ---------------------------------------------------------------------------
// Numeric evaluation and comparison
// ---------------------------------------------------------------------------

pub fn numeric_q(k: &Kernel, e: &Expr) -> bool {
    match e {
        Expr::Int(_) | Expr::Rat(_) | Expr::Real(_) | Expr::Complex(_) => true,
        Expr::Sym(_) => constant_value(e).is_some(),
        Expr::Fn(n) => match n.head.sym_name() {
            Some("Root") => n.args.len() == 2 && n.args[0].has_head("Function") && n.args[1].as_i64().is_some(),
            Some(h) => k.attrs(h) & attr::NUMERIC_FUNCTION != 0 && n.args.iter().all(|a| numeric_q(k, a)),
            None => false,
        },
        _ => false,
    }
}

fn numericize(e: &Expr) -> Expr {
    match e {
        Expr::Int(_) | Expr::Rat(_) => Expr::Real(num::num_f64(e).unwrap()),
        Expr::Complex(cc) => num::complex(numericize(&cc.0), numericize(&cc.1)),
        Expr::Sym(_) => match constant_value(e) {
            Some(v) => Expr::Real(v),
            None => e.clone(),
        },
        Expr::Fn(n) => {
            if matches!(n.head.sym_name(), Some("Hold") | Some("HoldForm") | Some("HoldComplete")) {
                return e.clone();
            }
            // association keys stay exact: N[<|1 -> 1/2|>] is <|1 -> 0.5|>
            if n.head.is_sym("Association") {
                return Expr::new(
                    n.head.clone(),
                    n.args
                        .iter()
                        .map(|r| if r.args().len() == 2 { Expr::new(r.head(), vec![r.args()[0].clone(), numericize(&r.args()[1])]) } else { numericize(r) })
                        .collect(),
                );
            }
            // keep exponents like x^2 exact, as Mathematica does
            if n.head.is_sym("Power") && n.args.len() == 2 && matches!(n.args[1], Expr::Int(_)) && !n.args[0].is_number() {
                return Expr::new(n.head.clone(), vec![numericize(&n.args[0]), n.args[1].clone()]);
            }
            Expr::new(n.head.clone(), n.args.iter().map(numericize).collect())
        }
        _ => e.clone(),
    }
}

/// N[e]: machine-precision numeric value.
pub fn to_numeric(k: &mut Kernel, e: &Expr) -> R<Expr> {
    let e = replace_roots(k, e)?;
    let x = numericize(&e);
    k.eval(&x)
}

/// Replace Root[f, j] objects by their numerical values.
fn replace_roots(k: &mut Kernel, e: &Expr) -> R<Expr> {
    match e {
        Expr::Fn(n) => {
            if e.has_head("Root") && n.args.len() == 2 {
                if let Some(j) = n.args[1].as_i64() {
                    if let Some(v) = crate::algebra::solve::root_value(k, &n.args[0], j)? {
                        return Ok(v);
                    }
                }
                return Ok(e.clone());
            }
            if !e.contains_sym("Root") {
                return Ok(e.clone());
            }
            let mut args = Vec::new();
            for a in &n.args {
                args.push(replace_roots(k, a)?);
            }
            Ok(Expr::new(n.head.clone(), args))
        }
        _ => Ok(e.clone()),
    }
}

/// A real-number value for numeric quantities (None if not numeric).
pub fn nvalue(k: &mut Kernel, e: &Expr) -> R<Option<f64>> {
    if let Some(v) = num::num_f64(e) {
        return Ok(Some(v));
    }
    if e.is_sym("Infinity") {
        return Ok(Some(f64::INFINITY));
    }
    if is_neg_infinity(e) {
        return Ok(Some(f64::NEG_INFINITY));
    }
    if numeric_q(k, e) {
        let v = to_numeric(k, e)?;
        return Ok(num::num_f64(&v));
    }
    Ok(None)
}

fn close(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-12 * a.abs().max(b.abs())
}

/// Some(true/false) when equality can be decided.
fn equal_pair(k: &mut Kernel, a: &Expr, b: &Expr) -> R<Option<bool>> {
    if a == b {
        return Ok(Some(true));
    }
    if a.is_numeric_atom() && b.is_numeric_atom() && (num::is_complex(a) || num::is_complex(b)) {
        let (ar, ai) = num::parts(a);
        let (br, bi) = num::parts(b);
        let re = equal_pair(k, &ar, &br)?;
        let im = equal_pair(k, &ai, &bi)?;
        return Ok(Some(re == Some(true) && im == Some(true)));
    }
    if a.is_number() && b.is_number() {
        if num::is_exact(a) && num::is_exact(b) {
            return Ok(Some(false));
        }
        return Ok(Some(close(num::num_f64(a).unwrap(), num::num_f64(b).unwrap())));
    }
    if let (Expr::Str(_), Expr::Str(_)) = (a, b) {
        return Ok(Some(false));
    }
    if (matches!(a, Expr::Str(_)) && b.is_number()) || (a.is_number() && matches!(b, Expr::Str(_))) {
        return Ok(Some(false));
    }
    if a.is_list() && b.is_list() {
        if a.args().len() != b.args().len() {
            return Ok(Some(false));
        }
        let mut all = true;
        for (x, y) in a.args().iter().zip(b.args()) {
            match equal_pair(k, x, y)? {
                Some(false) => return Ok(Some(false)),
                Some(true) => {}
                None => all = false,
            }
        }
        return Ok(if all { Some(true) } else { None });
    }
    if numeric_q(k, a) && numeric_q(k, b) {
        if let (Some(x), Some(y)) = (nvalue(k, a)?, nvalue(k, b)?) {
            return Ok(Some(close(x, y)));
        }
    }
    if (a.is_true() || a.is_false()) && (b.is_true() || b.is_false()) {
        return Ok(Some(false));
    }
    Ok(None)
}

fn equal(k: &mut Kernel, is_equal: bool, a: &[Expr]) -> R<Option<Expr>> {
    if a.len() < 2 {
        return Ok(Some(Expr::tru()));
    }
    let mut undecided = false;
    if is_equal {
        for w in a.windows(2) {
            match equal_pair(k, &w[0], &w[1])? {
                Some(false) => return Ok(Some(Expr::fals())),
                Some(true) => {}
                None => undecided = true,
            }
        }
    } else {
        // Unequal: all pairs distinct
        for i in 0..a.len() {
            for j in i + 1..a.len() {
                match equal_pair(k, &a[i], &a[j])? {
                    Some(true) => return Ok(Some(Expr::fals())),
                    Some(false) => {}
                    None => undecided = true,
                }
            }
        }
    }
    Ok(if undecided { None } else { Some(Expr::tru()) })
}

fn inequality(k: &mut Kernel, name: &str, a: &[Expr]) -> R<Option<Expr>> {
    if a.len() < 2 {
        return Ok(Some(Expr::tru()));
    }
    let ok = |o: Ordering| match name {
        "Less" => o == Ordering::Less,
        "Greater" => o == Ordering::Greater,
        "LessEqual" => o != Ordering::Greater,
        _ => o != Ordering::Less,
    };
    for w in a.windows(2) {
        let o = if w[0].is_number() && w[1].is_number() {
            num::cmp(&w[0], &w[1])
        } else if let Some(o) = crate::stats::dates::compare(&w[0], &w[1]) {
            Some(o)
        } else {
            match (nvalue(k, &w[0])?, nvalue(k, &w[1])?) {
                (Some(x), Some(y)) => x.partial_cmp(&y),
                _ => return Ok(None),
            }
        };
        match o {
            Some(o) => {
                if !ok(o) {
                    return Ok(Some(Expr::fals()));
                }
            }
            None => return Ok(None),
        }
    }
    Ok(Some(Expr::tru()))
}

/// Complex powers: exact for integer exponents, machine numbers otherwise.
fn complex_power(b: &Expr, x: &Expr) -> Option<Expr> {
    if let Expr::Int(n) = x {
        let mut e = num::ib_to_i64(n)?;
        if e.unsigned_abs() > 100_000 {
            return None;
        }
        let neg = e < 0;
        e = e.abs();
        let mut base = b.clone();
        let mut r = Expr::int(1);
        while e > 0 {
            if e & 1 == 1 {
                r = num::mul(&r, &base);
            }
            base = num::mul(&base, &base);
            e >>= 1;
        }
        return Some(if neg { num::div(&Expr::int(1), &r) } else { r });
    }
    let machine = |e: &Expr| matches!(e, Expr::Real(_)) || matches!(e, Expr::Complex(cc) if matches!(cc.0, Expr::Real(_)));
    if !machine(b) && !machine(x) {
        return None;
    }
    let (br, bi) = num::to_c64(b)?;
    let (xr, xi) = num::to_c64(x)?;
    if br == 0.0 && bi == 0.0 {
        return Some(Expr::Real(0.0));
    }
    // b^x = exp(x log b)
    let lr = br.hypot(bi).ln();
    let li = bi.atan2(br);
    let er = xr * lr - xi * li;
    let ei = xr * li + xi * lr;
    let m = er.exp();
    let (mut zr, mut zi) = (m * ei.cos(), m * ei.sin());
    // rounding noise: Sqrt[-2.] is 0. + 1.41421 I
    if zr.abs() < 1e-15 * zi.abs() {
        zr = 0.0;
    }
    if zi.abs() < 1e-15 * zr.abs() {
        zi = 0.0;
    }
    Some(num::complex(Expr::Real(zr), Expr::Real(zi)))
}

/// Minimal complex arithmetic for machine-precision function values.
#[derive(Clone, Copy)]
struct Cx {
    re: f64,
    im: f64,
}

impl Cx {
    fn new(re: f64, im: f64) -> Cx {
        Cx { re, im }
    }
    fn div(self, o: Cx) -> Cx {
        let d = o.re * o.re + o.im * o.im;
        Cx::new((self.re * o.re + self.im * o.im) / d, (self.im * o.re - self.re * o.im) / d)
    }
    fn sin(self) -> Cx {
        Cx::new(self.re.sin() * self.im.cosh(), self.re.cos() * self.im.sinh())
    }
    fn cos(self) -> Cx {
        Cx::new(self.re.cos() * self.im.cosh(), -self.re.sin() * self.im.sinh())
    }
    fn sinh(self) -> Cx {
        Cx::new(self.re.sinh() * self.im.cos(), self.re.cosh() * self.im.sin())
    }
    fn cosh(self) -> Cx {
        Cx::new(self.re.cosh() * self.im.cos(), self.re.sinh() * self.im.sin())
    }
    fn ln(self) -> Cx {
        Cx::new(self.re.hypot(self.im).ln(), self.im.atan2(self.re))
    }
    fn expr(self) -> Expr {
        num::complex(Expr::Real(self.re), Expr::Real(self.im))
    }
}

/// A complex number with machine-precision parts.
fn machine_complex(e: &Expr) -> Option<Cx> {
    match e {
        Expr::Complex(cc) if matches!(cc.0, Expr::Real(_)) => {
            let (re, im) = num::to_c64(e)?;
            Some(Cx::new(re, im))
        }
        _ => None,
    }
}

/// A numeric quantity with no imaginary unit anywhere in it, whose value is
/// real (so Sqrt[-2] does not count).
fn real_numeric(k: &mut Kernel, e: &Expr) -> bool {
    fn has_i(e: &Expr) -> bool {
        match e {
            Expr::Complex(_) => true,
            Expr::Sym(s) => &**s == "I",
            Expr::Fn(n) => has_i(&n.head) || n.args.iter().any(has_i),
            _ => false,
        }
    }
    if has_i(e) || !numeric_q(k, e) {
        return false;
    }
    k.quiet += 1;
    let v = to_numeric(k, e);
    k.quiet -= 1;
    matches!(v, Ok(Expr::Real(_)) | Ok(Expr::Int(_)) | Ok(Expr::Rat(_)))
}

/// Chop: approximate numbers smaller than d in magnitude become exact 0,
/// throughout an expression (and separately in real and imaginary parts).
fn chop(e: &Expr, d: f64) -> Expr {
    match e {
        Expr::Real(x) if x.abs() < d => Expr::int(0),
        Expr::Complex(z) => num::complex(chop(&z.0, d), chop(&z.1, d)),
        Expr::Fn(n) => Expr::new(n.head.clone(), n.args.iter().map(|x| chop(x, d)).collect()),
        _ => e.clone(),
    }
}
