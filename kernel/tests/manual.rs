//! Gaps found while writing the user's manual (Round 15), kept here so
//! they stay fixed. Each line is what Mathematica gives.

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
fn numbers_and_functions() {
    let mut s = Session::new();
    s.check(&[
        ("Sin[30 Degree]", "1/2"),
        ("Cos[45 Degree]", "1/Sqrt[2]"),
        ("Sin[7 Degree]", "Sin[7 Degree]"),
        ("Floor[17, 5]", "15"),
        ("Ceiling[17, 5]", "20"),
        ("Zeta[-1]", "-1/12"),
        ("Gamma[-1/2]", "-2 Sqrt[Pi]"),
        ("(1/2)!", "Sqrt[Pi]/2"),
        ("NextPrime[100, 3]", "107"),
        ("GCD[1/2, 1/3]", "1/6"),
        ("Median[ExponentialDistribution[2]]", "Log[2]/2"),
    ]);
}

#[test]
fn random_arrays_and_weights() {
    let mut s = Session::new();
    s.check(&[
        ("Dimensions[RandomInteger[5, {2, 3}]]", "{2, 3}"),
        ("Dimensions[RandomReal[1, {4, 2}]]", "{4, 2}"),
        ("Dimensions[RandomChoice[{a, b}, {3, 3}]]", "{3, 3}"),
        ("Union[RandomChoice[{0, 1} -> {a, b}, 50]]", "{b}"),
    ]);
}

#[test]
fn lists_and_associations() {
    let mut s = Session::new();
    s.check(&[
        ("Total[{{1, 2}, {3, 4}}, 2]", "10"),
        ("Total[{{1, {2}}, {3, 4}}, Infinity]", "10"),
        ("Differences[{1, 4, 9, 16}, 2]", "{2, 2}"),
        ("Subsets[{a, b, c, d}, {2}]", "{{a, b}, {a, c}, {a, d}, {b, c}, {b, d}, {c, d}}"),
        ("Subsets[{a, b, c}, 1]", "{{}, {a}, {b}, {c}}"),
        ("NestWhileList[#/2 &, 24, EvenQ]", "{24, 12, 6, 3}"),
        ("First[<|a -> 1, b -> 2|>]", "1"),
        ("assoc = <|\"x\" -> 1|>; assoc[\"x\"] = 5; assoc[\"y\"] = 2; assoc", "<|x -> 5, y -> 2|>"),
        ("ToLowerCase[{\"A\", \"B\"}]", "{a, b}"),
        ("CharacterRange[\"a\", \"c\"]", "{a, b, c}"),
    ]);
}

#[test]
fn language() {
    let mut s = Session::new();
    s.check(&[
        ("Length[Unevaluated[1 + 2]]", "2"),
        ("Replace[{x^2}, x^2 -> y, {1}]", "{y}"),
        ("Replace[{1, {2, 3}}, n_Integer :> n + 10, {2}]", "{1, {12, 13}}"),
        ("Select[{1, x, 2.0}, MatchQ[_Integer]]", "{1}"),
        ("h[x_] := 1 /; x > 0; h[x_] := -1 /; x < 0; {h[3], h[-3]}", "{1, -1}"),
    ]);
}

#[test]
fn calculus() {
    let mut s = Session::new();
    s.check(&[
        ("s = Series[Sin[x], {x, 0, 5}]; s^2", "x^2 - x^4/3 + (2 x^6)/45 + O[x]^7"),
        ("1/s", "1/x + x/6 + (7 x^3)/360 + O[x]^4"),
        ("s + O[x]^3", "x + O[x]^3"),
        ("ExpandAll[(x + 1)/(x - 1)^2]", "1/(1 - 2 x + x^2) + x/(1 - 2 x + x^2)"),
        ("D[Piecewise[{{x^2, x < 0}}, x], x]", "Piecewise[{{2 x, x < 0}}, 1]"),
        ("Round[NIntegrate[x y, {x, 0, 1}, {y, 0, x}], 0.0001]", "0.125"),
        ("Round[x /. FindRoot[{x + y == 3, x - y == 1}, {{x, 0}, {y, 0}}], 0.0001]", "2."),
    ]);
}

#[test]
fn models_and_tests() {
    let mut s = Session::new();
    s.check(&[
        (
            "Round[LinearModelFit[{{1, 2.1}, {2, 3.9}, {3, 6.2}, {4, 7.8}, {5, 10.1}}, x, x, IncludeConstantBasis -> False][\"BestFitParameters\"], 0.0001]",
            "{2.0036}",
        ),
        ("IndependenceTest[{1., 2, 3, 4, 5}, {2., 1, 4, 3, 5}] > 0", "True"),
    ]);
}
