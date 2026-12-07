//! SVG output of a drawing, and Export.

use super::{Cmd, Drawing, Rgba};
use crate::eval::{Kernel, R};
use crate::expr::Expr;

fn rgb(c: Rgba) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}

fn alpha(attr: &str, c: Rgba) -> String {
    if c[3] < 0.999 {
        format!(" {}-opacity=\"{:.3}\"", attr, c[3].max(0.0))
    } else {
        String::new()
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn n(v: f32) -> String {
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.to_string()
    }
}

pub fn to_svg(d: &Drawing) -> String {
    let (w, h) = (d.size[0].ceil(), d.size[1].ceil());
    let mut o = String::new();
    o.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\" font-family=\"Helvetica, Arial, sans-serif\">\n",
        w, h, w, h
    ));
    o.push_str(&format!("<rect width=\"100%\" height=\"100%\" fill=\"{}\"{}/>\n", rgb(d.background), alpha("fill", d.background)));
    for c in &d.cmds {
        match c {
            Cmd::Mesh { pos, col, idx } => {
                for t in idx.chunks(3) {
                    if t.len() < 3 {
                        continue;
                    }
                    let (a, b, cc) = (pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]);
                    let cs = [col[t[0] as usize], col[t[1] as usize], col[t[2] as usize]];
                    let avg = [
                        (cs[0][0] + cs[1][0] + cs[2][0]) / 3.0,
                        (cs[0][1] + cs[1][1] + cs[2][1]) / 3.0,
                        (cs[0][2] + cs[1][2] + cs[2][2]) / 3.0,
                        (cs[0][3] + cs[1][3] + cs[2][3]) / 3.0,
                    ];
                    // a hairline in the same color hides the seams between triangles
                    let seam = if avg[3] > 0.999 { format!(" stroke=\"{}\" stroke-width=\"0.5\" stroke-linejoin=\"round\"", rgb(avg)) } else { String::new() };
                    o.push_str(&format!(
                        "<path d=\"M{} {}L{} {}L{} {}Z\" fill=\"{}\"{}{}/>\n",
                        n(a[0]), n(a[1]), n(b[0]), n(b[1]), n(cc[0]), n(cc[1]), rgb(avg), alpha("fill", avg), seam
                    ));
                }
            }
            Cmd::Fill { pts, color } => {
                if pts.len() < 3 {
                    continue;
                }
                let mut d = String::new();
                for (i, p) in pts.iter().enumerate() {
                    d.push_str(&format!("{}{} {}", if i == 0 { "M" } else { "L" }, n(p[0]), n(p[1])));
                }
                o.push_str(&format!("<path d=\"{}Z\" fill=\"{}\"{}/>\n", d, rgb(*color), alpha("fill", *color)));
            }
            Cmd::Line { pts, color, width, dash, closed } => {
                if pts.len() < 2 {
                    continue;
                }
                let mut d = String::new();
                for (i, p) in pts.iter().enumerate() {
                    d.push_str(&format!("{}{} {}", if i == 0 { "M" } else { "L" }, n(p[0]), n(p[1])));
                }
                if *closed {
                    d.push('Z');
                }
                let da = if dash.is_empty() { String::new() } else { format!(" stroke-dasharray=\"{}\"", dash.iter().map(|v| n(*v)).collect::<Vec<_>>().join(" ")) };
                o.push_str(&format!(
                    "<path d=\"{}\" fill=\"none\" stroke=\"{}\"{} stroke-width=\"{}\" stroke-linejoin=\"round\" stroke-linecap=\"round\"{}/>\n",
                    d, rgb(*color), alpha("stroke", *color), n(*width), da
                ));
            }
            Cmd::Dot { c, r, color } => {
                o.push_str(&format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\"{}/>\n", n(c[0]), n(c[1]), n(*r), rgb(*color), alpha("fill", *color)));
            }
            Cmd::Text { at, text, size, color, anchor, angle } => {
                let ta = match anchor[0] {
                    -1 => "start",
                    1 => "end",
                    _ => "middle",
                };
                // dy rather than dominant-baseline: it works in every SVG renderer
                let dy = match anchor[1] {
                    -1 => "0.8em",
                    1 => "0",
                    _ => "0.35em",
                };
                let rot = if *angle != 0.0 { format!(" transform=\"rotate({} {} {})\"", n(-angle.to_degrees()), n(at[0]), n(at[1])) } else { String::new() };
                o.push_str(&format!(
                    "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"{}\" text-anchor=\"{}\" dy=\"{}\"{}>{}</text>\n",
                    n(at[0]), n(at[1]), n(*size), rgb(*color), ta, dy, rot, esc(text)
                ));
            }
        }
    }
    o.push_str("</svg>\n");
    o
}

/// Export["file.svg", graphics] and Export["file.txt", expr]
pub fn export(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.len() < 2 {
        return Ok(None);
    }
    let file = match a[0].as_str() {
        Some(f) => f.to_string(),
        None => return Ok(None),
    };
    let ext = std::path::Path::new(&file).extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
    let content: Vec<u8> = match ext.as_str() {
        "xlsx" => match crate::stats::excel::export(k, &a[1])? {
            Some(b) => b,
            None => return Ok(Some(Expr::sym("$Failed"))),
        },
        "svg" => match super::scene_of(k, &a[1])? {
            Some(s) => to_svg(&super::draw(&s, None)).into_bytes(),
            None => {
                k.message("Export", "nogr", "Only graphics can be exported as SVG.");
                return Ok(Some(Expr::sym("$Failed")));
            }
        },
        "csv" | "tsv" => match crate::stats::io::to_delimited(&a[1], if ext == "csv" { ',' } else { '\t' }) {
            Some(t) => t.into_bytes(),
            None => {
                k.message("Export", "type", "Only a list of rows, a list of values or a Dataset can be exported as CSV.");
                return Ok(Some(Expr::sym("$Failed")));
            }
        },
        "txt" | "m" | "wl" => match a[1].as_str() {
            Some(s) => s.to_string(),
            None => crate::format::input_form(&a[1]) + "\n",
        }
        .into_bytes(),
        _ => {
            k.message("Export", "fmt", &format!("Cannot export to \"{}\"; the formats are SVG, CSV, TSV, XLSX and plain text.", file));
            return Ok(Some(Expr::sym("$Failed")));
        }
    };
    if crate::vfs::memory_only() {
        crate::vfs::put(&file, content);
        return Ok(Some(Expr::string(&file)));
    }
    match std::fs::write(k.resolve_path(&file), content) {
        Ok(()) => Ok(Some(Expr::string(&file))),
        Err(err) => {
            k.message("Export", "noopen", &format!("Cannot write \"{}\": {}.", file, err));
            Ok(Some(Expr::sym("$Failed")))
        }
    }
}
