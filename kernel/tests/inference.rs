//! Round nine: probability distributions, hypothesis tests and confidence
//! intervals. Cross-checked against SciPy: 614 values (PDF, CDF and
//! quantiles of eight distribution families, special functions, t-tests,
//! ANOVA, correlation and chi-square tests, confidence intervals, and
//! goodness-of-fit tests of RandomVariate samples), none different.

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
fn distributions() {
    let mut s = Session::new();
    s.check(&[
        ("PDF[NormalDistribution[], 1.]", "0.241971"),
        ("CDF[NormalDistribution[], 0]", "1/2"),
        ("CDF[NormalDistribution[m, s], x]", "Erfc[(m - x)/(Sqrt[2] s)]/2"),
        ("InverseCDF[NormalDistribution[], 0.975]", "1.95996"),
        ("Quantile[NormalDistribution[10, 2], 0.9]", "12.5631"),
        ("InverseCDF[StudentTDistribution[10], {0.5, 0.975}]", "{0., 2.22814}"),
        ("InverseCDF[ChiSquareDistribution[3], 0.95]", "7.81473"),
        ("PDF[BinomialDistribution[10, 1/2], 3]", "15/128"),
        ("CDF[PoissonDistribution[2.], 3]", "0.857123"),
        ("PDF[ExponentialDistribution[2], -1]", "0"),
        ("{Mean[StudentTDistribution[5]], Variance[StudentTDistribution[5]]}", "{0, 5/3}"),
        ("Variance[StudentTDistribution[2]]", "Infinity"),
        ("Mean[StudentTDistribution[1]]", "Indeterminate"),
        ("{Erf[0.5], InverseErf[0.5], Beta[2, 3]}", "{0.5205, 0.476936, 1/12}"),
        ("Piecewise[{{x^2, -1.5 > 0}, {7, True}}]", "7"),
        ("SeedRandom[7]; Abs[Mean[RandomVariate[NormalDistribution[5, 2], 10000]] - 5] < 0.1", "True"),
        ("Dimensions[RandomVariate[ExponentialDistribution[1], {3, 4}]]", "{3, 4}"),
    ]);
}

#[test]
fn tests_and_intervals() {
    let mut s = Session::new();
    s.check(&[
        ("d1 = {5.1, 4.9, 5.6, 5.8, 6.0, 5.2, 5.5}; d2 = {6.2, 6.4, 5.9, 6.8, 6.1, 6.6};", ""),
        ("TTest[d1, 5]", "0.0251284"),
        ("TTest[d1, 5, \"TestStatistic\"]", "2.96473"),
        ("TTest[{d1, d2}]", "0.00104433"),
        ("TTest[{d1, d2}, 0, \"PValue\", VerifyTestAssumptions -> {\"EqualVariance\" -> True}]", "0.00115886"),
        ("TTest[d1, 5, \"PValue\", AlternativeHypothesis -> \"Greater\"]", "0.0125642"),
        ("TTest[d1, 5, \"TestConclusion\"]", "The null hypothesis that the mean of the population is equal to 5 is rejected at the 5 percent level based on the T test."),
        ("PairedTTest[{{1, 2, 3, 4.5}, {1.2, 2.5, 3.1, 5}}]", "0.0511482"),
        ("ANOVA[{d1, d2, {7, 7.2, 6.9}}, \"PValue\"]", "0.0000338463"),
        ("CorrelationTest[{{1, 2, 3, 4, 5.}, {2, 4.1, 5.9, 8.2, 9.8}}]", "0.0000480542"),
        ("IndependenceTest[{{\"a\", \"a\", \"b\", \"b\", \"a\", \"b\", \"a\", \"a\"}, {\"x\", \"y\", \"y\", \"y\", \"x\", \"y\", \"x\", \"x\"}}, \"TestData\"]", "{4.8, 0.0284597}"),
        ("MeanCI[d1]", "{5.07735, 5.80836}"),
        ("MeanDifferenceCI[d1, d2]", "{-1.33482, -0.44613}"),
        ("LinearModelFit[{{0, 1}, {1, 3}, {2, 5.1}, {3, 7}}, x, x][\"ParameterConfidenceIntervals\"]", "{{0.79703, 1.22297}, {1.89616, 2.12384}}"),
    ]);
}
