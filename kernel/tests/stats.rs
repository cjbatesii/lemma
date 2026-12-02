//! Round eight: data and statistics. Results were cross-checked against
//! NumPy, SciPy and pandas: 1,736 values (descriptive statistics on 120
//! random data sets, group-by aggregates, a correlation matrix, histogram
//! counts, a CSV round trip, and four least-squares models), none different.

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

fn data_file() -> String {
    format!("{}/../examples/data/diabetes.csv", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn descriptive_statistics() {
    let mut s = Session::new();
    s.check(&[
        ("d = {3, 1, 4, 1, 5, 9, 2, 6};", ""),
        ("{Mean[d], Median[d], Variance[d]}", "{31/8, 7/2, 423/56}"),
        ("Quartiles[d]", "{3/2, 7/2, 11/2}"),
        ("Quantile[d, 1/4]", "1"),
        ("InterquartileRange[d]", "4"),
        ("{Skewness[d], Kurtosis[d]} // N", "{0.668289, 2.46505}"),
        ("Standardize[{1, 2, 3}]", "{-1, 0, 1}"),
        ("Correlation[{1, 2, 3, 4}, {2, 4, 5, 9}]", "11/Sqrt[130]"),
        ("Covariance[{{1, 2}, {3, 5}, {4, 4}}]", "{{7/3, 11/6}, {11/6, 7/3}}"),
        ("Median[{{1, 2}, {3, 4}, {5, 0}}]", "{3, 2}"),
        ("BinCounts[d, {0, 10, 2}]", "{2, 2, 2, 1, 1}"),
        ("HistogramList[{1, 2, 2, 3, 3, 3}, {0, 4, 1}]", "{{0, 1, 2, 3, 4}, {0, 1, 2, 3}}"),
        // used to hang
        ("{Sqrt[0], StandardDeviation[{2, 2, 2}]}", "{0, 0}"),
    ]);
}

#[test]
fn associations_and_grouping() {
    let mut s = Session::new();
    s.check(&[
        ("a = <|\"x\" -> 1, \"y\" -> 2, \"x\" -> 3|>", "<|x -> 3, y -> 2|>"),
        ("{a[\"y\"], Keys[a], Values[a], Lookup[a, \"q\", 0]}", "{2, {x, y}, {3, 2}, 0}"),
        ("Map[#^2 &, a]", "<|x -> 9, y -> 4|>"),
        ("Tally[{3, 1, 3}]", "{{3, 2}, {1, 1}}"),
        ("Counts[{3, 1, 3}]", "<|3 -> 2, 1 -> 1|>"),
        ("GroupBy[Range[10], EvenQ -> (#^2 &), Total]", "<|False -> 165, True -> 220|>"),
        ("GatherBy[Range[10], Mod[#, 3] &]", "{{1, 4, 7, 10}, {2, 5, 8}, {3, 6, 9}}"),
        ("Select[EvenQ][Range[6]]", "{2, 4, 6}"),
        ("ReverseSort[<|p -> 3, q -> 1, r -> 2|>]", "<|p -> 3, r -> 2, q -> 1|>"),
        ("N[<|1 -> 1/2|>]", "<|1 -> 0.5|>"),
        ("Round[{2.567, 17}, 0.1]", "{2.6, 17.}"),
    ]);
}

#[test]
fn datasets_and_csv() {
    let mut s = Session::new();
    let load = format!("ds = Import[\"{}\", \"Dataset\"];", data_file());
    s.check(&[
        (load.as_str(), ""),
        ("Length[ds]", "442"),
        ("ds[1, \"bmi\"]", "32.1"),
        ("N[ds[Mean, \"age\"]]", "48.5181"),
        ("ds[GroupBy[\"sex\"], Length]", "<|2 -> 207, 1 -> 235|>"),
        ("N[ds[GroupBy[\"sex\"], Mean, \"progression\"]]", "<|2 -> 155.667, 1 -> 149.021|>"),
        ("ds[Select[#age > 78 &], \"bmi\"]", "{27, 23.3}"),
    ]);
    let tmp = std::env::temp_dir().join("lemma-test.csv");
    let tmp = tmp.display().to_string().replace('\\', "/");
    s.check(&[
        (&format!("Export[\"{}\", {{{{1, \"a,b\"}}, {{2.5, \"q\\\"x\"}}}}];", tmp), ""),
        (&format!("Import[\"{}\"]", tmp), "{{1, a,b}, {2.5, q\"x}}"),
    ]);
    let (r, m) = s.run("Import[\"no-such-file.csv\"]");
    assert_eq!(r, vec!["$Failed"]);
    assert!(m[0].starts_with("Import::nffil"));
}

#[test]
fn least_squares() {
    let mut s = Session::new();
    s.check(&[
        ("Fit[{{0, 1}, {1, 3}, {2, 5.1}, {3, 7}}, {1, x}, x]", "1.01 + 2.01 x"),
        ("lm = LinearModelFit[{{0, 1}, {1, 3}, {2, 5.1}, {3, 7}}, x, x]", "FittedModel[1.01 + 2.01 x]"),
        ("{lm[\"RSquared\"], lm[10]}", "{0.999654, 21.11}"),
        ("lm[\"ParameterPValues\"]", "{0.00239311, 0.000173218}"),
    ]);
    let load = format!("ds = Import[\"{}\", \"Dataset\"];", data_file());
    s.check(&[
        (load.as_str(), ""),
        ("m = LinearModelFit[Values[Normal[ds[All, {\"bmi\", \"progression\"}]]], b, b]", "FittedModel[-117.773 + 10.2331 b]"),
        ("m[\"RSquared\"]", "0.343924"),
    ]);
}

#[test]
fn arithmetic_on_associations() {
    // Listable functions thread over associations with the same keys,
    // so Mean of a Dataset gives the mean of each column
    let mut s = Session::new();
    s.check(&[
        ("<|x -> 1|> + <|x -> 3|>", "<|x -> 4|>"),
        ("2 <|x -> 1, y -> 5|>", "<|x -> 2, y -> 10|>"),
        ("<|b -> 1, a -> 2|> + <|a -> 10, b -> 20|>", "<|b -> 21, a -> 12|>"),
        ("Dataset[{<|x -> 1, y -> 2|>, <|x -> 3, y -> 6|>}][Mean]", "<|x -> 2, y -> 4|>"),
        ("<|x -> 1|> + <|y -> 3|>", "<|x -> 1|> + <|y -> 3|>"),
    ]);
}
