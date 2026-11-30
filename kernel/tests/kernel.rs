//! Kernel regression tests. Each case is an input line and the expected
//! text of its result (as shown in the notebook), or "" when the line
//! produces no output (a trailing ; or a := definition).
//!
//! Cases within one test share a kernel, so later lines can use earlier
//! definitions. Messages are collected and can be checked with `msgs`.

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
        let k = Kernel::new(Box::new(move |o| l2.borrow_mut().push(o)));
        Session { k, log }
    }

    /// Evaluate one cell; return (result texts, other output texts).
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
            let got = res.join("\n");
            assert_eq!(got, *want, "\n  input: {}\n  messages: {:?}", input, other);
        }
    }
}

fn check(cases: &[(&str, &str)]) {
    Session::new().check(cases);
}

#[test]
fn exact_arithmetic() {
    check(&[
        ("1 + 1", "2"),
        ("2^100", "1267650600228229401496703205376"),
        ("1/3 + 1/6", "1/2"),
        ("-7/14", "-1/2"),
        ("2^-2", "1/4"),
        ("(2/3)^3", "8/27"),
        ("25!", "15511210043330985984000000"),
        ("Mod[-7, 3]", "2"),
        ("Quotient[-7, 2]", "-4"),
        ("GCD[12, 18, 30]", "6"),
        ("LCM[4, 6]", "12"),
        ("Abs[-3/4]", "3/4"),
        ("Floor[-5/2]", "-3"),
        ("Round[5/2]", "2"),
        ("Round[7/2]", "4"),
        ("Max[3, 1/2, 7]", "7"),
        ("Numerator[6/10]", "3"),
    ]);
}

#[test]
fn radicals() {
    check(&[
        ("Sqrt[16]", "4"),
        ("Sqrt[8]", "2 Sqrt[2]"),
        ("Sqrt[12]", "2 Sqrt[3]"),
        ("8^(1/3)", "2"),
        ("4^(1/3)", "2^(2/3)"),
        ("Sqrt[2] Sqrt[3]", "Sqrt[6]"),
        ("Sqrt[-4]", "2 I"),
        ("(-1)^(1/2)", "I"),
        ("I^2", "-1"),
        ("1/Sqrt[2]", "1/Sqrt[2]"),
        ("2^(-3/2)", "1/(2 Sqrt[2])"),
        ("Sqrt[4 x]", "2 Sqrt[x]"),
        ("Sqrt[x]^2", "x"),
    ]);
}

#[test]
fn symbolic_collection_and_order() {
    check(&[
        ("x + x + y", "2 x + y"),
        ("2 x + 3 x - x", "4 x"),
        ("x - x", "0"),
        ("x^2 x^3", "x^5"),
        ("x/x", "1"),
        ("1 + x + x^2 + x y + y + y^2", "1 + x + x^2 + y + x y + y^2"),
        ("x - y", "x - y"),
        ("-x - y", "-x - y"),
        ("a - 2 b + 3 c", "a - 2 b + 3 c"),
        ("x/y", "x/y"),
        ("2 x/3", "(2 x)/3"),
        ("-(2 x)/(3 y)", "-(2 x)/(3 y)"),
        ("-(a + b)", "-a - b"),
        ("E^x + x", "E^x + x"),
        ("x Sin[x] + Cos[x] y", "y Cos[x] + x Sin[x]"),
        ("(x + y)^2", "(x + y)^2"),
    ]);
}

#[test]
fn numerics() {
    check(&[
        ("N[Pi]", "3.14159"),
        ("N[Sqrt[2]]", "1.41421"),
        ("N[E^10]", "22026.5"),
        ("N[10^-7]", "1.*10^-7"),
        ("N[1/3]", "0.333333"),
        ("1.5 + 1/2", "2."),
        ("Sin[0.5]", "0.479426"),
        ("2.0^10", "1024."),
        ("N[x^2 + Pi]", "3.14159 + x^2"),
        ("Pi > 3", "True"),
        ("Sqrt[2] < 3/2", "True"),
    ]);
}

#[test]
fn trig_exact_values() {
    check(&[
        ("Sin[Pi/6]", "1/2"),
        ("Cos[Pi/4]", "1/Sqrt[2]"),
        ("Tan[Pi/3]", "Sqrt[3]"),
        ("Cos[3 Pi/4]", "-1/Sqrt[2]"),
        ("Sin[Pi]", "0"),
        ("Cos[Pi]", "-1"),
        ("Sin[-x]", "-Sin[x]"),
        ("Cos[-x]", "Cos[x]"),
        ("Log[E]", "1"),
        ("Log[2, 8]", "3"),
        ("Exp[0]", "1"),
    ]);
}

#[test]
fn definitions_and_patterns() {
    check(&[
        ("f[x_] := x^2", ""),
        ("f[5]", "25"),
        ("f[a + b]", "(a + b)^2"),
        ("fact[0] = 1; fact[n_] := n fact[n - 1]", ""),
        ("fact[20]", "2432902008176640000"),
        ("g[x_Integer] := \"int\"; g[x_] := \"other\"", ""),
        ("{g[3], g[3.5], g[y]}", "{int, other, other}"),
        ("h[x_] := x /; x > 0", ""),
        ("{h[3], h[-3]}", "{3, h[-3]}"),
        ("fib[0] = 0; fib[1] = 1; fib[n_] := fib[n] = fib[n - 1] + fib[n - 2]", ""),
        ("fib[200]", "280571172992510140037611932413038677189525"),
        ("MatchQ[p[a, b, c], p[x__]]", "True"),
        ("MatchQ[p[], p[x__]]", "False"),
        ("MatchQ[p[], p[x___]]", "True"),
        ("q[a, b, c] /. q[x__] -> {x}", "{a, b, c}"),
        ("a + b + c /. x_ + y_ -> {x, y}", "{a, b + c}"),
        ("{1, a, 2.5, \"s\"} /. _Integer -> int", "{int, a, 2.5, s}"),
        ("Cases[{1, a, 2.5, \"s\"}, _Integer | _Real]", "{1, 2.5}"),
        ("Count[{1, 2, 3, 4}, _?EvenQ]", "2"),
        ("x^2 + 2 x + 1 /. x -> 3", "16"),
        ("{a, b, a} //. a -> b", "{b, b, b}"),
        ("p[1, 2] /. p[x_, x_] -> same", "p[1, 2]"),
        ("p[2, 2] /. p[x_, x_] -> same", "same"),
        ("x + y /. {x -> 1, y -> 2}", "3"),
        ("MatchQ[3 x, a_. x]", "True"),
        ("MatchQ[x, a_. x]", "True"),
        ("x /. a_. x -> a", "1"),
    ]);
}

#[test]
fn functional_programming() {
    check(&[
        ("Table[i^2, {i, 5}]", "{1, 4, 9, 16, 25}"),
        ("Table[i + j, {i, 2}, {j, 3}]", "{{2, 3, 4}, {3, 4, 5}}"),
        ("Table[x, {3}]", "{x, x, x}"),
        ("Range[5]", "{1, 2, 3, 4, 5}"),
        ("Range[0, 1, 1/4]", "{0, 1/4, 1/2, 3/4, 1}"),
        ("Map[s, {1, 2, 3}]", "{s[1], s[2], s[3]}"),
        ("#^2 & /@ {1, 2, 3}", "{1, 4, 9}"),
        ("Function[x, x + 1][5]", "6"),
        ("Plus @@ {1, 2, 3}", "6"),
        ("p @@@ {{1, 2}, {3, 4}}", "{p[1, 2], p[3, 4]}"),
        ("Select[Range[20], PrimeQ]", "{2, 3, 5, 7, 11, 13, 17, 19}"),
        ("Fold[Plus, 0, {1, 2, 3}]", "6"),
        ("FoldList[Times, 1, {2, 3, 4}]", "{1, 2, 6, 24}"),
        ("Nest[2 # &, 1, 10]", "1024"),
        ("NestList[s, x, 2]", "{x, s[x], s[s[x]]}"),
        ("FixedPoint[Floor[#/2] &, 100]", "0"),
        ("If[#1 > 1, #1 #0[#1 - 1], 1] &[5]", "120"),
        ("Sort[{3, 1, 2}]", "{1, 2, 3}"),
        ("Sort[{3, 1, 2}, Greater]", "{3, 2, 1}"),
        ("SortBy[{\"ccc\", \"a\", \"bb\"}, StringLength]", "{a, bb, ccc}"),
        ("Sum[i, {i, 100}]", "5050"),
        ("Sum[1/i^2, {i, 1, 10}]", "1968329/1270080"),
        ("Product[i, {i, 10}]", "3628800"),
        ("Total[{1, 2, 3}]", "6"),
        ("Mean[{1, 2, 3, 4}]", "5/2"),
        ("Accumulate[{1, 2, 3}]", "{1, 3, 6}"),
        ("Transpose[{{1, 2}, {3, 4}}]", "{{1, 3}, {2, 4}}"),
        ("{{1, 2}, {3, 4}} . {{5, 6}, {7, 8}}", "{{19, 22}, {43, 50}}"),
        ("{1, 2, 3} . {4, 5, 6}", "32"),
        ("{1, 2, 3} + 10", "{11, 12, 13}"),
        ("{1, 2} {3, 4}", "{3, 8}"),
        ("Flatten[{1, {2, {3}}}]", "{1, 2, 3}"),
        ("Partition[Range[6], 2]", "{{1, 2}, {3, 4}, {5, 6}}"),
        ("Union[{3, 1, 2, 1}]", "{1, 2, 3}"),
        ("Tuples[{0, 1}, 2]", "{{0, 0}, {0, 1}, {1, 0}, {1, 1}}"),
        ("Permutations[{1, 2, 3}] // Length", "6"),
    ]);
}

#[test]
fn parts_and_assignment() {
    check(&[
        ("v = {1, 2, 3, 4}", "{1, 2, 3, 4}"),
        ("v[[2]]", "2"),
        ("v[[-1]]", "4"),
        ("v[[2 ;; 3]]", "{2, 3}"),
        ("v[[{1, 4}]]", "{1, 4}"),
        ("v[[2]] = 20; v", "{1, 20, 3, 4}"),
        ("m = {{1, 2}, {3, 4}}; m[[2, 1]]", "3"),
        ("m[[All, 2]]", "{2, 4}"),
        ("{a1, b1} = {5, 6}; a1 + b1", "11"),
        ("i = 0; While[i < 5, i++]; i", "5"),
        ("t = 10; t += 5; t *= 2; t", "30"),
        ("lst = {}; Do[AppendTo[lst, k^2], {k, 3}]; lst", "{1, 4, 9}"),
        ("First[{a, b, c}]", "a"),
        ("Rest[{a, b, c}]", "{b, c}"),
        ("Take[Range[10], 3]", "{1, 2, 3}"),
        ("Drop[Range[5], -2]", "{1, 2, 3}"),
    ]);
}

#[test]
fn scoping_and_control() {
    check(&[
        ("x = 7;", ""),
        ("Module[{x = 2}, x^2]", "4"),
        ("x", "7"),
        ("Block[{x = 3}, x + 1]", "4"),
        ("With[{y = 5}, y + 1]", "6"),
        ("Module[{s = 0}, Do[s += k, {k, 100}]; s]", "5050"),
        ("Do[If[k == 3, Break[]], {k, 10}]; \"done\"", "done"),
        ("Catch[Do[If[k > 3, Throw[k]], {k, 10}]]", "4"),
        ("r[n_] := Module[{}, If[n > 2, Return[big]]; small]", ""),
        ("{r[1], r[5]}", "{small, big}"),
        ("Which[1 > 2, a, 2 > 1, b]", "b"),
        ("Switch[3, 1, one, _Integer, int]", "int"),
        ("If[True && False, yes, no]", "no"),
        ("Boole[3 > 2]", "1"),
        ("Head[{1}]", "List"),
        ("Head[3/4]", "Rational"),
    ]);
}

#[test]
fn number_theory() {
    check(&[
        ("FactorInteger[2^64 + 1]", "{{274177, 1}, {67280421310721, 1}}"),
        ("FactorInteger[360]", "{{2, 3}, {3, 2}, {5, 1}}"),
        ("FactorInteger[-12]", "{{-1, 1}, {2, 2}, {3, 1}}"),
        ("PrimeQ[2^127 - 1]", "True"),
        ("PrimeQ[2^128 + 1]", "False"),
        ("Prime[1000]", "7919"),
        ("PrimePi[100]", "25"),
        ("NextPrime[100]", "101"),
        ("Divisors[28]", "{1, 2, 4, 7, 14, 28}"),
        ("EulerPhi[36]", "12"),
        ("MoebiusMu[30]", "-1"),
        ("PowerMod[3, 200, 1000007]", "959082"),
        ("PowerMod[3, -1, 7]", "5"),
        ("ExtendedGCD[240, 46]", "{2, {-9, 47}}"),
        ("ChineseRemainder[{2, 3, 2}, {3, 5, 7}]", "23"),
        ("Fibonacci[100]", "354224848179261915075"),
        ("Binomial[50, 25]", "126410606437752"),
        ("IntegerDigits[255, 2]", "{1, 1, 1, 1, 1, 1, 1, 1}"),
        ("FromDigits[{1, 0, 1}, 2]", "5"),
        ("JacobiSymbol[2, 7]", "1"),
    ]);
}

#[test]
fn strings_and_forms() {
    check(&[
        ("\"ab\" <> \"cd\"", "abcd"),
        ("StringLength[\"hello\"]", "5"),
        ("StringReverse[\"abc\"]", "cba"),
        ("StringReplace[\"hello world\", \"o\" -> \"0\"]", "hell0 w0rld"),
        ("StringSplit[\"a b  c\"]", "{a, b, c}"),
        ("ToUpperCase[\"abc\"]", "ABC"),
        ("ToString[1/2 + x]", "1/2 + x"),
        ("ToExpression[\"1 + 2\"]", "3"),
        ("FullForm[a + b/c]", "Plus[a, Times[b, Power[c, -1]]]"),
        ("FullForm[{1/2, 1.5}]", "List[Rational[1, 2], 1.5]"),
        ("InputForm[\"s\"]", "\"s\""),
        ("MatrixForm[{{1, 2}, {3, 4}}]", "\u{250c} 1   2 \u{2510}\n\u{2514} 3   4 \u{2518}"),
        ("Hold[1 + 1]", "Hold[1 + 1]"),
        ("ReleaseHold[Hold[1 + 1]]", "2"),
    ]);
}

#[test]
fn edge_cases_and_messages() {
    let mut s = Session::new();
    let (r, m) = s.run("1/0");
    assert_eq!(r, vec!["ComplexInfinity"]);
    assert!(m[0].starts_with("Power::infy"), "{:?}", m);

    let (r, m) = s.run("0^0");
    assert_eq!(r, vec!["Indeterminate"]);
    assert!(m[0].starts_with("Power::indet"));

    let (r, m) = s.run("Sin[1, 2]");
    assert_eq!(r, vec!["Sin[1, 2]"]);
    assert!(m[0].contains("Sin::argx"), "{:?}", m);

    let (r, m) = s.run("{1, 2}[[5]]");
    assert_eq!(r, vec!["{1, 2}[[5]]"]);
    assert!(m[0].starts_with("Part::partw"));

    let (r, m) = s.run("Sin = 3");
    assert_eq!(r, vec!["3"]);
    assert!(m[0].contains("Protected"));

    let (r, m) = s.run("1 +* 2");
    assert!(r.is_empty());
    assert!(m[0].starts_with("Syntax::sntx"));

    // runaway recursion stops with a message instead of crashing
    let (r, m) = s.run("loop[n_] := loop[n + 1]; loop[0]");
    assert_eq!(r, vec!["$Aborted"]);
    assert!(m.iter().any(|x| x.contains("$RecursionLimit")));

    // % refers to the last result
    s.check(&[("2 + 3", "5"), ("% * 2", "10"), ("%% + 1", "6")]);

    // Print output arrives before the result
    let (r, m) = s.run("Print[\"hi\"]; 42");
    assert_eq!(r, vec!["42"]);
    assert_eq!(m, vec!["hi"]);

    // a cell with several lines gives one result per line
    let (r, _) = s.run("1 + 1\n2 + 2\nz = 5;");
    assert_eq!(r, vec!["2", "4"]);
}

#[test]
fn abort_flag_stops_a_loop() {
    use std::sync::atomic::Ordering;
    let mut s = Session::new();
    let flag = s.k.abort.clone();
    // set the flag from another thread shortly after the loop starts
    let t = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        flag.store(true, Ordering::Relaxed);
    });
    let (r, _) = s.run("n = 0; While[True, n++]");
    t.join().unwrap();
    assert_eq!(r, vec!["$Aborted"]);
    // the kernel is still usable and kept the partial state
    s.check(&[("n > 0", "True")]);
}
