//! Data and statistics: associations and datasets, CSV import and export,
//! descriptive statistics, grouping, least-squares models and charts.

pub mod assoc;
pub mod charts;
pub mod describe;
pub mod dist;
pub mod tests;
pub mod fit;
pub mod io;
pub mod dates;
pub mod excel;
pub mod learn;
pub mod ts;
pub mod rank;
pub mod share;
pub mod sql;

use crate::eval::{Kernel, R};
use crate::expr::Expr;

pub(crate) fn c(h: &str, a: Vec<Expr>) -> Expr {
    Expr::call(h, a)
}
pub(crate) fn plus(a: Vec<Expr>) -> Expr {
    c("Plus", a)
}
pub(crate) fn times(a: Vec<Expr>) -> Expr {
    c("Times", a)
}
pub(crate) fn pow(b: Expr, e: Expr) -> Expr {
    c("Power", vec![b, e])
}
pub(crate) fn rule(a: Expr, b: Expr) -> Expr {
    c("Rule", vec![a, b])
}
pub(crate) use assoc::values;

/// Functions that also act on lists elsewhere, extended to associations and
/// datasets; tried before the list built-ins.
pub fn call_first(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    // operator forms such as Select[crit] stay as they are, to be applied later
    if OPERATOR_FORMS.contains(&name) && e.args().len() == 1 && !(e.args()[0].is_list() || e.args()[0].has_head("Association") || e.args()[0].has_head("Dataset")) {
        return Some(Ok(None));
    }
    // moments and quantiles of a distribution
    if matches!(name, "Mean" | "Variance" | "StandardDeviation" | "Median" | "Quantile") {
        if let Some(d) = e.args().first() {
            if dist::is_distribution(d) {
                return match dist::moment(k, name, d, &e.args()[1..]) {
                    Ok(None) => None,
                    r => Some(r),
                };
            }
        }
    }
    if !matches!(name, "Map" | "Select" | "SortBy" | "Sort" | "ReverseSort" | "Round" | "Total" | "Mean" | "Max" | "Min" | "Length" | "Normal" | "Part") {
        return None;
    }
    match assoc::list_like(k, name, e) {
        Ok(None) => None,
        r => Some(r),
    }
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    if let Some(r) = dist::call(k, name, e) {
        return Some(r);
    }
    if let Some(r) = tests::call(k, name, e) {
        return Some(r);
    }
    if let Some(r) = describe::call(k, name, e) {
        return Some(r);
    }
    if let Some(r) = charts::call(k, name, e) {
        return Some(r);
    }
    if let Some(r) = io::call(k, name, e) {
        return Some(r);
    }
    if let Some(r) = dates::call(k, name, e) {
        return Some(r);
    }
    if let Some(r) = sql::call(k, name, e) {
        return Some(r);
    }
    if let Some(r) = rank::call(k, name, e) {
        return Some(r);
    }
    if let Some(r) = learn::call(k, name, e) {
        return Some(r);
    }
    if let Some(r) = ts::call(k, name, e) {
        return Some(r);
    }
    match name {
        "Fit" => return Some(fit::fit(k, e, false)),
        "LinearModelFit" => return Some(fit::fit(k, e, true)),
        _ => {}
    }
    match assoc::call(k, name, e) {
        Some(Ok(None)) => None,
        r => r,
    }
}

/// Functions with an operator form: f[x][data] = f[data, x].
pub const OPERATOR_FORMS: &[&str] = &["Select", "SortBy", "GroupBy", "GatherBy", "CountsBy", "Map", "Apply", "KeySortBy", "MaximalBy", "MinimalBy", "DeleteDuplicatesBy", "Lookup", "KeyTake", "KeyDrop", "Cases", "DeleteCases", "Count", "MemberQ", "StringStartsQ", "StringEndsQ", "StringContainsQ", "TakeLargest", "TakeSmallest", "MatchQ", "FreeQ", "StringMatchQ"];

pub const NAMES: &[&str] = &[
    "Association", "AssociationQ", "AssociationThread", "Keys", "Values", "Lookup", "KeyExistsQ", "KeySort", "KeyTake",
    "KeyDrop", "KeyValueMap", "Key", "Missing", "MissingQ", "DeleteMissing", "Dataset", "Tally", "Counts", "CountsBy",
    "Gather", "GatherBy", "GroupBy", "Commonest", "Median", "Variance", "StandardDeviation", "MeanDeviation",
    "MedianDeviation", "CentralMoment", "Skewness", "Kurtosis", "RootMeanSquare", "GeometricMean", "HarmonicMean",
    "Quantile", "Quartiles", "InterquartileRange", "Standardize", "MinMax", "Covariance", "Correlation", "BinCounts",
    "Histogram", "HistogramList", "BarChart", "BoxWhiskerChart", "MatrixPlot", "ChartLabels", "ChartLegends", "Ticks", "Fit",
    "LinearModelFit", "FittedModel", "Import", "Directory", "SetDirectory", "FileNames", "ReverseSort", "JoinAcross",
];
