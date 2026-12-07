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
