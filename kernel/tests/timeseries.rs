//! Round fourteen: time series. Processes, simulation, ARIMA and seasonal
//! ARIMA fitting by exact maximum likelihood, forecasts and prediction
//! limits, correlation functions and the Ljung-Box test.
//! validation/check_forecast.py compares all of these with statsmodels on
//! random problems; the values pinned here were checked against it too.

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
fn processes_and_correlation_functions() {
    let mut s = Session::new();
    s.check(&[
        // AR(1): rho(h) = a^h; MA(1): rho(1) = b / (1 + b^2), 0 after
        ("CorrelationFunction[ARProcess[{0.5}, 1], {4}]", "{1., 0.5, 0.25, 0.125, 0.0625}"),
        ("Round[CorrelationFunction[MAProcess[{0.5}, 2.], {3}], 10.^-12]", "{1., 0.4, 0., 0.}"),
        ("CorrelationFunction[ARProcess[{0.5}, 1], 2]", "0.25"),
        ("Round[PartialCorrelationFunction[ARProcess[{0.5, 0.2}, 1], {3}], 10.^-12]", "{0.625, 0.2, 0.}"),
        // sample functions (checked against statsmodels' acf and pacf)
        ("CorrelationFunction[{1, 3, 2, 5, 4, 6, 5, 8, 7, 9}, {3}]", "{1., 0.45, 0.5, -0.0333333}"),
        ("PartialCorrelationFunction[{1, 3, 2, 5, 4, 6, 5, 8, 7, 9}, {3}]", "{0.45, 0.373041, -0.498554}"),
        // Ljung-Box, Box-Pierce, and the automatic lag Ceiling[Log[n]]
        ("AutocorrelationTest[{1, 3, 2, 5, 4, 6, 5, 8, 7, 9}, 2, \"TestStatistic\"]", "6.45"),
        ("AutocorrelationTest[{1, 3, 2, 5, 4, 6, 5, 8, 7, 9}, 2]", "0.0397558"),
        ("AutocorrelationTest[{1, 3, 2, 5, 4, 6, 5, 8, 7, 9}, 2, \"BoxPierce\"]", "0.10409"),
        ("AutocorrelationTest[{1, 3, 2, 5, 4, 6, 5, 8, 7, 9}]", "0.0908912"),
    ]);
    let (_, msgs) = s.run("CorrelationFunction[ARIMAProcess[{0.5}, 1, {}, 1], {3}]");
    assert!(msgs.iter().any(|m| m.contains("::nonst")), "{:?}", msgs);
}

#[test]
fn simulation_repeats_with_a_seed() {
    let mut s = Session::new();
    s.check(&[
        ("SeedRandom[1]; a = RandomFunction[ARMAProcess[{0.5}, {0.2}, 1], {100}]; Length[a]", "100"),
        ("SeedRandom[1]; a == RandomFunction[ARMAProcess[{0.5}, {0.2}, 1], {100}]", "True"),
        ("Length[RandomFunction[ARIMAProcess[{}, 1, {}, 1], {5, 9}]]", "5"),
        ("SeedRandom[2]; Abs[Mean[RandomFunction[ARProcess[10, {0.5}, 1], {4000}]] - 20] < 0.2", "True"),
    ]);
}

#[test]
fn arima_fit_and_forecast() {
    // statsmodels' ARIMA on the same data: log-likelihood -270.773913,
    // coefficients 0.45838, 0.256945, standard errors 0.117704, 0.112469,
    // forecasts -62.3481, -62.0434, 95% limits {-65.262, -59.4342}
    let mut s = Session::new();
    s.run("SeedRandom[42]; y = RandomFunction[ARIMAProcess[{0.5}, 1, {0.3}, 2.], {150}];");
    s.run("m = TimeSeriesModelFit[y, {\"ARIMA\", {1, 1, 1}}];");
    s.check(&[
        ("m", "TimeSeriesModel[ARIMA, {1, 1, 1}]"),
        ("Round[m[\"LogLikelihood\"], 0.001]", "-270.774"),
        ("Round[m[\"BestFitParameters\"], 0.0001]", "{0.4584, 0.257}"),
        ("Round[m[\"ParameterStandardErrors\"], 0.0001]", "{0.1177, 0.1125}"),
        ("Round[{m[151], m[152]}, 0.001]", "{-62.348, -62.043}"),
        ("Round[m[\"PredictionLimits\"][151], 0.001]", "{-65.262, -59.434}"),
        ("m[150] == Last[y]", "True"),
        ("Length[m[\"FitResiduals\"]]", "149"),
        ("m[\"AIC\"] == -2 m[\"LogLikelihood\"] + 2 3", "True"),
        ("TimeSeriesForecast[m, {2}][[All, 1]]", "{151, 152}"),
        ("Head[m[\"Process\"]]", "ARIMAProcess"),
        // forecasting from the fitted process gives the same numbers
        ("Round[TimeSeriesForecast[m[\"Process\"], y, {2}][[All, 2]], 0.001]", "{-62.348, -62.043}"),
    ]);
}

#[test]
fn seasonal_fit() {
    // statsmodels: log-likelihood -105.363508, coefficients 0.319331, -0.581794,
    // forecasts at steps 1 and 4: -2.36883, -3.60618
    let mut s = Session::new();
    s.run("SeedRandom[8]; z = RandomFunction[SARIMAProcess[{0.4}, 0, {}, {4, {}, 1, {-0.5}}, 1.], {80}];");
    s.run("m = TimeSeriesModelFit[z, {\"SARIMA\", {{1, 0, 0}, {0, 1, 1}, 4}}];");
    s.check(&[
        ("m", "TimeSeriesModel[SARIMA, {{1, 0, 0}, {0, 1, 1}, 4}]"),
        ("Round[m[\"LogLikelihood\"], 0.001]", "-105.364"),
        ("Round[m[\"BestFitParameters\"], 0.0001]", "{0.3193, -0.5818}"),
        ("Round[{m[81], m[84]}, 0.001]", "{-2.369, -3.606}"),
        ("Head[m[\"Process\"]]", "SARIMAProcess"),
    ]);
}

#[test]
fn order_selection() {
    let mut s = Session::new();
    // a random walk of AR(1) steps: ARIMA(1, 1, 0), not a model with a unit MA root
    s.run("SeedRandom[5]; w = Accumulate[RandomFunction[ARMAProcess[{0.5}, {}, 1.], {400}]];");
    s.check(&[
        ("TimeSeriesModelFit[w]", "TimeSeriesModel[ARIMA, {1, 1, 0}]"),
        ("TimeSeriesModelFit[w, {\"ARIMA\", {1 ;; 2, 1, 0}}, Method -> {\"SelectionCriterion\" -> \"BIC\"}][\"Order\"]", "{1, 1, 0}"),
        ("Length[TimeSeriesModelFit[w, {\"ARIMA\", {{0, 1}, 1, {0, 1}}}][\"CandidateModels\"]]", "4"),
    ]);
    // seasonal data with the period found from the data
    s.run("SeedRandom[7]; v = RandomFunction[SARIMAProcess[{0.3}, 0, {}, {12, {}, 1, {-0.6}}, 1.], {240}];");
    s.check(&[("TimeSeriesModelFit[v, {\"SARIMA\", 12}]", "TimeSeriesModel[SARIMA, {{1, 0, 0}, {0, 1, 1}, 12}]")]);
}

#[test]
fn dated_series() {
    let mut s = Session::new();
    s.run("d = Table[{DateObject[{2020, i, 1}], 100 + 10 Sin[2 Pi i/12] + i + If[OddQ[i], 0.5, -0.5]}, {i, 48}];");
    s.run("m = TimeSeriesModelFit[d, {\"SARIMA\", {{1, 0, 0}, {0, 1, 0}, Automatic}}];");
    s.check(&[
        ("m[\"Order\"]", "{{1, 0, 0}, {0, 1, 0}, 12}"),
        ("TimeSeriesForecast[m, {2}][[All, 1]]", "{Mon 1 Jan 2024, Thu 1 Feb 2024}"),
        ("m[DateObject[{2024, 2, 1}]] == m[50]", "True"),
        ("m[DateObject[{2020, 3, 1}]] == d[[3, 2]]", "True"),
        ("TimeSeriesForecast[m, {0, 1}][[1]] == Last[d]", "True"),
    ]);
}

#[test]
fn same_model_in_other_units() {
    // Lemma's likelihood of the differenced series does not depend on units
    let mut s = Session::new();
    s.run("SeedRandom[3]; y = RandomFunction[ARIMAProcess[{0.6}, 1, {}, 1.], {120}];");
    s.check(&[
        ("a = TimeSeriesModelFit[y, {\"ARIMA\", {1, 1, 0}}]; b = TimeSeriesModelFit[10^6 y, {\"ARIMA\", {1, 1, 0}}]; Max[Abs[a[\"BestFitParameters\"] - b[\"BestFitParameters\"]]] < 10^-8", "True"),
        ("Abs[b[\"ErrorVariance\"]/a[\"ErrorVariance\"] - 10^12] < 10^4", "True"),
    ]);
}

#[test]
fn bad_input() {
    let mut s = Session::new();
    for (input, msg) in [
        ("TimeSeriesModelFit[{1, 2, 3}]", "::short"),
        ("TimeSeriesModelFit[{1, 2, x, 4, 5}]", "::data"),
        ("TimeSeriesModelFit[Range[40], \"GARCH\"]", "::fam"),
        ("TimeSeriesModelFit[Range[40], {\"ARMA\", {1, 2, 3}}]", "::spec"),
        ("TimeSeriesModelFit[Range[40] + 0., \"SARIMA\"]", "::season"),
        ("TimeSeriesModelFit[{{DateObject[{2020, 1, 1}], 1}, {DateObject[{2020, 1, 3}], 2}, {DateObject[{2020, 1, 4}], 3}, {DateObject[{2020, 1, 9}], 2}, {DateObject[{2020, 1, 10}], 2}}]", "::step"),
        ("TimeSeriesForecast[ARProcess[{0.5}, 1], {1, 2, 3}, {0}]", "::hor"),
        ("AutocorrelationTest[{1, 2, 3, 4}, 10]", "::lag"),
        ("TimeSeriesModelFit[Range[20], {\"SARIMA\", 400}]", "::seasonlen"),
        ("TimeSeriesModelFit[Range[40] + 0., ConfidenceLevel -> 2]", "::cl"),
        ("AutocorrelationTest[{1, 2, 3, 4, 5}, 2, \"Nope\"]", "AutocorrelationTest::nprop"),
    ] {
        let (res, msgs) = s.run(input);
        let head = &input[..input.find('[').unwrap() + 1];
        assert!(res[0].starts_with(head), "{} should stay unevaluated: {:?}", input, res);
        assert!(msgs.iter().any(|m| m.contains(msg)), "{}: {:?}", input, msgs);
    }
}

#[test]
fn forecast_notebook_cells_parse() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/forecast.lnb");
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for c in v["cells"].as_array().unwrap() {
        let src = c["input"].as_str().unwrap();
        for (_, stmt) in lemma_kernel::parse::statements(src) {
            assert!(lemma_kernel::parse::parse_one(&stmt).is_ok(), "does not parse:\n{}", stmt);
        }
    }
}
