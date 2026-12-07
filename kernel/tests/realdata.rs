//! Round eleven: real-world data. Dates and time series, Excel files, SQL
//! databases, joins and pivot tables, and the two example notebooks.

use lemma_kernel::{Kernel, Output};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

struct Session {
    k: Kernel,
    log: Rc<RefCell<Vec<Output>>>,
}

impl Session {
    fn new() -> Session {
        Session::in_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples"))
    }
    fn in_dir(dir: PathBuf) -> Session {
        let log = Rc::new(RefCell::new(Vec::new()));
        let l2 = log.clone();
        let mut k = Kernel::new(Box::new(move |o| l2.borrow_mut().push(o)));
        k.dir = Some(dir);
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

/// A fresh directory with a copy of the CO2 data, for tests that write files.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lemma-test-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("data")).unwrap();
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/data/co2.csv");
    std::fs::copy(ex, dir.join("data/co2.csv")).unwrap();
    dir
}

#[test]
fn dates() {
    let mut s = Session::new();
    s.check(&[
        ("DateList[DateObject[{2024, 2, 29}]]", "{2024, 2, 29, 0, 0, 0.}"),
        ("DateString[DateObject[{2024, 2, 29}], \"ISODate\"]", "2024-02-29"),
        ("DayName[DateObject[{2024, 2, 29}]]", "Thursday"),
        ("LeapYearQ /@ {1900, 2000, 2023, 2024}", "{False, True, False, True}"),
        // adding a month to January 31 lands on the last day of February
        ("DateString[DatePlus[DateObject[{2024, 1, 31}], {1, \"Month\"}], \"ISODate\"]", "2024-02-29"),
        ("DateString[DatePlus[DateObject[{2023, 12, 25}], 10], \"ISODate\"]", "2024-01-04"),
        ("DateDifference[DateObject[{2024, 1, 1}], DateObject[{2024, 3, 1}]]", "60"),
        ("DateDifference[DateObject[{1958, 3, 29}], DateObject[{2001, 12, 29}], \"Year\"]", "43.75"),
        ("Length[DateRange[DateObject[{2024, 1, 1}], DateObject[{2024, 12, 31}]]]", "366"),
        ("AbsoluteTime[DateObject[{1900, 1, 2}]]", "86400"),
        ("UnixTime[DateObject[{1970, 1, 2, 0, 0, 0}]]", "86400"),
        ("DateValue[DateObject[{2001, 12, 29}], {\"Year\", \"Month\"}]", "{2001, 12}"),
        ("DateObject[{2024, 3, 1}] > DateObject[{2024, 2, 29}]", "True"),
        ("DateString[Max[{DateObject[{2020, 5, 1}], DateObject[{2021, 1, 1}], DateObject[{2019, 9, 9}]}], \"ISODate\"]", "2021-01-01"),
        ("DateObjectQ /@ {DateObject[{2024, 1, 1}], 2024}", "{True, False}"),
    ]);
}

#[test]
fn time_series() {
    let mut s = Session::new();
    s.check(&[
        ("MovingAverage[{1, 2, 3, 4, 5}, 3]", "{2, 3, 4}"),
        ("MovingAverage[{1., 2., 4.}, 2]", "{1.5, 3.}"),
        ("MovingMedian[{1, 9, 2, 8, 3}, 3]", "{2, 8, 3}"),
        ("ExponentialMovingAverage[{1, 2, 3}, 1/2]", "{1, 3/2, 9/4}"),
        ("Ratios[{1, 2, 6, 24}]", "{2, 3, 4}"),
        ("Mod[{0, 12, 13}, 12, 1]", "{12, 12, 1}"),
    ]);
}

#[test]
fn csv_dates_come_in_as_dates() {
    let mut s = Session::new();
    s.run("co2 = Import[\"data/co2.csv\", \"Dataset\"]");
    s.check(&[
        ("Length[co2]", "2284"),
        ("DateObjectQ[co2[1, \"date\"]]", "True"),
        ("DateString[co2[-1, \"date\"], \"ISODate\"]", "2001-12-29"),
        ("co2[Count[_Missing], \"co2\"]", "59"),
        // monthly means, checked by hand against the file
        ("Take[Values[co2[Select[!MissingQ[#co2] &]][GroupBy[DateValue[#date, {\"Year\", \"Month\"}] &], Mean, \"co2\"]], 3]", "{316.1, 317.2, 317.433}"),
    ]);
}

#[test]
fn excel_round_trip() {
    let dir = scratch("excel");
    let mut s = Session::in_dir(dir.clone());
    s.run("ds = Dataset[{<|\"name\" -> \"a\", \"n\" -> 1, \"x\" -> 2.5, \"day\" -> DateObject[{2024, 2, 29}], \"ok\" -> True|>, <|\"name\" -> \"b\", \"n\" -> 2, \"x\" -> Missing[], \"day\" -> DateObject[{1999, 12, 31}], \"ok\" -> False|>}]");
    s.check(&[
        ("Export[\"t.xlsx\", {\"Summary\" -> {{\"region\", \"units\"}, {\"West\", 15}, {\"East\", 7}}, \"Raw\" -> ds}]", "t.xlsx"),
        ("Import[\"t.xlsx\", \"Sheets\"]", "{Summary, Raw}"),
        ("Import[\"t.xlsx\", {\"Data\", \"Summary\"}]", "{{region, units}, {West, 15}, {East, 7}}"),
        ("Import[\"t.xlsx\", {\"Dataset\", \"Raw\"}] === ds", "True"),
        // "Data" alone is every sheet, as in Mathematica
        ("Import[\"t.xlsx\", {\"Data\", 1}] === First[Import[\"t.xlsx\", \"Data\"]]", "True"),
        ("Length[Import[\"t.xlsx\", \"Data\"]]", "2"),
    ]);
    assert!(dir.join("t.xlsx").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn sql() {
    let mut s = Session::new();
    s.run("conn = OpenSQLConnection[JDBC[\"SQLite(Memory)\"]]");
    s.check(&[
        ("SQLExecute[conn, \"CREATE TABLE t (name TEXT, n INTEGER, x REAL, day TEXT)\"]", "0"),
        ("SQLInsert[conn, \"t\", {\"name\", \"n\", \"x\", \"day\"}, {{\"a\", 1, 2.5, DateObject[{2024, 2, 29}]}, {\"b\", 2, Missing[], DateObject[{1999, 12, 31}]}}]", "2"),
        ("SQLInsert[conn, \"t\", Dataset[{<|\"name\" -> \"c\", \"n\" -> 3|>}]]", "1"),
        ("SQLTableNames[conn]", "{t}"),
        ("SQLColumnNames[conn, \"t\"]", "{{t, name}, {t, n}, {t, x}, {t, day}}"),
        ("SQLExecute[conn, \"SELECT name, n FROM t ORDER BY n\"]", "{{a, 1}, {b, 2}, {c, 3}}"),
        ("SQLExecute[conn, \"SELECT SUM(n), COUNT(x) FROM t\", \"ShowColumnHeadings\" -> True]", "{{SUM(n), COUNT(x)}, {6, 1}}"),
        // parameters are bound, not pasted into the SQL
        ("SQLExecute[conn, \"SELECT n FROM t WHERE name = `1`\", {\"b' OR '1'='1\"}]", "{}"),
        ("SQLExecute[conn, \"SELECT n FROM t WHERE n > `1` AND n < `2`\", {1, 3}]", "{{2}}"),
        // dates come back as dates, NULL as Null (Missing[] in a Dataset)
        ("DateObjectQ[SQLExecute[conn, \"SELECT day FROM t WHERE n = 1\"][[1, 1]]]", "True"),
        ("SQLExecute[conn, \"SELECT x FROM t WHERE n = 2\"]", "{{Null}}"),
        ("SQLExecute[conn, \"SELECT n, x FROM t WHERE n = 2\", \"Dataset\"] === Dataset[{<|\"n\" -> 2, \"x\" -> Missing[]|>}]", "True"),
        ("SQLExecute[conn, \"UPDATE t SET n = n * 10\"]", "3"),
        ("SQLExecute[conn, \"SELECT nope FROM t\"]", "$Failed"),
        ("CloseSQLConnection[conn]; SQLExecute[conn, \"SELECT 1\"]", "$Failed"),
        ("OpenSQLConnection[JDBC[\"MySQL\", \"x\"]]", "$Failed"),
    ]);
}

#[test]
fn joins() {
    let mut s = Session::new();
    s.run("a = {<|\"id\" -> 1, \"name\" -> \"Ann\"|>, <|\"id\" -> 2, \"name\" -> \"Bo\"|>, <|\"id\" -> 3, \"name\" -> \"Cy\"|>}");
    s.run("b = {<|\"id\" -> 1, \"dept\" -> \"X\"|>, <|\"id\" -> 1, \"dept\" -> \"Y\"|>, <|\"id\" -> 4, \"dept\" -> \"Z\"|>}");
    s.check(&[
        ("JoinAcross[a, b, \"id\"]", "{<|id -> 1, name -> Ann, dept -> X|>, <|id -> 1, name -> Ann, dept -> Y|>}"),
        ("Length /@ {JoinAcross[a, b, \"id\", \"Left\"], JoinAcross[a, b, \"id\", \"Right\"], JoinAcross[a, b, \"id\", \"Outer\"]}", "{4, 3, 5}"),
        ("Last[JoinAcross[a, b, \"id\", \"Outer\"]]", "<|id -> 4, name -> Missing[], dept -> Z|>"),
        ("JoinAcross[a, {<|\"pid\" -> 2, \"dept\" -> \"Q\"|>}, \"id\" -> \"pid\"]", "{<|id -> 2, name -> Bo, dept -> Q|>}"),
        ("Head[JoinAcross[Dataset[a], b, Key[\"id\"]]]", "Dataset"),
        ("Length[JoinAcross[Table[<|\"k\" -> i|>, {i, 20000}], Table[<|\"k\" -> i, \"w\" -> -i|>, {i, 2, 20000, 2}], \"k\"]]", "10000"),
    ]);
}

#[test]
fn pivot_tables() {
    let mut s = Session::new();
    s.run("ds = Dataset[{<|\"r\" -> \"W\", \"y\" -> 2023, \"s\" -> 5|>, <|\"r\" -> \"W\", \"y\" -> 2024, \"s\" -> 7|>, <|\"r\" -> \"E\", \"y\" -> 2023, \"s\" -> 1|>, <|\"r\" -> \"E\", \"y\" -> 2023, \"s\" -> 2|>, <|\"r\" -> \"W\", \"y\" -> 2024, \"s\" -> 1|>}]");
    s.check(&[
        ("Normal[ds[GroupBy[\"r\"], GroupBy[\"y\"], Total, \"s\"]]", "<|W -> <|2023 -> 5, 2024 -> 8|>, E -> <|2023 -> 3|>|>"),
        ("Head[ds[GroupBy[\"r\"], GroupBy[\"y\"], Total, \"s\"]]", "Dataset"),
    ]);
}

#[test]
fn parts_of_associations() {
    let mut s = Session::new();
    s.run("x = {<|\"a\" -> 1, \"b\" -> 2|>, <|\"a\" -> 3, \"b\" -> 4|>}; a = <|\"a\" -> 1, \"b\" -> 2, \"c\" -> 3|>");
    s.check(&[
        // a column of a list of associations, as in Mathematica
        ("x[[All, \"a\"]]", "{1, 3}"),
        ("x[[All, Key[\"b\"]]]", "{2, 4}"),
        ("x[[2, \"b\"]]", "4"),
        ("x[[All, {\"a\"}]]", "{<|a -> 1|>, <|a -> 3|>}"),
        // a position in an association is its value; spans keep the keys
        ("{a[[2]], a[[-1]], a[[\"b\"]]}", "{2, 3, 2}"),
        ("a[[-2 ;;]]", "<|b -> 2, c -> 3|>"),
        ("<|\"v\" -> {5, 6}|>[[\"v\", 2]]", "6"),
        ("Dataset[x][[All, \"a\"]]", "{1, 3}"),
    ]);
}

#[test]
fn data_evaluates_to_itself() {
    // data is returned without being rebuilt; these check that the shortcut
    // never changes an answer
    let mut s = Session::new();
    s.check(&[
        // a symbol inside data that gets a value later still evaluates
        ("a = {x, <|\"k\" -> {y}|>}; x = 5; y = 7; a", "{5, <|k -> {7}|>}"),
        // associations with repeated keys and dates out of range still normalize
        ("<|\"a\" -> 1, \"a\" -> 2|>", "<|a -> 2|>"),
        ("DateString[DateObject[{2024, 13, 1}], \"ISODate\"]", "2025-01-01"),
        ("{DateObject[{2024, 2, 29}], Missing[], 1/3, \"s\", True} // Length", "5"),
        // a big table used inside a per-row formula
        ("t = Table[<|\"i\" -> i, \"v\" -> i^2|>, {i, 3000}]; Total[Map[#v/Total[t[[All, \"v\"]]] &, t[[;; 100]]]] // N", "0.0000375757"),
        ("big = Dataset[t]; Length[Map[{#i, big} &, t[[;; 500]]]]", "500"),
    ]);
}

/// Every cell of an example notebook runs without a message.
fn run_notebook(file: &str, dir: PathBuf) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples").join(file);
    let text = std::fs::read_to_string(path).unwrap();
    let nb = lemma_notebook_cells(&text);
    let mut s = Session::in_dir(dir);
    for cell in nb {
        let (_, other) = s.run(&cell);
        assert!(other.is_empty(), "{}: cell\n{}\ngave {:?}", file, cell, other);
    }
}

/// The inputs of a .lnb file (JSON: {"cells": [{"input": ...}, ...]}).
fn lemma_notebook_cells(text: &str) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(text).unwrap();
    v["cells"].as_array().unwrap().iter().map(|c| c["input"].as_str().unwrap().to_string()).collect()
}

#[test]
fn co2_notebook() {
    let dir = scratch("co2");
    run_notebook("co2-analysis.lnb", dir.clone());
    assert!(dir.join("co2-summary.xlsx").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn sql_notebook() {
    let dir = scratch("sql");
    run_notebook("sql.lnb", dir.clone());
    assert!(dir.join("co2.db").exists());
    let _ = std::fs::remove_dir_all(dir);
}
