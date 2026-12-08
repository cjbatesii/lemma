//! Robustness: inputs the fuzzer (validation/fuzz.py) found crashing or
//! hanging the kernel, kept here so they stay fixed. See docs/CHECKS.md.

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
fn no_panic_on_nan() {
    // the adaptive integrator compared error estimates with partial_cmp().unwrap(),
    // which panics when an estimate is NaN (a singular integrand)
    let mut s = Session::new();
    let (res, _) = s.run("NIntegrate[1/x, {x, 0, 1}]");
    assert_eq!(res.len(), 1);
}

#[test]
fn dsolve_with_a_stray_slot() {
    // found by the weekly fuzzer (seed 1796200667): an empty solution basis
    // reached variation of parameters, which indexed basis[n - 1] with n = 0
    let mut s = Session::new();
    let (res, _) = s.run("DSolve[#y'[x] == y[x], y[x], x]");
    assert_eq!(res.len(), 1);
}

#[test]
fn long_flat_sums_match_quickly() {
    // a single pattern in a Flat head used to try all 2^n sub-sums:
    // c_?NumberQ + r___ against a 14-term sum took minutes
    let mut s = Session::new();
    let t = std::time::Instant::now();
    s.check(&[(
        "Length[Total[Table[Sin[k x] E^(k x), {k, 14}]] /. c_?NumberQ + d_?NumberQ Sin[a_]^2 + r___ :> c + r]",
        "14",
    )]);
    assert!(t.elapsed().as_secs() < 10, "took {:?}", t.elapsed());
}

#[test]
fn forced_linear_system_with_complex_eigenvalues() {
    // found by the fuzzer: hung in Simplify (the matcher problem above)
    let mut s = Session::new();
    let t = std::time::Instant::now();
    s.run("sol = DSolve[{x'[t] == c - y[t], y'[t] == x[t] + y[t]}, {x[t], y[t]}, t][[1]];");
    s.run("{X, Y} = {x[t], y[t]} /. sol /. {C[1] -> 2, C[2] -> -1, c -> 3};");
    s.check(&[("Chop[N[{D[X, t] - (3 - Y), D[Y, t] - (X + Y)} /. t -> 0.7]]", "{0, 0}")]);
    assert!(t.elapsed().as_secs() < 60, "took {:?}", t.elapsed());
}

#[test]
fn chop() {
    let mut s = Session::new();
    s.check(&[
        ("Chop[{1.*^-20, 1, 0.5}]", "{0, 1, 0.5}"),
        ("Chop[0.01 x + 1, 0.1]", "1"),
        ("Chop[1/3]", "1/3"),
    ]);
}

#[test]
fn empty_iterator() {
    // found by the weekly fuzzer (seed 1796590365): an empty iterator list was indexed
    let mut s = Session::new();
    s.check(&[("Sum[1/i^2, {}, 1, Infiniti]", "Sum[1/i^2, {}, 1, Infiniti]"), ("Table[i, {}]", "Table[i, {}]")]);
}

#[test]
fn dates_far_out_of_range() {
    // found by the fuzzer: years this large overflowed the calendar arithmetic
    let mut s = Session::new();
    s.check(&[
        ("DateObject[{10^20, 1, 1}]", "DateObject[{100000000000000000000, 1, 1}]"),
        ("DatePlus[DateObject[{2024, 1, 31}], {10^18, \"Month\"}]", "DatePlus[Wed 31 Jan 2024, {1000000000000000000, Month}]"),
        ("FromAbsoluteTime[1.*^308]", "FromAbsoluteTime[1.*10^308]"),
        ("FromUnixTime[-10^30]", "FromUnixTime[-1000000000000000000000000000000]"),
        ("DateString[DateObject[{99999999, 12, 31}], \"ISODate\"]", "99999999-12-31"),
    ]);
}

#[test]
fn huge_lists_are_refused() {
    // each of these used to run the process out of memory; anything past
    // 50 million elements now gives a message, as Range always did
    let mut s = Session::new();
    for (input, who) in [
        ("Table[1, {10^12}]", "Table"),
        ("Table[i, {i, 1, 10^12, 1}]", "Table"),
        ("Table[1, {10^6}, {10^6}]", "Table"),
        ("Table[x, {i, {1, 2}}, {j, 10^12}]", "Table"),
        ("Array[f, {10^6, 10^6}]", "Array"),
        ("RandomReal[1, 10^12]", "RandomReal"),
        ("RandomInteger[1, 10^12]", "RandomInteger"),
        ("RandomVariate[NormalDistribution[], 10^12]", "RandomVariate"),
        ("DiagonalMatrix[Range[10^6]]", "DiagonalMatrix"),
        ("UnitVector[10^12, 1]", "UnitVector"),
        ("BinCounts[{1}, {0, 10^12, 1}]", "BinCounts"),
        ("RandomChoice[{1}, 10^12]", "RandomChoice"),
        ("ConstantArray[0, {10^6, 10^6}]", "ConstantArray"),
    ] {
        let (_, msgs) = s.run(input);
        assert!(msgs.iter().any(|m| m.contains(&format!("{}::toolong", who))), "{}: {:?}", input, msgs);
    }
    // ordinary sizes are untouched
    s.check(&[
        ("Length[Table[i, {i, 10^6}]]", "1000000"),
        ("Dimensions[Array[Plus, {1000, 1000}]]", "{1000, 1000}"),
        ("Table[i j, {i, 3}, {j, i}]", "{{1}, {2, 4}, {3, 6, 9}}"),
    ]);
}

#[test]
fn sums_over_huge_ranges() {
    // a count past 2^63 used to become zero iterations, so these were 0
    let mut s = Session::new();
    s.check(&[
        ("Sum[i, {i, 10^30}]", "500000000000000000000000000000500000000000000000000000000000"),
        ("Sum[i^2, {i, 10, 10^12}]", "333333333333833333333333499999999715"),
        ("Sum[i, {i, 10^7}]", "50000005000000"),
        // N of a generalized harmonic number used to drop the order (giving 46.6289)
        ("N[Sum[1/i^2, {i, 1, 10^20}]]", "1.64493"),
        ("N[HarmonicNumber[10^6, 3]]", "1.20206"),
        ("HarmonicNumber[2.5, 3]", "1.14795"),
        ("HarmonicNumber[5, 1/2]", "HarmonicNumber[5, 1/2]"),
    ]);
    // no closed form and too many terms to add: a message, not 1 (Product) or 0 (Sum)
    for input in ["Product[i, {i, 10^30}]", "Sum[Sin[i], {i, 10^30}]"] {
        let (res, msgs) = s.run(input);
        assert_eq!(res[0], input, "{:?}", msgs);
        assert!(msgs.iter().any(|m| m.contains("::toolong")), "{}: {:?}", input, msgs);
    }
}

#[test]
fn spans_with_steps() {
    // a ;; b ;; c used to parse as a span inside a span, so
    // Range[10][[1 ;; 10 ;; 2]] gave {1, 2}
    let mut s = Session::new();
    s.check(&[
        ("FullForm[Hold[1 ;; 5 ;; x]]", "Hold[Span[1, 5, x]]"),
        ("FullForm[Hold[;; ;; 2]]", "Hold[Span[1, All, 2]]"),
        ("Range[10][[1 ;; 10 ;; 2]]", "{1, 3, 5, 7, 9}"),
        ("Range[10][[;; ;; 3]]", "{1, 4, 7, 10}"),
        ("Range[10][[2 ;; ;; 4]]", "{2, 6, 10}"),
        ("Range[10][[-1 ;; 1 ;; -2]]", "{10, 8, 6, 4, 2}"),
        ("Range[10][[;; ;; -1]]", "{10, 9, 8, 7, 6, 5, 4, 3, 2, 1}"),
        ("{{1, 2, 3}, {4, 5, 6}}[[All, 1 ;; 3 ;; 2]]", "{{1, 3}, {4, 6}}"),
        ("x = Range[6]; x[[1 ;; ;; 2]] = 0; x", "{0, 2, 0, 4, 0, 6}"),
        ("Hold[1 ;; 5 ;; 2]", "Hold[1;;5;;2]"),
        ("Range[10][[5 ;; 1 ;; 1]]", "{}"),
    ]);
    // found by the fuzzer: a span ending in an empty list was indexed
    let (res, _) = s.run("Range[5][[1 ;; {}]]");
    assert_eq!(res[0], "{1, 2, 3, 4, 5}[[1;;{}]]");
    let (res, _) = s.run("Range[5][[1 ;; 10 ;; 0]]");
    assert_eq!(res[0], "{1, 2, 3, 4, 5}[[1;;10;;0]]");
}

#[test]
fn symbolic_gram_schmidt_stays_small() {
    // found by the fuzzer: one symbol in a 3x3 matrix made Orthogonalize run forever
    let mut s = Session::new();
    s.check(&[
        ("Simplify[Orthogonalize[{{1, 1, 0}, {1, x, 1}, {0, 1, 1}}] /. x -> 0] == Orthogonalize[{{1, 1, 0}, {1, 0, 1}, {0, 1, 1}}]", "True"),
        ("Orthogonalize[{{1, I}, {I, 2}}]", "{{1/Sqrt[2], I/Sqrt[2]}, {(I Sqrt[2])/2, 1/Sqrt[2]}}"),
        ("Orthogonalize[{{1, 2, 3}, {4, 5, 6}, {7, 8, 10}}]", "{{1/Sqrt[14], 2/Sqrt[14], 3/Sqrt[14]}, {4/Sqrt[21], 1/Sqrt[21], -2/Sqrt[21]}, {1/Sqrt[6], -Sqrt[6]/3, 1/Sqrt[6]}}"),
        ("Orthogonalize[{{1, 2}, {2, 4}}]", "{{1/Sqrt[5], 2/Sqrt[5]}, {0, 0}}"),
    ]);
}

#[test]
fn empty_association_bar_chart() {
    // found by the fuzzer: BarChart of <||> indexed a missing data set
    let mut s = Session::new();
    s.check(&[("BarChart[<||>]", "BarChart[<||>]")]);
}
