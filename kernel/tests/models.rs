//! Round thirteen: predictive modeling. Logistic regression with full
//! statistics, Classify and ClassifierMeasurements, train/test tools, k-means
//! and principal components. validation/check_models.py compares all of these
//! with statsmodels and scikit-learn on random problems; these tests pin
//! hand-checked cases.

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


const EXAM: &str = "exam = {{0.5,0},{0.75,0},{1.,0},{1.25,0},{1.5,0},{1.75,0},{1.75,1},{2.,0},{2.25,1},{2.5,0},{2.75,1},{3.,0},{3.25,1},{3.5,0},{4.,1},{4.25,1},{4.5,1},{4.75,1},{5.,1},{5.5,1}};";

#[test]
fn logistic_regression() {
    // the hours-of-study example on Wikipedia's logistic regression page
    let mut s = Session::new();
    s.run(EXAM);
    s.run("lm = LogitModelFit[exam, x, x];");
    s.check(&[
        ("lm[\"BestFitParameters\"]", "{-4.07771, 1.50465}"),
        ("lm[\"ParameterErrors\"]", "{1.76099, 0.628721}"),
        ("lm[\"ParameterPValues\"]", "{0.0205815, 0.0167028}"),
        ("{lm[\"Deviance\"], lm[\"NullDeviance\"], lm[\"AIC\"]}", "{16.0598, 27.7259, 20.0598}"),
        // two hours of study: a one-in-four chance of passing
        ("lm[2.]", "0.255703"),
        ("lm[\"LikelihoodRatioStatistic\"] == lm[\"NullDeviance\"] - lm[\"Deviance\"]", "True"),
        ("Round[Total[lm[\"PredictedResponse\"]], 10^-6] == Total[exam[[All, 2]]]", "True"),
    ]);
    let (_, msgs) = s.run("LogitModelFit[{{1, 0}, {2, 0}, {3, 1}, {4, 1}}, x, x]");
    assert!(msgs.iter().any(|m| m.contains("::sep")), "perfect separation should warn: {:?}", msgs);
}

#[test]
fn classify_and_measure() {
    let mut s = Session::new();
    s.run("c = Classify[{1 -> \"a\", 2 -> \"a\", 3 -> \"b\", 4 -> \"b\", 2.6 -> \"a\", 2.4 -> \"b\"}, Method -> \"LogisticRegression\"];");
    s.check(&[
        ("c", "ClassifierFunction[LogisticRegression, 2 classes, 1 feature, 6 examples]"),
        ("{c[0], c[{0, 10}], c[\"Classes\"], c[\"Method\"]}", "{a, {a, b}, {a, b}, LogisticRegression}"),
        ("c[3, \"Probabilities\"]", "<|a -> 0.378753, b -> 0.621247|>"),
        ("c[3, \"Probability\" -> \"b\"] + c[3, \"Probability\" -> \"a\"]", "1."),
    ]);
    s.run("cm = ClassifierMeasurements[c, {1 -> \"a\", 4 -> \"b\", 2.5 -> \"a\", 3.5 -> \"a\"}];");
    s.check(&[
        ("cm", "ClassifierMeasurementsObject[2 classes, 4 test examples]"),
        ("cm[\"Accuracy\"]", "0.75"),
        // rows are the actual class, columns the predicted one
        ("cm[\"ConfusionMatrix\"]", "{{2, 1}, {0, 1}}"),
        ("cm[{\"Precision\", \"Recall\"}]", "{<|a -> 1., b -> 0.5|>, <|a -> 0.666667, b -> 1.|>}"),
        ("cm[\"F1Score\"]", "<|a -> 0.8, b -> 0.666667|>"),
        ("cm[\"AreaUnderROCCurve\"]", "<|a -> 1., b -> 1.|>"),
    ]);
    let (res, msgs) = s.run("Classify[{1 -> \"a\", 2 -> \"b\"}, Method -> \"RandomForest\"]");
    assert!(res[0].starts_with("Classify["), "{:?}", res);
    assert!(msgs.iter().any(|m| m.contains("::meth")), "{:?}", msgs);
}

#[test]
fn sampling_and_splits() {
    let mut s = Session::new();
    s.check(&[
        ("SeedRandom[7]; a = RandomSample[Range[10]]; SeedRandom[7]; a == RandomSample[Range[10]]", "True"),
        ("Sort[a] == Range[10]", "True"),
        ("SeedRandom[7]; RandomSample[Range[10], 3] == Take[a, 3]", "True"),
        ("SeedRandom[3]; Length[RandomChoice[{1, 2, 3}, 20]]", "20"),
        ("TakeDrop[{1, 2, 3, 4, 5}, 2]", "{{1, 2}, {3, 4, 5}}"),
        ("TakeDrop[{1, 2, 3, 4, 5}, -2]", "{{4, 5}, {1, 2, 3}}"),
        ("{Log10[1000], Log2[8], Log10[2.], Boole[{True, False, 1 > 2}]}", "{3, 3, 0.30103, {1, 0, 0}}"),
        ("{Log10[0], Log2[0.]}", "{-Infinity, -Infinity}"),
        ("ConstantArray[1, {0, 3}]", "{}"),
    ]);
    // a trillion draws used to abort the process trying to allocate them
    for big in ["RandomChoice[{1}, 10^12]", "ConstantArray[1, 10^12]", "ConstantArray[0, {10^6, 10^6}]"] {
        let (_, msgs) = s.run(big);
        assert!(msgs.iter().any(|m| m.contains("::toolong")), "{}: {:?}", big, msgs);
    }
}

#[test]
fn clusters_and_components() {
    let mut s = Session::new();
    s.check(&[
        ("FindClusters[{1, 2, 1.5, 10, 11, 10.5}, 2]", "{{1, 2, 1.5}, {10, 11, 10.5}}"),
        ("ClusteringComponents[{1, 2, 1.5, 10, 11, 10.5}, 2]", "{1, 1, 1, 2, 2, 2}"),
        ("FindClusters[{1, 2, 1.5, 10, 11, 10.5} -> {\"a\", \"b\", \"c\", \"d\", \"e\", \"f\"}, 2]", "{{a, b, c}, {d, e, f}}"),
        ("FindClusters[{{0, 0} -> 1, {0, 1} -> 2, {9, 9} -> 3}, 2]", "{{1, 2}, {3}}"),
        ("Round[PrincipalComponents[{{1., 2.}, {2., 4.1}, {3., 5.9}, {4., 8.}}], 0.001]", "{{-3.354, 0.013}, {-1.029, -0.041}, {1.029, 0.041}, {3.354, -0.013}}"),
    ]);
    let (_, msgs) = s.run("FindClusters[{1, 2, 3}]");
    assert!(msgs.iter().any(|m| m.contains("::k")), "{:?}", msgs);
}

#[test]
fn churn_notebook_cells_parse() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/churn-model.lnb");
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for c in v["cells"].as_array().unwrap() {
        let src = c["input"].as_str().unwrap();
        for (_, stmt) in lemma_kernel::parse::statements(src) {
            assert!(lemma_kernel::parse::parse_one(&stmt).is_ok(), "does not parse:\n{}", stmt);
        }
    }
}
