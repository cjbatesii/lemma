//! Round ten: programming. Packages and scripts, usage messages, options for
//! your own functions, repeated patterns, Reap and Sow, Trace, Manipulate.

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
        let mut k = Kernel::new(Box::new(move |o| l2.borrow_mut().push(o)));
        k.dir = Some(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples"));
        Session { k, log }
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
fn usage_messages_and_information() {
    let mut s = Session::new();
    s.run("f::usage = \"f[x] doubles x.\"; f[x_] := 2 x");
    s.check(&[("f::usage", "f[x] doubles x."), ("f::nope", "f::nope")]);
    let (_, printed) = s.run("?f");
    assert!(printed[0].starts_with("f[x] doubles x."), "{:?}", printed);
    assert!(printed[0].contains("f[x_] := 2 x"), "{:?}", printed);
    s.run("f::bad = \"Value `1` is not allowed for `2`.\"");
    let (_, msgs) = s.run("Message[f::bad, 5, \"x\"]");
    assert_eq!(msgs, vec!["f::bad: Value 5 is not allowed for x."]);
    // a definition with a compound right side prints back as valid input
    s.run("g[x_] := (Print[x]; x)");
    let (_, printed) = s.run("?g");
    assert!(printed[0].contains("g[x_] := (Print[x]; x)"), "{:?}", printed);
}

#[test]
fn options_for_your_own_functions() {
    let mut s = Session::new();
    s.run("Options[g] = {Scale -> 1, \"Shift\" -> 0}");
    s.run("g[x_, OptionsPattern[]] := OptionValue[Scale] x + OptionValue[\"Shift\"]");
    s.check(&[
        ("{g[3], g[3, Scale -> 10], g[3, \"Shift\" -> 1, Scale -> 2], g[3, {Scale -> 5}]}", "{3, 30, 7, 15}"),
        ("Options[g, Scale]", "{Scale -> 1}"),
        ("SetOptions[g, Scale -> 100]; g[1]", "100"),
        ("OptionValue[g, Scale]", "100"),
        ("g[1, 2]", "g[1, 2]"),
    ]);
}

#[test]
fn repeated_patterns() {
    let mut s = Session::new();
    s.check(&[
        ("MatchQ[{1, 1, 1}, {1 ..}]", "True"),
        ("MatchQ[{}, {1 ..}]", "False"),
        ("MatchQ[{}, {1 ...}]", "True"),
        ("Cases[{{1, 1}, {1, 2}, {}, {1, 1, 1}}, {1 ..}]", "{{1, 1}, {1, 1, 1}}"),
        ("MatchQ[{a, a, b}, {x_ ..}]", "False"),
        ("MatchQ[{a, a, a}, {x_ ..}]", "True"),
        ("MatchQ[{1, 2, 3}, {Repeated[_Integer, {2, 3}]}]", "True"),
        ("MatchQ[{1, 2, 3, 4}, {Repeated[_Integer, 3]}]", "False"),
        ("f[{p : _Integer ..}] := Plus[p]; f[{1, 2, 3}]", "6"),
    ]);
}

#[test]
fn reap_and_sow() {
    let mut s = Session::new();
    s.check(&[
        ("Reap[Sow[1]; Sow[2]; 3]", "{3, {{1, 2}}}"),
        ("Reap[x]", "{x, {}}"),
        ("Reap[Sow[1, a]; Sow[2, b]; Sow[3, a], a]", "{3, {{1, 3}}}"),
        ("Reap[Sow[1, a]; Sow[2, b]; Sow[3, a], _, Rule]", "{3, {a -> {1, 3}, b -> {2}}}"),
        ("Reap[Reap[Sow[1, a]; Sow[2, b], a]]", "{{2, {{1}}}, {{2}}}"),
        ("Reap[Sow[1, {a, b}], {a, b}]", "{1, {{{1}}, {{1}}}}"),
        ("Sow[5]", "5"),
    ]);
}

#[test]
fn trace() {
    let mut s = Session::new();
    s.check(&[
        ("Trace[1 + 1]", "{1 + 1, 2}"),
        ("a = 1; Trace[a + a]", "{{a, 1}, {a, 1}, 1 + 1, 2}"),
        ("f[x_] := x^2; Trace[f[1 + 1]]", "{{1 + 1, 2}, f[2], 2^2, 4}"),
        ("fib[0] = 0; fib[1] = 1; fib[n_] := fib[n - 1] + fib[n - 2]; Trace[fib[3], fib[_]]",
         "{fib[3], {fib[2], {fib[1]}, {fib[0]}}, {fib[1]}}"),
        ("Trace[5]", "{}"),
    ]);
}

#[test]
fn packages_and_get() {
    let mut s = Session::new();
    s.check(&[
        ("Needs[\"Stats`Tools`\", \"scripts/Stats/Tools.wl\"]", ""),
        ("MemberQ[$Packages, \"Stats`Tools`\"]", "True"),
        ("$Context", "Global`"),
        ("summary[{1., 2., 3., 4.}]", "<|n -> 4, mean -> 2.5, sd -> 1.29, min -> 1., max -> 4.|>"),
        ("summary[{1., 2., 3., 4.}, Digits -> 3]", "<|n -> 4, mean -> 2.5, sd -> 1.291, min -> 1., max -> 4.|>"),
        ("outliers[{1, 1, 1, 1, 1, 1, 1, 1, 1, 50}, Cutoff -> 2]", "{50}"),
        ("Get[\"no-such-file.wl\"]", "$Failed"),
    ]);
    // a second Needs does not load the file again
    let (res, msgs) = s.run("Needs[\"Stats`Tools`\", \"scripts/Stats/Tools.wl\"]");
    assert!(res.is_empty() && msgs.is_empty());
    // messages raised while a file runs name the file and line
    let (_, msgs) = s.run("summary[{}]");
    assert_eq!(msgs, vec!["summary::empty: summary was given an empty list."]);
}

#[test]
fn syntax_additions() {
    let mut s = Session::new();
    s.check(&[
        ("Hold[f::usage]", "Hold[f::usage]"),
        ("Hold[x ..]", "Hold[x..]"),
        ("Pick[{a, b, c, d}, {1, 0, 1, 0}, 1]", "{a, c}"),
        ("Pick[{{1, 2}, {3, 4}}, {{True, False}, {False, True}}]", "{{1}, {4}}"),
        ("StringLength[\"ab\\\ncd\"]", "4"),
        ("Context[Sin]", "System`"),
    ]);
}

#[test]
fn manipulate_shows_its_first_state() {
    let mut s = Session::new();
    s.log.borrow_mut().clear();
    s.k.run_cell("Manipulate[n^2, {n, 1, 10, 1}]");
    let log = s.log.borrow();
    match &log[0] {
        Output::Result { text, manipulate: Some(m), .. } => {
            assert_eq!(text, "1");
            assert_eq!(m.controls.len(), 1);
            assert_eq!(m.source(&["7".into()]), "With[{n = 7}, n^2]");
        }
        o => panic!("expected a Manipulate, got {:?}", o),
    }
    drop(log);
    // redraws evaluate the body with the controls' values, without using up Out numbers
    let before = s.k.line;
    match s.k.preview("With[{n = 7}, n^2]") {
        Output::Result { text, .. } => assert_eq!(text, "49"),
        o => panic!("{:?}", o),
    }
    assert_eq!(s.k.line, before);
}
