//! Notebook document: cells, outputs, and the .lnb file format (JSON).

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum OutKind {
    Print,
    Message,
    Result,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct OutItem {
    pub kind: OutKind,
    /// "Out[3]=" for results, empty otherwise
    #[serde(default)]
    pub label: String,
    pub text: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CellState {
    Idle,
    Queued,
    Running,
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub id: u64,
    pub input: String,
    pub label: String,
    pub outputs: Vec<OutItem>,
    pub state: CellState,
}

#[derive(Serialize, Deserialize)]
struct FileCell {
    input: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    outputs: Vec<OutItem>,
}

#[derive(Serialize, Deserialize)]
struct FileDoc {
    format: String,
    version: u32,
    cells: Vec<FileCell>,
}

pub fn save(path: &Path, cells: &[Cell]) -> std::io::Result<()> {
    let doc = FileDoc {
        format: "lemma-notebook".into(),
        version: 1,
        cells: cells.iter().map(|c| FileCell { input: c.input.clone(), label: c.label.clone(), outputs: c.outputs.clone() }).collect(),
    };
    let text = serde_json::to_string_pretty(&doc).map_err(std::io::Error::other)?;
    // write a temporary file first so a failed save never truncates the notebook
    let tmp = path.with_extension("lnb.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

pub fn load(path: &Path, next_id: &mut u64) -> Result<Vec<Cell>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let doc: FileDoc = serde_json::from_str(&text).map_err(|e| format!("not a Lemma notebook ({})", e))?;
    if doc.format != "lemma-notebook" {
        return Err("not a Lemma notebook".into());
    }
    let mut cells = Vec::new();
    for c in doc.cells {
        *next_id += 1;
        cells.push(Cell { id: *next_id, input: c.input, label: c.label, outputs: c.outputs, state: CellState::Idle });
    }
    Ok(cells)
}
