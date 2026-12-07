//! Round twelve: data at scale. Ranking and reshaping, string patterns, list
//! threading, MatrixPlot, and the speed and memory fixes behind a
//! million-row analysis.

use lemma_kernel::{Kernel, Output};
use std::cell::RefCell;
use std::path::Path;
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
        k.dir = Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples"));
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
fn ranking() {
    let mut s = Session::new();
    s.run("a = <|\"x\" -> 3, \"y\" -> 9, \"z\" -> 1, \"w\" -> 9|>");
    s.check(&[
        ("TakeLargest[a, 2]", "<|y -> 9, w -> 9|>"),
        ("TakeSmallest[a, 1]", "<|z -> 1|>"),
        ("TakeLargest[{1, Missing[], 7, 3}, 2]", "{7, 3}"),
        ("TakeLargest[2][{1, 5, 3}]", "{5, 3}"),
        ("TakeLargestBy[{<|\"n\" -> 1|>, <|\"n\" -> 5|>, <|\"n\" -> 3|>}, #n &, 2]", "{<|n -> 5|>, <|n -> 3|>}"),
        ("TakeSmallestBy[{\"ccc\", \"a\", \"bb\"}, StringLength, 1]", "{a}"),
        ("MaximalBy[{{1, 2}, {3, 1}, {2, 2}}, Last]", "{{1, 2}, {2, 2}}"),
        ("MinimalBy[{-2, 1, 2}, Abs]", "{1}"),
        ("CountDistinct[{1, 1, 2, \"a\", \"a\"}]", "3"),
        ("{Ordering[{3, 1, 2}], Ordering[{3, 1, 2}, 1], Ordering[{3, 1, 2}, -1]}", "{{2, 3, 1}, {2}, {1}}"),
        // ties keep their order, as pandas' rank(method = "first")
        ("Ordering[Ordering[{30, 10, 20, 10}]]", "{4, 1, 3, 2}"),
        ("{Rescale[{1, 2, 3}], Rescale[5, {0, 10}, {-1, 1}]}", "{{0, 1/2, 1}, 0}"),
        ("AssociationMap[#^2 &, {1, 2, 3}]", "<|1 -> 1, 2 -> 4, 3 -> 9|>"),
        ("Merge[{<|\"a\" -> 1, \"b\" -> 2|>, <|\"a\" -> 5|>}, Total]", "<|a -> 6, b -> 2|>"),
        ("Lookup[<|{1, 2} -> 5|>, Key[{1, 2}], 0]", "5"),
    ]);
}

#[test]
fn string_patterns() {
    let mut s = Session::new();
    s.check(&[
        ("StringMatchQ[\"85123A\", DigitCharacter.. ~~ \"A\"]", "True"),
        ("StringMatchQ[\"apple\", \"a*e\"]", "True"),
        ("StringMatchQ[{\"POST\", \"85048\"}, LetterCharacter ~~ ___]", "{True, False}"),
        ("StringMatchQ[\"Hello\", \"hello\", IgnoreCase -> True]", "True"),
        ("StringMatchQ[\"2011-03\", RegularExpression[\"\\\\d{4}-\\\\d{2}\"]]", "True"),
        ("StringCases[\"a1b22c333\", DigitCharacter..]", "{1, 22, 333}"),
        ("StringCases[\"a1b22c333\", x : DigitCharacter.. :> ToExpression[x]^2]", "{1, 484, 110889}"),
        ("StringCases[\"x=1, y=22\", n : LetterCharacter ~~ \"=\" ~~ v : DigitCharacter.. :> n -> ToExpression[v]]", "{x -> 1, y -> 22}"),
        ("StringCount[\"banana\", \"an\"]", "2"),
        ("StringReplace[\"a1b22\", d : DigitCharacter.. :> \"<\" <> d <> \">\"]", "a<1>b<22>"),
        ("StringReplace[\"The cat sat\", {\"cat\" -> \"dog\", \"sat\" -> \"stood\"}]", "The dog stood"),
        ("StringReplace[\"aaa\", \"a\" -> \"b\", 2]", "bba"),
        // empty pieces at the ends go, those in between stay
        ("StringSplit[\":a:b::c:\", \":\"]", "{a, b, , c}"),
        ("StringSplit[\"x1y22z\", DigitCharacter..]", "{x, y, z}"),
        ("StringStartsQ[\"C489449\", \"C\" ~~ DigitCharacter]", "True"),
        ("StringContainsQ[\"WHITE HANGING HEART\", \"heart\", IgnoreCase -> True]", "True"),
        ("StringEndsQ[\"C\"][\"ABC\"]", "True"),
        // not a string: unevaluated, as in Mathematica
        ("StringStartsQ[489449, \"C\"]", "StringStartsQ[489449, C]"),
        ("{DigitQ[\"123\"], DigitQ[\"12a\"], LetterQ[\"ab\"], UpperCaseQ[\"AB\"], LowerCaseQ[\"aB\"]}", "{True, False, True, True, False}"),
        ("{StringTrim[\"  padded  \"], StringTrim[\"xxabcxx\", \"x\"..]}", "{padded, abc}"),
        ("{StringPadLeft[\"7\", 3, \"0\"], StringPadRight[\"ab\", 5, \".\"], StringPadLeft[\"12345\", 3]}", "{007, ab..., 345}"),
        ("StringRiffle[{1, 2, 3}, {\"(\", \"|\", \")\"}]", "(1|2|3)"),
        ("{IntegerString[7, 10, 3], IntegerString[255, 16], IntegerString[123456, 10, 3]}", "{007, ff, 456}"),
        ("x ~~ y ~~ \"z\" // InputForm", "x ~~ y ~~ \"z\""),
        ("StringCases[\"a-b_c\", Except[LetterCharacter]]", "{-, _}"),
    ]);
}

#[test]
fn threading_lists() {
    let mut s = Session::new();
    s.check(&[
        ("MapThread[f, {{1, 2}, {3, 4}, {5, 6}}]", "{f[1, 3, 5], f[2, 4, 6]}"),
        ("MapThread[{#1, #2} &, {{1, 2}, {3, 4}}]", "{{1, 3}, {2, 4}}"),
        ("Inner[f, {1, 2}, {3, 4}, g]", "g[f[1, 3], f[2, 4]]"),
        ("Inner[Times, {1, 2}, {3, 4}]", "11"),
        ("Split[{1, 1, 2, 1}]", "{{1, 1}, {2}, {1}}"),
        ("Split[{1, 2, 4, 5, 7}, #2 - #1 == 1 &]", "{{1, 2}, {4, 5}, {7}}"),
        ("SplitBy[{1, 3, 2, 4, 5}, EvenQ]", "{{1, 3}, {2, 4}, {5}}"),
        ("Tuples[{{1, 2}, {a, b}}]", "{{1, a}, {1, b}, {2, a}, {2, b}}"),
    ]);
    let (_, msgs) = s.run("MapThread[f, {{1}, {2, 3}}]");
    assert_eq!(msgs.len(), 1);
}

#[test]
fn matrix_plot() {
    let mut s = Session::new();
    s.check(&[
        ("Head[MatrixPlot[{{1, 2}, {3, Missing[]}}]]", "Graphics"),
        ("Head[MatrixPlot[{{-1, 0, 2}, {3, -2, 1}}, Mesh -> True, PlotLegends -> Automatic]]", "Graphics"),
        // blank cells draw nothing: 3 cells, 3 rectangles
        ("Count[MatrixPlot[{{1, 2}, {3, Missing[]}}], _Rectangle, Infinity]", "3"),
        ("MatrixPlot[{}]", "MatrixPlot[{}]"),
    ]);
}

#[test]
fn grouping_many_keys_is_fast() {
    // 60,000 rows in 20,000 groups: a linear search per row took minutes
    let mut s = Session::new();
    let t = std::time::Instant::now();
    s.check(&[
        ("t = Table[<|\"k\" -> Mod[i, 20000], \"v\" -> i|>, {i, 60000}]; Length[GroupBy[t, #k &]]", "20000"),
        ("Length[Dataset[t][GroupBy[\"k\"], Total, \"v\"]]", "20000"),
        ("Length[Association[Table[i -> i, {i, 30000}], 1 -> 0]]", "30000"),
        // 0. and -0. are equal, so they are one group
        ("GroupBy[{0., -0., 1.}, Identity, Length]", "<|0. -> 2, 1. -> 1|>"),
    ]);
    assert!(t.elapsed().as_secs() < 60, "took {:?}", t.elapsed());
}

#[test]
fn big_tables_are_remembered_as_data() {
    // the second use of a big table is not rescanned; values defined later
    // still flow into small data
    let mut s = Session::new();
    s.check(&[
        ("big = Table[<|\"i\" -> i, \"s\" -> \"x\"|>, {i, 50000}]; Length[big]", "50000"),
        ("Length[big] + Length[big]", "100000"),
        ("small = {u}; u = 3; small", "{3}"),
        ("True = 5; Length[big]", "50000"),
    ]);
}

#[test]
fn retail_notebook_cells_parse() {
    // the notebook itself runs in validation/check_retail.py (it needs the
    // 43 MB workbook and a minute); here, every cell must at least parse
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/retail-analysis.lnb");
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for c in v["cells"].as_array().unwrap() {
        let src = c["input"].as_str().unwrap();
        for (_, stmt) in lemma_kernel::parse::statements(src) {
            assert!(lemma_kernel::parse::parse_one(&stmt).is_ok(), "does not parse:\n{}", stmt);
        }
    }
}
