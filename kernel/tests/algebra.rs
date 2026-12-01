//! Round two: algebra, calculus and equation solving.
//! Expected values were checked against SymPy (factorisations, derivatives
//! and roots) where they are not obvious by hand.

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

fn check(cases: &[(&str, &str)]) {
    Session::new().check(cases);
}

#[test]
fn expand() {
    check(&[
        ("Expand[(x + 1)^3]", "1 + 3 x + 3 x^2 + x^3"),
        ("Expand[(x + y)^2 (x - y)]", "x^3 + x^2 y - x y^2 - y^3"),
        ("Expand[(1 + I)^2]", "2 I"),
        ("Expand[(x + 1)^2/(x - 1)]", "1/(-1 + x) + (2 x)/(-1 + x) + x^2/(-1 + x)"),
        ("Expand[Sin[(x + 1)^2]]", "Sin[(1 + x)^2]"),
        ("ExpandAll[Sin[(x + 1)^2]]", "Sin[1 + 2 x + x^2]"),
        ("Expand[(a + b)^2 == c]", "a^2 + 2 a b + b^2 == c"),
        ("Length[Expand[(x + y + z)^20]]", "231"),
        ("Expand[0]", "0"),
    ]);
}

#[test]
fn factor() {
    check(&[
        ("Factor[x^2 - 1]", "(-1 + x) (1 + x)"),
        ("Factor[1 - x^2]", "-((-1 + x) (1 + x))"),
        ("Factor[x^4 - 1]", "(-1 + x) (1 + x) (1 + x^2)"),
        ("Factor[x^3 - 6 x^2 + 11 x - 6]", "(-3 + x) (-2 + x) (-1 + x)"),
        ("Factor[2 x^2 + 4 x + 2]", "2 (1 + x)^2"),
        ("Factor[x^6 - 1]", "(-1 + x) (1 + x) (1 - x + x^2) (1 + x + x^2)"),
        ("Factor[6 x^2 - x - 2]", "(1 + 2 x) (-2 + 3 x)"),
        ("Factor[x^4 + 4]", "(2 - 2 x + x^2) (2 + 2 x + x^2)"),
        ("Factor[x^2 + 1]", "1 + x^2"),
        // irreducible, but splits modulo every prime
        ("Factor[x^4 - 10 x^2 + 1]", "1 - 10 x^2 + x^4"),
        ("Factor[x^2 - y^2]", "(x - y) (x + y)"),
        ("Factor[x^3 + y^3]", "(x + y) (x^2 - x y + y^2)"),
        ("Factor[a x + a y]", "a (x + y)"),
        ("Factor[x^2 + 2 x y + y^2]", "(x + y)^2"),
        ("Factor[(x^2 - 1)/(x^2 + 2 x + 1)]", "(-1 + x)/(1 + x)"),
        ("Factor[Sin[x]^2 - 1]", "(-1 + Sin[x]) (1 + Sin[x])"),
        ("Factor[12]", "12"),
        ("FactorList[2 x^2 - 2]", "{{2, 1}, {-1 + x, 1}, {1 + x, 1}}"),
        ("Length[FactorList[x^60 - 1]] - 1", "12"),
    ]);
}

#[test]
fn rational_functions() {
    check(&[
        ("Together[1/x + 1/y]", "(x + y)/(x y)"),
        ("Together[1/(x + 1) + 1/(x - 1)]", "(2 x)/((-1 + x) (1 + x))"),
        ("Together[x/2 + 1/3]", "(2 + 3 x)/6"),
        ("Together[(x^2 - 1)/(x - 1)]", "1 + x"),
        ("Cancel[(x^2 - 1)/(x - 1) + 1/x]", "1 + 1/x + x"),
        ("Apart[1/(x^2 - 1)]", "1/(2 (-1 + x)) - 1/(2 (1 + x))"),
        ("Apart[(x^3 + 1)/(x^2 + x)]", "-1 + 1/x + x"),
        ("Apart[1/((x - 1)^2 (x + 2))]", "1/(3 (-1 + x)^2) - 1/(9 (-1 + x)) + 1/(9 (2 + x))"),
        ("PolynomialGCD[x^2 - 1, x^2 + 2 x + 1]", "1 + x"),
        ("PolynomialGCD[2 x + 2, 4 x + 4]", "2 + 2 x"),
        ("PolynomialLCM[x^2 - 1, x + 1]", "-1 + x^2"),
        ("PolynomialQuotient[x^3 + 2 x + 1, x - 1, x]", "3 + x + x^2"),
        ("PolynomialRemainder[x^3 + 2 x + 1, x - 1, x]", "4"),
    ]);
}

#[test]
fn polynomial_structure() {
    check(&[
        ("Coefficient[(x + 2)^3, x, 2]", "6"),
        ("Coefficient[a x^2 + b x + c, x^2]", "a"),
        ("Exponent[x^3 + 2 x + 5, x]", "3"),
        ("CoefficientList[(1 + x)^4, x]", "{1, 4, 6, 4, 1}"),
        ("Collect[a x + b x + c x^2 + d, x]", "d + (a + b) x + c x^2"),
        ("Variables[x^2 + Sin[y] + z/x]", "{x, z, Sin[y]}"),
        ("PolynomialQ[x^2 + Sin[y], x]", "True"),
        ("PolynomialQ[1/x, x]", "False"),
    ]);
}

#[test]
fn derivatives() {
    check(&[
        ("D[x^3, x]", "3 x^2"),
        ("D[Sin[x^2], x]", "2 x Cos[x^2]"),
        ("D[x^2 y^3, x, y]", "6 x y^2"),
        ("D[x^5, {x, 3}]", "60 x^2"),
        ("D[Log[x], x]", "1/x"),
        ("D[Sqrt[x], x]", "1/(2 Sqrt[x])"),
        ("D[E^(2 x), x]", "2 E^(2 x)"),
        ("D[x^x, x]", "x^x (1 + Log[x])"),
        ("D[ArcTan[x], x]", "1/(1 + x^2)"),
        ("D[Tan[x], x]", "Sec[x]^2"),
        ("D[{x^2, Sin[x]}, x]", "{2 x, Cos[x]}"),
        ("D[5, x]", "0"),
        ("D[f[x], x]", "f'[x]"),
        ("D[f[g[x]], x]", "f'[g[x]] g'[x]"),
        ("Sin'", "Cos[#1] &"),
        ("Sin''[x]", "-Sin[x]"),
        ("h[x_] := x^3 + Sin[x]", ""),
        ("h'[x]", "3 x^2 + Cos[x]"),
        ("h''[0]", "0"),
    ]);
}

#[test]
fn solve() {
    check(&[
        ("Solve[x^2 == 4, x]", "{{x -> -2}, {x -> 2}}"),
        ("Solve[x^2 - 3 x + 2 == 0, x]", "{{x -> 1}, {x -> 2}}"),
        ("Solve[x^2 == 2, x]", "{{x -> -Sqrt[2]}, {x -> Sqrt[2]}}"),
        ("Solve[x^2 == -1, x]", "{{x -> -I}, {x -> I}}"),
        ("Solve[x^2 + x + 1 == 0, x]", "{{x -> -1/2 - (I Sqrt[3])/2}, {x -> -1/2 + (I Sqrt[3])/2}}"),
        ("Solve[a x^2 + b x + c == 0, x]", "{{x -> -(b + Sqrt[b^2 - 4 a c])/(2 a)}, {x -> (-b + Sqrt[b^2 - 4 a c])/(2 a)}}"),
        ("Solve[x^3 == 8, x]", "{{x -> 2}, {x -> -1 - I Sqrt[3]}, {x -> -1 + I Sqrt[3]}}"),
        ("Solve[x^2 + 2 x + 1 == 0, x]", "{{x -> -1}, {x -> -1}}"),
        ("Solve[x^3 - x - 1 == 0, x]", "{{x -> Root[-1 - #1 + #1^3 &, 1]}, {x -> Root[-1 - #1 + #1^3 &, 2]}, {x -> Root[-1 - #1 + #1^3 &, 3]}}"),
        ("N[Root[-1 - #1 + #1^3 &, 1]]", "1.32472"),
        ("Solve[{x + y == 3, x - y == 1}, {x, y}]", "{{x -> 2, y -> 1}}"),
        ("Solve[{x + y == 3, x y == 2}, {x, y}]", "{{x -> 2, y -> 1}, {x -> 1, y -> 2}}"),
        ("Solve[{2 x + 3 y - z == 1, x - y + z == 2, x + y + z == 6}, {x, y, z}]", "{{x -> -1/3, y -> 2, z -> 13/3}}"),
        ("Solve[1/x == 2, x]", "{{x -> 1/2}}"),
        ("Solve[x/(x - 1) == 1, x]", "{}"),
        ("Solve[1 == 2, x]", "{}"),
        ("Solve[x^2 - 2 x == 0]", "{{x -> 0}, {x -> 2}}"),
    ]);
}

#[test]
fn numerical_solving() {
    check(&[
        ("NSolve[x^2 == 2, x]", "{{x -> -1.41421}, {x -> 1.41421}}"),
        ("NSolve[x^5 - x + 1 == 0, x][[1]]", "{x -> -1.1673}"),
        ("FindRoot[Cos[x] == x, {x, 1}]", "{x -> 0.739085}"),
        ("FindRoot[x^2 - 2, {x, 1}]", "{x -> 1.41421}"),
    ]);
}

#[test]
fn simplify() {
    check(&[
        ("Simplify[Sin[x]^2 + Cos[x]^2]", "1"),
        ("Simplify[(x^2 - 1)/(x - 1)]", "1 + x"),
        ("Simplify[x^2 + 2 x + 1]", "(1 + x)^2"),
        ("Simplify[1 - Sin[x]^2]", "Cos[x]^2"),
        ("Simplify[Sin[x]/Cos[x]]", "Tan[x]"),
        ("Simplify[2 Sin[x] Cos[x]]", "Sin[2 x]"),
        ("Simplify[(a + b)^2 - a^2 - 2 a b]", "b^2"),
    ]);
}

#[test]
fn powers_of_minus_one_and_roots() {
    check(&[
        ("(-1)^(4/3)", "-(-1)^(1/3)"),
        ("(-1)^(-1/3)", "-(-1)^(2/3)"),
        ("(-1)^(2/3)", "(-1)^(2/3)"),
        ("Sqrt[2] Sqrt[3]", "Sqrt[6]"),
        // negative bases are not merged
        ("(-1)^(1/3) (-8)^(1/3)", "(-8)^(1/3) (-1)^(1/3)"),
    ]);
}

#[test]
fn unsupported_cases_say_so() {
    let mut s = Session::new();
    let (r, m) = s.run("Solve[Sin[x] + x == 1/2, x]");
    assert_eq!(r, vec!["Solve[x + Sin[x] == 1/2, x]"]);
    assert!(m[0].starts_with("Solve::nsmet"));
    // inverse functions give the principal solution, with a warning
    let (r, m) = s.run("Solve[Sin[x] == 1/2, x]");
    assert_eq!(r, vec!["{{x -> Pi/6}}"]);
    assert!(m[0].starts_with("Solve::ifun"));
    let (_, m) = s.run("Expand[(x + 1)^5000000]");
    assert!(m[0].starts_with("Expand::toobig"));
    let (_, m) = s.run("Solve[x + y == 1, {x, y}]");
    assert!(m[0].starts_with("Solve::svars"));
}
