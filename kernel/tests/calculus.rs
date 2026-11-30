//! Round three: complex numbers, series, limits, integrals and sums.
//! Integrals, limits, series and sums were cross-checked against SymPy.

use lemma_kernel::{Kernel, Output};
use std::cell::RefCell;
use std::rc::Rc;

struct Session {
    k: Kernel,
    log: Rc<RefCell<Vec<Output>>>,
}

impl Session {
    fn new() -> Session {
        let log = Rc::new(RefCell::new(Vec::new()));
        let l2 = log.clone();
        Session { k: Kernel::new(Box::new(move |o| l2.borrow_mut().push(o))), log }
    }
    fn run(&mut self, src: &str) -> (Vec<String>, Vec<String>) {
        self.log.borrow_mut().clear();
        self.k.run_cell(src);
        let mut res = Vec::new();
        let mut other = Vec::new();
        for o in self.log.borrow().iter() {
            match o {
                Output::Result { text, .. } => res.push(text.clone()),
                Output::Print(t) | Output::Message(t) => other.push(t.clone()),
            }
        }
        (res, other)
    }
    fn check(&mut self, cases: &[(&str, &str)]) {
        for (input, want) in cases {
            let (res, other) = self.run(input);
            assert_eq!(res.join("\n"), *want, "\n  input: {}\n  messages: {:?}", input, other);
        }
    }
}

#[test]
fn complex_numbers() {
    let mut s = Session::new();
    s.check(&[
        ("(1 + I) (2 - I)", "3 + I"),
        ("(3 + 4 I)/(1 - 2 I)", "-1 + 2 I"),
        ("Abs[3 + 4 I]", "5"),
        ("Conjugate[2 - 5 I]", "2 + 5 I"),
        ("Re[(1 + I)^5]", "-4"),
        ("Arg[1 + I]", "Pi/4"),
        ("E^(I Pi)", "-1"),
        ("Sqrt[-4]", "2 I"),
        ("I^2", "-1"),
        ("N[Exp[I]]", "0.540302 + 0.841471 I"),
        ("Log[-1]", "I Pi"),
        ("Solve[x^2 + x + 1 == 0, x]", "{{x -> -1/2 - (I Sqrt[3])/2}, {x -> -1/2 + (I Sqrt[3])/2}}"),
    ]);
}

#[test]
fn series() {
    let mut s = Session::new();
    s.check(&[
        ("Series[Exp[x], {x, 0, 5}]", "1 + x + x^2/2 + x^3/6 + x^4/24 + x^5/120 + O[x]^6"),
        ("Series[Tan[x], {x, 0, 7}]", "x + x^3/3 + (2 x^5)/15 + (17 x^7)/315 + O[x]^8"),
        ("Series[x/(E^x - 1), {x, 0, 6}]", "1 - x/2 + x^2/12 - x^4/720 + x^6/30240 + O[x]^7"),
        ("Series[Sin[x]/x^3, {x, 0, 2}]", "1/x^2 - 1/6 + x^2/120 + O[x]^3"),
        ("Series[Log[x], {x, 1, 3}]", "(x - 1) - (x - 1)^2/2 + (x - 1)^3/3 + O[x - 1]^4"),
        ("Series[Sin[x], {x, Pi, 3}]", "-(x - Pi) + (x - Pi)^3/6 + O[x - Pi]^4"),
        ("Normal[Series[Cos[x], {x, 0, 4}]]", "1 - x^2/2 + x^4/24"),
    ]);
}

#[test]
fn limits() {
    let mut s = Session::new();
    s.check(&[
        ("Limit[Sin[x]/x, x -> 0]", "1"),
        ("Limit[(1 + 1/x)^x, x -> Infinity]", "E"),
        ("Limit[(1 - Cos[x])/x^2, x -> 0]", "1/2"),
        ("Limit[1/x, x -> 0, Direction -> \"FromAbove\"]", "Infinity"),
        ("Limit[1/x, x -> 0, Direction -> \"FromBelow\"]", "-Infinity"),
        ("Limit[x Log[x], x -> 0]", "0"),
        ("Limit[x^x, x -> 0]", "1"),
        ("Limit[x^5/E^x, x -> Infinity]", "0"),
        ("Limit[Sqrt[x^2 + 3 x] - x, x -> Infinity]", "3/2"),
    ]);
}

#[test]
fn indefinite_integrals() {
    let mut s = Session::new();
    s.check(&[
        ("Integrate[x^2, x]", "x^3/3"),
        ("Integrate[x E^x, x]", "E^x (-1 + x)"),
        ("Integrate[Log[x], x]", "x (-1 + Log[x])"),
        ("Integrate[1/(x^2 - 1), x]", "(Log[-1 + x] - Log[1 + x])/2"),
        ("Integrate[1/(1 + x^2), x]", "ArcTan[x]"),
        ("Integrate[Sin[x]^2, x]", "(x - Cos[x] Sin[x])/2"),
        ("Integrate[x Cos[x], x]", "Cos[x] + x Sin[x]"),
        ("Integrate[E^x Sin[x], x]", "(E^x (-Cos[x] + Sin[x]))/2"),
        ("Integrate[1/Sqrt[1 - x^2], x]", "ArcSin[x]"),
        ("Integrate[x E^(x^2), x]", "E^x^2/2"),
    ]);
}

#[test]
fn definite_integrals() {
    let mut s = Session::new();
    s.check(&[
        ("Integrate[x^2, {x, 0, 1}]", "1/3"),
        ("Integrate[Sin[x], {x, 0, Pi}]", "2"),
        ("Integrate[E^(-x), {x, 0, Infinity}]", "1"),
        ("Integrate[1/(1 + x^2), {x, -Infinity, Infinity}]", "Pi"),
        ("Integrate[1/x, {x, -1, 1}]", "Integrate[1/x, {x, -1, 1}]"),
        ("Integrate[x y, {x, 0, 1}, {y, 0, 2}]", "1"),
        ("NIntegrate[E^(-x^2), {x, -Infinity, Infinity}]", "1.77245"),
        ("NIntegrate[Sin[x]/x, {x, 1, 2}]", "0.65933"),
    ]);
}

#[test]
fn sums() {
    let mut s = Session::new();
    s.check(&[
        ("Sum[i, {i, 1, n}]", "(n (1 + n))/2"),
        ("Sum[i^2, {i, 1, n}]", "(n (1 + n) (1 + 2 n))/6"),
        ("Sum[2 i + 1, {i, 0, n}]", "(1 + n)^2"),
        ("Sum[1/2^i, {i, 0, Infinity}]", "2"),
        ("Sum[1/i^2, {i, 1, Infinity}]", "Pi^2/6"),
        ("Sum[1/i^4, {i, 1, Infinity}]", "Pi^4/90"),
        ("Sum[1/(i (i + 1)), {i, 1, Infinity}]", "1"),
        ("Sum[1/i!, {i, 0, Infinity}]", "E"),
        ("Sum[x^i, {i, 0, n}]", "(-1 + x^(1 + n))/(-1 + x)"),
        ("Zeta[2]", "Pi^2/6"),
        ("BernoulliB[10]", "5/66"),
        ("HarmonicNumber[10]", "7381/2520"),
        ("N[Zeta[3]]", "1.20206"),
    ]);
}
