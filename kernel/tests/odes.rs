//! Round seven: differential equations. DSolve results were cross-checked by
//! substituting them back into their equations with SymPy (138 equations and
//! systems, none wrong); NDSolve results against exact solutions and SciPy.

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
fn dsolve_linear_constant_coefficients() {
    let mut s = Session::new();
    s.check(&[
        ("DSolve[y'[x] == y[x], y[x], x]", "{{y[x] -> E^x C[1]}}"),
        ("DSolve[y''[x] + y[x] == 0, y[x], x]", "{{y[x] -> C[1] Cos[x] + C[2] Sin[x]}}"),
        ("DSolve[y''[x] - 3 y'[x] + 2 y[x] == 0, y[x], x]", "{{y[x] -> E^x C[1] + E^(2 x) C[2]}}"),
        ("DSolve[y''[x] + 2 y'[x] + y[x] == 0, y[x], x]", "{{y[x] -> E^(-x) C[1] + E^(-x) x C[2]}}"),
        ("DSolve[y''[x] + 2 y'[x] + 5 y[x] == 0, y[x], x]", "{{y[x] -> E^(-x) C[1] Cos[2 x] + E^(-x) C[2] Sin[2 x]}}"),
        ("DSolve[y''[x] + w^2 y[x] == 0, y[x], x]", "{{y[x] -> C[1] Cos[w x] + C[2] Sin[w x]}}"),
        ("DSolve[y''[x] + k y[x] == 0, y[x], x]", "{{y[x] -> C[1] Cos[Sqrt[k] x] + C[2] Sin[Sqrt[k] x]}}"),
        ("DSolve[y''''[x] == y[x], y[x], x]", "{{y[x] -> E^(-x) C[1] + E^x C[2] + C[3] Cos[x] + C[4] Sin[x]}}"),
        // undetermined coefficients, including resonance
        ("DSolve[y'[x] + y[x] == x, y[x], x]", "{{y[x] -> -1 + x + E^(-x) C[1]}}"),
        ("DSolve[y''[x] + y[x] == Sin[x], y[x], x]", "{{y[x] -> -(x Cos[x])/2 + C[1] Cos[x] + C[2] Sin[x]}}"),
        ("DSolve[y''[x] - y[x] == E^x, y[x], x]", "{{y[x] -> (E^x x)/2 + E^(-x) C[1] + E^x C[2]}}"),
        ("DSolve[y''[x] + y[x] == x^2, y[x], x]", "{{y[x] -> -2 + x^2 + C[1] Cos[x] + C[2] Sin[x]}}"),
        ("DSolve[y''[x] + y[x] == Sin[x]^2, y[x], x]", "{{y[x] -> C[1] Cos[x] + (3 + Cos[2 x])/6 + C[2] Sin[x]}}"),
        // variation of parameters
        ("DSolve[y''[x] + y[x] == Sec[x], y[x], x]", "{{y[x] -> C[1] Cos[x] + Cos[x] Log[Cos[x]] + x Sin[x] + C[2] Sin[x]}}"),
    ]);
}

#[test]
fn dsolve_variable_coefficients() {
    let mut s = Session::new();
    s.check(&[
        ("DSolve[y'[x] + 2 x y[x] == x, y[x], x]", "{{y[x] -> 1/2 + E^(-x^2) C[1]}}"),
        ("DSolve[x y'[x] + y[x] == x^2, y[x], x]", "{{y[x] -> x^2/3 + C[1]/x}}"),
        ("DSolve[y'[x] == y[x] Tan[x] + Sec[x], y[x], x]", "{{y[x] -> x/Cos[x] + C[1]/Cos[x]}}"),
        ("DSolve[x^2 y''[x] + x y'[x] - y[x] == 0, y[x], x]", "{{y[x] -> C[1]/x + x C[2]}}"),
        ("DSolve[x^2 y''[x] - 3 x y'[x] + 4 y[x] == 0, y[x], x]", "{{y[x] -> x^2 C[1] + x^2 C[2] Log[x]}}"),
        ("DSolve[x^2 y''[x] + x y'[x] + y[x] == 0, y[x], x]", "{{y[x] -> C[1] Cos[Log[x]] + C[2] Sin[Log[x]]}}"),
        ("DSolve[y''[x] == x, y[x], x]", "{{y[x] -> x^3/6 + C[1] + x C[2]}}"),
    ]);
}

#[test]
fn dsolve_nonlinear_first_order() {
    let mut s = Session::new();
    s.check(&[
        ("DSolve[y'[x] == y[x]^2, y[x], x]", "{{y[x] -> -1/(x + C[1])}}"),
        ("DSolve[y'[x] == x/y[x], y[x], x]", "{{y[x] -> -Sqrt[x^2 + C[1]]}, {y[x] -> Sqrt[x^2 + C[1]]}}"),
        ("DSolve[y'[x] == 1 + y[x]^2, y[x], x]", "{{y[x] -> Tan[x + C[1]]}}"),
        ("DSolve[y'[x] == E^(x - y[x]), y[x], x]", "{{y[x] -> Log[E^x + C[1]]}}"),
        ("DSolve[y'[x] == y[x]^2 - 1, y[x], x]", "{{y[x] -> -(1 + E^(2 x) C[1])/(-1 + E^(2 x) C[1])}}"),
        ("DSolve[y'[x] == (x + y[x])/x, y[x], x]", "{{y[x] -> x C[1] + x Log[x]}}"),
        ("DSolve[y'[x] == y[x] - y[x]^3, y[x], x]", "{{y[x] -> -1/Sqrt[1 + E^(-2 x) C[1]]}, {y[x] -> 1/Sqrt[1 + E^(-2 x) C[1]]}}"),
        ("DSolve[y''[x] y[x] == y'[x]^2, y[x], x]", "{{y[x] -> E^(x C[1]) C[2]}}"),
    ]);
    // an exact equation whose solution Solve cannot make explicit
    let (r, m) = s.run("DSolve[2 x y[x] + (x^2 + 3 y[x]^2) y'[x] == 0, y[x], x]");
    assert_eq!(r, vec!["{{-C[1] + x^2 y[x] + y[x]^3 == 0}}"]);
    assert!(m[0].starts_with("DSolve::nsol"));
}

#[test]
fn dsolve_conditions_and_forms() {
    let mut s = Session::new();
    s.check(&[
        ("DSolve[{y'[x] == y[x], y[0] == 1}, y[x], x]", "{{y[x] -> E^x}}"),
        ("DSolve[{y''[x] + y[x] == 0, y[0] == 0, y'[0] == 1}, y, x]", "{{y -> Function[{x}, Sin[x]]}}"),
        ("DSolveValue[{y''[x] + 4 y'[x] + 13 y[x] == 0, y[0] == 1, y'[0] == 0}, y[x], x]", "(E^(-2 x) (3 Cos[3 x] + 2 Sin[3 x]))/3"),
        ("DSolveValue[{y'[x] == y[x]^2, y[0] == 1}, y[x], x]", "-1/(-1 + x)"),
        ("DSolveValue[{y'[x] == x/y[x], y[0] == 2}, y[x], x]", "Sqrt[4 + x^2]"),
        ("DSolveValue[{y''[x] + w^2 y[x] == 0, y[0] == a, y'[0] == b}, y[x], x]", "a Cos[w x] + (b Sin[w x])/w"),
        ("DSolveValue[{y''[x] == -9.8, y[0] == 0, y'[0] == 10}, y[x], x]", "10 x - 4.9 x^2"),
    ]);
    // no solution satisfies these conditions
    let (r, m) = s.run("DSolve[{y''[x] + y[x] == 0, y[0] == 0, y[Pi] == 1}, y[x], x]");
    assert_eq!(r, vec!["{}"]);
    assert!(m[0].starts_with("DSolve::bvnul"));
    // equations DSolve does not handle stay unevaluated
    let (r, _) = s.run("DSolve[y''[x] == x y[x], y[x], x]");
    assert_eq!(r, vec!["DSolve[y''[x] == x y[x], y[x], x]"]);
}

#[test]
fn dsolve_systems() {
    let mut s = Session::new();
    s.check(&[
        ("DSolve[{x'[t] == y[t], y'[t] == -x[t]}, {x[t], y[t]}, t]", "{{x[t] -> C[1] Cos[t] + C[2] Sin[t], y[t] -> C[2] Cos[t] - C[1] Sin[t]}}"),
        ("DSolveValue[{x'[t] == y[t], y'[t] == -x[t], x[0] == 1, y[0] == 0}, {x[t], y[t]}, t]", "{Cos[t], -Sin[t]}"),
        ("DSolveValue[{x'[t] == -2 x[t] + y[t], y'[t] == x[t] - 2 y[t], x[0] == 1, y[0] == 3}, {x[t], y[t]}, t]", "{-E^(-3 t) + 2 E^(-t), E^(-3 t) + 2 E^(-t)}"),
    ]);
}

#[test]
fn ndsolve_accuracy() {
    let mut s = Session::new();
    s.check(&[
        ("s = NDSolve[{y'[x] == y[x], y[0] == 1}, y, {x, 0, 2}]", "{{y -> InterpolatingFunction[{{0., 2.}}, <>]}}"),
        ("Abs[(y[1] /. s[[1]]) - E] < 10^-8", "True"),
        ("f = NDSolveValue[{y''[x] + y[x] == 0, y[0] == 0, y'[0] == 1}, y, {x, 0, 10}];", ""),
        ("Max[Table[Abs[f[x] - Sin[x]], {x, 0, 10, 0.01}]] < 10^-7", "True"),
        ("Max[Table[Abs[f'[x] - Cos[x]], {x, 0, 10, 0.01}]] < 10^-7", "True"),
        ("g = NDSolveValue[{y'[x] == -2 x y[x], y[0] == 1}, y, {x, 0, 3}];", ""),
        ("Max[Table[Abs[g[x] - E^(-x^2)], {x, 0, 3, 0.01}]] < 10^-7", "True"),
        ("Max[Table[Abs[g'[x] + 2 x E^(-x^2)], {x, 0, 3, 0.01}]] < 10^-6", "True"),
        // boundary values by shooting
        ("b = NDSolveValue[{y''[x] == -y[x], y[0] == 0, y[Pi/2] == 2}, y, {x, 0, Pi/2}];", ""),
        ("Abs[b[Pi/4] - Sqrt[2]] < 10^-7", "True"),
        // a system, integrated backwards from an interior initial point
        ("p = NDSolveValue[{u'[t] == v[t], v'[t] == -u[t], u[1] == Sin[1], v[1] == Cos[1]}, {u, v}, {t, -2, 3}];", ""),
        ("Abs[p[[1]][-2] - Sin[-2]] + Abs[p[[2]][3] - Cos[3]] < 10^-7", "True"),
    ]);
    // blow-up is reported, and the solution ends there
    let (r, m) = s.run("NDSolveValue[{y'[x] == y[x]^2, y[0] == 1}, y, {x, 0, 2}]");
    assert_eq!(r, vec!["InterpolatingFunction[{{0., 1.}}, <>]"]);
    assert!(m[0].starts_with("NDSolve::ndsz"));
}

#[test]
fn trig_reduce_and_solve_inverses() {
    let mut s = Session::new();
    s.check(&[
        ("TrigReduce[Cos[x]^3]", "(3 Cos[x] + Cos[3 x])/4"),
        ("TrigReduce[Sin[x] Cos[y]]", "(Sin[x - y] + Sin[x + y])/2"),
        ("Quiet[Solve[Log[y] == x + c, y]]", "{{y -> E^(c + x)}}"),
        ("Quiet[Solve[Log[y - 1] - Log[y + 1] == 2 x, y]]", "{{y -> -(1 + E^(2 x))/(-1 + E^(2 x))}}"),
        ("Solve[Sqrt[y] == -2, y]", "{}"),
        ("E^(2 Log[x])", "x^2"),
        ("E^(x - Log[x])", "E^x/x"),
        ("Integrate[x E^(-x) Cos[2 x], x]", "-(E^(-x) (-3 Cos[2 x] + 5 x Cos[2 x] - 4 Sin[2 x] - 10 x Sin[2 x]))/25"),
        ("Integrate[1/(E^x + E^(-x)), x]", "ArcTan[E^x]"),
    ]);
}
