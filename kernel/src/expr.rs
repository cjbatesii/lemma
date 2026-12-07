//! The expression type. Everything in Lemma is an atom (number, string,
//! symbol) or a normal expression `head[arg1, arg2, ...]`.

use crate::num::{self, IBig, RBig};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// A fast hash for the kernel's own tables (FxHash, as in rustc). The
/// standard SipHash guards against crafted keys from an attacker, which a
/// local kernel's symbol tables don't face, and costs a third of the time of
/// a per-row formula.
#[derive(Default, Clone, Copy)]
pub struct FxHasher {
    hash: u64,
}

const FX_SEED: u64 = 0x51_7c_c1_b7_27_22_0a_95;

impl FxHasher {
    #[inline]
    fn add(&mut self, word: u64) {
        self.hash = (self.hash.rotate_left(5) ^ word).wrapping_mul(FX_SEED);
    }
}

impl Hasher for FxHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            self.add(u64::from_le_bytes(c.try_into().unwrap()));
        }
        let rest = chunks.remainder();
        if !rest.is_empty() {
            let mut buf = [0u8; 8];
            buf[..rest.len()].copy_from_slice(rest);
            self.add(u64::from_le_bytes(buf));
        }
    }
    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.add(i as u64);
    }
    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.add(i);
    }
    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.add(i as u64);
    }
    #[inline]
    fn finish(&self) -> u64 {
        self.hash
    }
}

pub type FxBuild = std::hash::BuildHasherDefault<FxHasher>;
pub type FxHashMap<K, V> = HashMap<K, V, FxBuild>;

thread_local! {
    static INTERN: RefCell<FxHashMap<String, Rc<str>>> = RefCell::new(FxHashMap::default());
}

/// Interned symbol names, so equal symbols usually share one allocation.
pub fn intern(s: &str) -> Rc<str> {
    INTERN.with(|m| {
        let mut m = m.borrow_mut();
        if let Some(r) = m.get(s) {
            return r.clone();
        }
        let r: Rc<str> = Rc::from(s);
        m.insert(s.to_string(), r.clone());
        r
    })
}

#[derive(Clone, Debug)]
pub enum Expr {
    Int(IBig),
    Rat(Rc<RBig>),
    Real(f64),
    /// a + b I with real number parts (both exact, or both machine), b nonzero
    Complex(Rc<(Expr, Expr)>),
    Str(Rc<str>),
    Sym(Rc<str>),
    Fn(Rc<Normal>),
}

#[derive(Debug)]
pub struct Normal {
    pub head: Expr,
    pub args: Vec<Expr>,
}

impl Expr {
    pub fn sym(s: &str) -> Expr {
        Expr::Sym(intern(s))
    }
    pub fn int(i: i64) -> Expr {
        Expr::Int(IBig::from(i))
    }
    pub fn string(s: &str) -> Expr {
        Expr::Str(Rc::from(s))
    }
    pub fn new(head: Expr, args: Vec<Expr>) -> Expr {
        Expr::Fn(Rc::new(Normal { head, args }))
    }
    pub fn call(head: &str, args: Vec<Expr>) -> Expr {
        Expr::new(Expr::sym(head), args)
    }
    pub fn list(v: Vec<Expr>) -> Expr {
        Expr::call("List", v)
    }
    pub fn null() -> Expr {
        Expr::sym("Null")
    }
    pub fn tru() -> Expr {
        Expr::sym("True")
    }
    pub fn fals() -> Expr {
        Expr::sym("False")
    }
    pub fn boolean(b: bool) -> Expr {
        if b {
            Expr::tru()
        } else {
            Expr::fals()
        }
    }

    pub fn is_sym(&self, n: &str) -> bool {
        matches!(self, Expr::Sym(s) if &**s == n)
    }
    pub fn sym_name(&self) -> Option<&str> {
        match self {
            Expr::Sym(s) => Some(s),
            _ => None,
        }
    }
    /// Name of the head symbol of a normal expression.
    pub fn head_name(&self) -> Option<&str> {
        match self {
            Expr::Fn(n) => n.head.sym_name(),
            _ => None,
        }
    }
    pub fn has_head(&self, h: &str) -> bool {
        self.head_name() == Some(h)
    }
    pub fn args(&self) -> &[Expr] {
        match self {
            Expr::Fn(n) => &n.args,
            _ => &[],
        }
    }
    pub fn head(&self) -> Expr {
        match self {
            Expr::Int(_) => Expr::sym("Integer"),
            Expr::Rat(_) => Expr::sym("Rational"),
            Expr::Real(_) => Expr::sym("Real"),
            Expr::Complex(_) => Expr::sym("Complex"),
            Expr::Str(_) => Expr::sym("String"),
            Expr::Sym(_) => Expr::sym("Symbol"),
            Expr::Fn(n) => n.head.clone(),
        }
    }
    pub fn is_atom(&self) -> bool {
        !matches!(self, Expr::Fn(_))
    }
    /// Real or complex number.
    pub fn is_numeric_atom(&self) -> bool {
        self.is_number() || matches!(self, Expr::Complex(_))
    }
    /// Real number (integer, rational or machine real).
    pub fn is_number(&self) -> bool {
        matches!(self, Expr::Int(_) | Expr::Rat(_) | Expr::Real(_))
    }
    pub fn is_true(&self) -> bool {
        self.is_sym("True")
    }
    pub fn is_false(&self) -> bool {
        self.is_sym("False")
    }
    pub fn is_null(&self) -> bool {
        self.is_sym("Null")
    }
    pub fn is_list(&self) -> bool {
        self.has_head("List")
    }
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Expr::Int(i) => num::ib_to_i64(i),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Expr::Str(s) => Some(s),
            _ => None,
        }
    }
    /// Same head, new arguments.
    pub fn with_args(&self, args: Vec<Expr>) -> Expr {
        Expr::new(self.head(), args)
    }
    /// Does `sub` occur anywhere in this expression (including itself)?
    pub fn contains(&self, sub: &Expr) -> bool {
        if self == sub {
            return true;
        }
        match self {
            Expr::Fn(n) => n.head.contains(sub) || n.args.iter().any(|a| a.contains(sub)),
            _ => false,
        }
    }
    pub fn contains_sym(&self, name: &str) -> bool {
        match self {
            Expr::Sym(s) => &**s == name,
            Expr::Fn(n) => n.head.contains_sym(name) || n.args.iter().any(|a| a.contains_sym(name)),
            _ => false,
        }
    }
}

impl PartialEq for Expr {
    fn eq(&self, other: &Expr) -> bool {
        match (self, other) {
            (Expr::Int(a), Expr::Int(b)) => a == b,
            (Expr::Rat(a), Expr::Rat(b)) => a == b,
            (Expr::Real(a), Expr::Real(b)) => a == b || (a.is_nan() && b.is_nan()),
            (Expr::Complex(a), Expr::Complex(b)) => a.0 == b.0 && a.1 == b.1,
            (Expr::Str(a), Expr::Str(b)) => a == b,
            (Expr::Sym(a), Expr::Sym(b)) => Rc::ptr_eq(a, b) || a == b,
            (Expr::Fn(a), Expr::Fn(b)) => {
                Rc::ptr_eq(a, b) || (a.args.len() == b.args.len() && a.head == b.head && a.args == b.args)
            }
            _ => false,
        }
    }
}
impl Eq for Expr {}

impl Hash for Expr {
    fn hash<H: Hasher>(&self, h: &mut H) {
        match self {
            Expr::Int(i) => {
                0u8.hash(h);
                i.hash(h)
            }
            Expr::Rat(r) => {
                1u8.hash(h);
                r.numerator().hash(h);
                r.denominator().hash(h)
            }
            Expr::Real(f) => {
                2u8.hash(h);
                // equal reals hash alike: 0.0 and -0.0 are equal, and so are NaNs
                let canonical = if *f == 0.0 { 0.0f64 } else if f.is_nan() { f64::NAN } else { *f };
                canonical.to_bits().hash(h)
            }
            Expr::Str(s) => {
                3u8.hash(h);
                s.hash(h)
            }
            Expr::Complex(c) => {
                6u8.hash(h);
                c.0.hash(h);
                c.1.hash(h)
            }
            Expr::Sym(s) => {
                4u8.hash(h);
                s.hash(h)
            }
            Expr::Fn(n) => {
                5u8.hash(h);
                n.head.hash(h);
                n.args.len().hash(h);
                for a in &n.args {
                    a.hash(h);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Canonical order
// ---------------------------------------------------------------------------

/// Compare names the way Mathematica sorts symbols and strings:
/// alphabetical ignoring case, lower case first on ties.
pub fn name_order(a: &str, b: &str) -> Ordering {
    let la: Vec<_> = a.chars().map(|c| (c.to_lowercase().next().unwrap_or(c), c.is_uppercase())).collect();
    let lb: Vec<_> = b.chars().map(|c| (c.to_lowercase().next().unwrap_or(c), c.is_uppercase())).collect();
    for (x, y) in la.iter().zip(lb.iter()) {
        let c = x.0.cmp(&y.0);
        if c != Ordering::Equal {
            return c;
        }
    }
    let c = la.len().cmp(&lb.len());
    if c != Ordering::Equal {
        return c;
    }
    for (x, y) in la.iter().zip(lb.iter()) {
        let c = x.1.cmp(&y.1);
        if c != Ordering::Equal {
            return c;
        }
    }
    Ordering::Equal
}

fn class(e: &Expr) -> u8 {
    match e {
        Expr::Int(_) | Expr::Rat(_) | Expr::Real(_) | Expr::Complex(_) => 0,
        Expr::Str(_) => 1,
        _ => 2,
    }
}

fn number_order(a: &Expr, b: &Expr) -> Ordering {
    if matches!(a, Expr::Complex(_)) || matches!(b, Expr::Complex(_)) {
        let (ar, ai) = num::parts(a);
        let (br, bi) = num::parts(b);
        let c = number_order(&ar, &br);
        return if c != Ordering::Equal { c } else { number_order(&ai, &bi) };
    }
    match num::cmp(a, b) {
        Some(Ordering::Equal) | None => {
            let r = |e: &Expr| match e {
                Expr::Int(_) => 0,
                Expr::Rat(_) => 1,
                _ => 2,
            };
            r(a).cmp(&r(b))
        }
        Some(o) => o,
    }
}

/// Split a term into numeric coefficient and list of (base, exponent) factors.
fn monomial(e: &Expr) -> (Option<&Expr>, Vec<(&Expr, Option<&Expr>)>) {
    let mut coef = None;
    let mut fs = Vec::new();
    let factors: &[Expr] = if e.has_head("Times") { e.args() } else { std::slice::from_ref(e) };
    for f in factors {
        if f.is_numeric_atom() && coef.is_none() && fs.is_empty() {
            coef = Some(f);
            continue;
        }
        if f.has_head("Power") && f.args().len() == 2 {
            fs.push((&f.args()[0], Some(&f.args()[1])));
        } else {
            fs.push((f, None));
        }
    }
    (coef, fs)
}

/// Order of "bases": numbers < I < strings < symbols < normal expressions,
/// except that a sum is placed by its first term: (a + b) x but x (y + z).
fn base_order(a: &Expr, b: &Expr) -> Ordering {
    let ai = a.is_sym("I");
    let bi = b.is_sym("I");
    if ai || bi {
        if ai && bi {
            return Ordering::Equal;
        }
        // I behaves like a number: I Sqrt[3], I x
        return if ai { Ordering::Less } else { Ordering::Greater };
    }
    // sums compare by their terms from the highest down, like monomials:
    // (a + b) x, x (1 + x), (1 + x) (1 - x + x^2)
    let a_sum = a.has_head("Plus") && !a.args().is_empty();
    let b_sum = b.has_head("Plus") && !b.args().is_empty();
    if a_sum && b_sum {
        let (x, y) = (a.args(), b.args());
        for (p, q) in x.iter().rev().zip(y.iter().rev()) {
            let c = order(p, q);
            if c != Ordering::Equal {
                return c;
            }
        }
        return x.len().cmp(&y.len());
    }
    if a_sum != b_sum && !a.is_number() && !b.is_number() {
        if a_sum {
            let c = order(a.args().last().unwrap(), b);
            return if c == Ordering::Equal { Ordering::Greater } else { c };
        }
        let c = order(a, b.args().last().unwrap());
        return if c == Ordering::Equal { Ordering::Less } else { c };
    }
    match (a, b) {
        (Expr::Sym(x), Expr::Sym(y)) => name_order(x, y),
        (Expr::Fn(x), Expr::Fn(y)) => {
            let c = order(&x.head, &y.head);
            if c != Ordering::Equal {
                return c;
            }
            for (p, q) in x.args.iter().zip(y.args.iter()) {
                let c = order(p, q);
                if c != Ordering::Equal {
                    return c;
                }
            }
            x.args.len().cmp(&y.args.len())
        }
        _ => {
            let r = |e: &Expr| match e {
                Expr::Int(_) | Expr::Rat(_) | Expr::Real(_) | Expr::Complex(_) => 0,
                Expr::Str(_) => 1,
                Expr::Sym(_) => 2,
                Expr::Fn(_) => 3,
            };
            let c = r(a).cmp(&r(b));
            if c != Ordering::Equal {
                c
            } else if a.is_numeric_atom() {
                number_order(a, b)
            } else if let (Expr::Str(x), Expr::Str(y)) = (a, b) {
                name_order(x, y)
            } else {
                Ordering::Equal
            }
        }
    }
}

fn exp_order(a: Option<&Expr>, b: Option<&Expr>) -> Ordering {
    let one = Expr::int(1);
    let a = a.unwrap_or(&one);
    let b = b.unwrap_or(&one);
    if a.is_numeric_atom() && b.is_numeric_atom() {
        number_order(a, b)
    } else {
        order(a, b)
    }
}

/// Mathematica-like canonical order, used by Orderless functions and Sort.
/// Polynomial terms come out in the familiar order: 1 + x + x^2 + y + x y.
pub fn order(a: &Expr, b: &Expr) -> Ordering {
    let (ca, cb) = (class(a), class(b));
    if ca != cb {
        return ca.cmp(&cb);
    }
    match ca {
        0 => return number_order(a, b),
        1 => return name_order(a.as_str().unwrap(), b.as_str().unwrap()),
        _ => {}
    }
    let (ka, fa) = monomial(a);
    let (kb, fb) = monomial(b);
    // reverse-lexicographic comparison from the highest base down
    let (mut i, mut j) = (fa.len(), fb.len());
    while i > 0 && j > 0 {
        let (ba, ea) = fa[i - 1];
        let (bb, eb) = fb[j - 1];
        let c = base_order(ba, bb);
        if c != Ordering::Equal {
            return c;
        }
        let c = exp_order(ea, eb);
        if c != Ordering::Equal {
            return c;
        }
        i -= 1;
        j -= 1;
    }
    let c = i.cmp(&j);
    if c != Ordering::Equal {
        return c;
    }
    match (ka, kb) {
        (Some(x), Some(y)) => {
            let c = number_order(x, y);
            if c != Ordering::Equal {
                return c;
            }
        }
        (None, Some(y)) => {
            let c = number_order(&Expr::int(1), y);
            if c != Ordering::Equal {
                return c;
            }
        }
        (Some(x), None) => {
            let c = number_order(x, &Expr::int(1));
            if c != Ordering::Equal {
                return c;
            }
        }
        _ => {}
    }
    // fall back to a structural comparison so the order is total
    match (a, b) {
        (Expr::Fn(x), Expr::Fn(y)) => {
            let c = order(&x.head, &y.head);
            if c != Ordering::Equal {
                return c;
            }
            let c = x.args.len().cmp(&y.args.len());
            if c != Ordering::Equal {
                return c;
            }
            for (p, q) in x.args.iter().zip(y.args.iter()) {
                let c = order(p, q);
                if c != Ordering::Equal {
                    return c;
                }
            }
            Ordering::Equal
        }
        (Expr::Sym(_), Expr::Fn(_)) => Ordering::Less,
        (Expr::Fn(_), Expr::Sym(_)) => Ordering::Greater,
        _ => Ordering::Equal,
    }
}
