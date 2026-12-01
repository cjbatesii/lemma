//! Graphics. Plot functions build ordinary Graphics[...] / Graphics3D[...]
//! expressions; when one is a result, `build` turns it into a `Scene` (plain
//! data the notebook can keep and save). `layout2d` / `layout3d` turn a scene
//! into drawing commands in pixels, which the notebook paints and `svg`
//! writes out, so the window and exported files look the same.

pub mod build;
pub mod color;
pub mod compile;
pub mod contour;
pub mod layout2d;
pub mod layout3d;
pub mod plot;
pub mod plot3d;
pub mod svg;

use serde::{Deserialize, Serialize};

pub type Rgba = [f32; 4];

/// A length: absolute (pixels) or relative to the width of the plot.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Size {
    Abs(f32),
    Rel(f32),
}

impl Size {
    pub fn px(&self, width: f32) -> f32 {
        match *self {
            Size::Abs(p) => p,
            Size::Rel(r) => r * width,
        }
    }
}

/// Resolved drawing style; primitives refer to styles by index.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub color: Rgba,
    /// fill for polygons, disks and surfaces (None: same as color)
    pub face: Option<Rgba>,
    /// outline of filled shapes
    pub edge: Option<(Rgba, Size)>,
    pub thick: Size,
    pub dash: Vec<Size>,
    pub point: Size,
    pub font: f32,
}

impl Style {
    pub fn fill(&self) -> Rgba {
        self.face.unwrap_or(self.color)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Prim2 {
    Line { s: u16, pts: Vec<[f64; 2]> },
    Arrow { s: u16, pts: Vec<[f64; 2]> },
    Points { s: u16, pts: Vec<[f64; 2]> },
    Polygon { s: u16, pts: Vec<[f64; 2]> },
    Disk { s: u16, c: [f64; 2], r: [f64; 2], a: Option<[f64; 2]> },
    Circle { s: u16, c: [f64; 2], r: [f64; 2], a: Option<[f64; 2]> },
    /// triangles with a color per vertex (packed RGBA)
    Mesh { pts: Vec<[f64; 2]>, tris: Vec<[u32; 3]>, col: Vec<u32> },
    Text { s: u16, text: String, at: [f64; 2], off: [f32; 2] },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Legend {
    pub label: String,
    pub s: u16,
    /// 0 line, 1 point, 2 filled swatch
    pub kind: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scene2 {
    pub prims: Vec<Prim2>,
    pub styles: Vec<Style>,
    /// x and y ranges, padding included
    pub range: [[f64; 2]; 2],
    /// height / width of the plot region; None = true proportions
    pub aspect: Option<f64>,
    pub axes: [bool; 2],
    pub origin: Option<[f64; 2]>,
    pub axes_label: [String; 2],
    pub label: String,
    pub frame: bool,
    pub frame_label: [String; 2],
    pub grid: [bool; 2],
    pub width: f32,
    pub legend: Vec<Legend>,
    pub background: Option<Rgba>,
    /// explicit tick marks per axis (Ticks option): position and label
    #[serde(default)]
    pub ticks: [Option<Vec<(f64, String)>>; 2],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scene3 {
    pub verts: Vec<[f64; 3]>,
    pub tris: Vec<[u32; 3]>,
    /// style of each triangle
    pub tri_s: Vec<u16>,
    /// empty, or a color for every vertex (overrides the face color)
    pub vcol: Vec<u32>,
    pub lines: Vec<(u16, Vec<u32>)>,
    pub points: Vec<(u16, u32)>,
    pub styles: Vec<Style>,
    pub range: [[f64; 2]; 3],
    pub ratios: [f64; 3],
    pub boxed: bool,
    pub axes: bool,
    pub axes_label: [String; 3],
    pub label: String,
    pub width: f32,
    pub view: [f64; 3],
    pub background: Option<Rgba>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Scene {
    G2(Box<Scene2>),
    G3(Box<Scene3>),
    Row(Vec<Scene>),
}

/// Drawing commands in pixels (origin top left, y down).
#[derive(Clone, Debug)]
pub enum Cmd {
    Mesh { pos: Vec<[f32; 2]>, col: Vec<Rgba>, idx: Vec<u32> },
    /// a simple polygon filled with one color
    Fill { pts: Vec<[f32; 2]>, color: Rgba },
    Line { pts: Vec<[f32; 2]>, color: Rgba, width: f32, dash: Vec<f32>, closed: bool },
    Dot { c: [f32; 2], r: f32, color: Rgba },
    /// anchor: -1 left/top, 0 center, 1 right/bottom of the text box; angle in radians (counterclockwise)
    Text { at: [f32; 2], text: String, size: f32, color: Rgba, anchor: [i8; 2], angle: f32 },
}

#[derive(Clone, Debug)]
pub struct Drawing {
    pub size: [f32; 2],
    pub cmds: Vec<Cmd>,
    pub background: Rgba,
}

/// Lay out a scene at its natural size. `view` overrides the 3D viewpoint.
pub fn draw(scene: &Scene, view: Option<[f64; 3]>) -> Drawing {
    match scene {
        Scene::G2(s) => layout2d::layout(s),
        Scene::G3(s) => layout3d::layout(s, view.unwrap_or(s.view)),
        Scene::Row(v) => {
            let parts: Vec<Drawing> = v.iter().map(|s| draw(s, None)).collect();
            let gap = 12.0;
            let w: f32 = parts.iter().map(|d| d.size[0]).sum::<f32>() + gap * (parts.len().saturating_sub(1)) as f32;
            let h = parts.iter().map(|d| d.size[1]).fold(0.0f32, f32::max);
            let mut cmds = Vec::new();
            let mut x = 0.0;
            for d in parts {
                let dy = (h - d.size[1]) / 2.0;
                if d.background[3] > 0.0 && d.background != WHITE {
                    let (x0, y0, x1, y1) = (x, dy, x + d.size[0], dy + d.size[1]);
                    cmds.push(Cmd::Mesh {
                        pos: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
                        col: vec![d.background; 4],
                        idx: vec![0, 1, 2, 0, 2, 3],
                    });
                }
                for c in d.cmds {
                    cmds.push(shift(c, x, dy));
                }
                x += d.size[0] + gap;
            }
            Drawing { size: [w, h], cmds, background: WHITE }
        }
    }
}

pub const WHITE: Rgba = [1.0, 1.0, 1.0, 1.0];
pub const INK: Rgba = [0.25, 0.25, 0.27, 1.0];

fn shift(c: Cmd, dx: f32, dy: f32) -> Cmd {
    let m = |p: [f32; 2]| [p[0] + dx, p[1] + dy];
    match c {
        Cmd::Mesh { pos, col, idx } => Cmd::Mesh { pos: pos.into_iter().map(m).collect(), col, idx },
        Cmd::Fill { pts, color } => Cmd::Fill { pts: pts.into_iter().map(m).collect(), color },
        Cmd::Line { pts, color, width, dash, closed } => Cmd::Line { pts: pts.into_iter().map(m).collect(), color, width, dash, closed },
        Cmd::Dot { c, r, color } => Cmd::Dot { c: m(c), r, color },
        Cmd::Text { at, text, size, color, anchor, angle } => Cmd::Text { at: m(at), text, size, color, anchor, angle },
    }
}

/// Approximate width of text in the default proportional font.
pub fn text_width(s: &str, size: f32) -> f32 {
    s.chars().map(|c| if c.is_ascii_digit() { 0.56 } else if "il.,:;'|!".contains(c) { 0.3 } else if c.is_uppercase() { 0.66 } else { 0.54 }).sum::<f32>() * size
}

pub use build::scene_of;

/// Triangles (index triples) covering a simple polygon given in pixels.
pub fn fill_triangles(pts: &[[f32; 2]]) -> Vec<u32> {
    let p: Vec<[f64; 2]> = pts.iter().map(|q| [q[0] as f64, q[1] as f64]).collect();
    build::triangulate(&p).into_iter().flat_map(|t| [t[0] as u32, t[1] as u32, t[2] as u32]).collect()
}

/// Built-in functions of this module.
pub fn call(k: &mut crate::eval::Kernel, name: &str, e: &crate::expr::Expr) -> Option<crate::eval::R<Option<crate::expr::Expr>>> {
    if let Some(r) = color::call(name, e) {
        return Some(Ok(r));
    }
    match name {
        "Show" => Some(build::show(k, e)),
        "Export" => Some(svg::export(k, e)),
        "Plot" | "ParametricPlot" | "PolarPlot" | "ListPlot" | "ListLinePlot" => Some(plot::call(k, name, e)),
        "ContourPlot" | "DensityPlot" => Some(contour::call(k, name, e)),
        "Plot3D" | "ParametricPlot3D" => Some(plot3d::call(k, name, e)),
        _ => None,
    }
}
