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
    /// the picture, for graphics results
    #[serde(default, skip_serializing_if = "Option::is_none", with = "compact")]
    pub graphics: Option<Box<lemma_kernel::graphics::Scene>>,
    /// the result as two-dimensional math
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boxes: Option<Box<lemma_kernel::typeset::B>>,
    /// id for caching the drawing while the notebook is open
    #[serde(skip)]
    pub gid: u64,
    /// a Manipulate: its controls, and their current values as input text
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manip: Option<Box<lemma_kernel::builtins::program::Manip>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manip_values: Vec<String>,
    /// a redraw is on its way / the controls moved again since it was sent
    #[serde(skip)]
    pub manip_busy: bool,
    #[serde(skip)]
    pub manip_again: bool,
}

impl OutItem {
    pub fn new(kind: OutKind, label: String, text: String) -> OutItem {
        OutItem {
            kind,
            label,
            text,
            graphics: None,
            boxes: None,
            gid: 0,
            manip: None,
            manip_values: Vec::new(),
            manip_busy: false,
            manip_again: false,
        }
    }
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

/// The notebook file's contents.
pub fn to_json(cells: &[Cell]) -> String {
    let doc = FileDoc {
        format: "lemma-notebook".into(),
        version: 1,
        cells: cells.iter().map(|c| FileCell { input: c.input.clone(), label: c.label.clone(), outputs: c.outputs.clone() }).collect(),
    };
    serde_json::to_string_pretty(&doc).unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save(path: &Path, cells: &[Cell]) -> std::io::Result<()> {
    let text = to_json(cells);
    // write a temporary file first so a failed save never truncates the notebook
    let tmp = path.with_extension("lnb.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

pub fn load(path: &Path, next_id: &mut u64) -> Result<Vec<Cell>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    parse(&text, next_id)
}

/// Cells from a notebook file's contents.
pub fn parse(text: &str, next_id: &mut u64) -> Result<Vec<Cell>, String> {
    let doc: FileDoc = serde_json::from_str(text).map_err(|e| format!("not a Lemma notebook ({})", e))?;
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

/// Graphics are stored as one compact JSON string with numbers rounded to
/// single precision, which keeps notebooks small and readable.
mod compact {
    use lemma_kernel::graphics::Scene;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use serde_json::Value;

    fn round(v: &mut Value) {
        match v {
            Value::Number(n) => {
                if let Some(f) = n.as_f64() {
                    if n.is_f64() {
                        let r: f64 = format!("{:.7e}", f).parse().unwrap_or(f);
                        if let Some(m) = serde_json::Number::from_f64(r) {
                            *n = m;
                        }
                    }
                }
            }
            Value::Array(a) => a.iter_mut().for_each(round),
            Value::Object(o) => o.values_mut().for_each(round),
            _ => {}
        }
    }

    pub fn serialize<S: Serializer>(g: &Option<Box<Scene>>, s: S) -> Result<S::Ok, S::Error> {
        let mut v = serde_json::to_value(g).map_err(serde::ser::Error::custom)?;
        round(&mut v);
        serde_json::to_string(&v).map_err(serde::ser::Error::custom)?.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Box<Scene>>, D::Error> {
        let v = Value::deserialize(d)?;
        let v = match v {
            Value::String(s) => serde_json::from_str(&s).map_err(serde::de::Error::custom)?,
            other => other,
        };
        // a graphic that cannot be read is dropped rather than failing the file
        Ok(serde_json::from_value(v).ok().flatten())
    }
}
