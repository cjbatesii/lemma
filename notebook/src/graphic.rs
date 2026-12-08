//! Graphics output in the notebook: paints the kernel's drawing commands,
//! rotates 3D graphics by dragging, and saves graphics as SVG.

use eframe::egui::{self, epaint, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use lemma_kernel::graphics::{self, layout3d, Cmd, Drawing, Rgba, Scene};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Default)]
pub struct Graphics {
    /// current viewpoint of 3D graphics, by output id
    views: HashMap<u64, [f64; 3]>,
    cache: HashMap<u64, (Option<[f64; 3]>, Rc<Drawing>)>,
    pub error: Option<String>,
}

fn col(c: Rgba) -> Color32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(b(c[0]), b(c[1]), b(c[2]), b(c[3]))
}

fn initial_view(s: &Scene) -> Option<[f64; 3]> {
    match s {
        Scene::G3(g) => Some(g.view),
        _ => None,
    }
}

impl Graphics {
    fn drawing(&mut self, gid: u64, scene: &Scene) -> Rc<Drawing> {
        let view = self.views.get(&gid).copied();
        if let Some((v, d)) = self.cache.get(&gid) {
            if *v == view {
                return d.clone();
            }
        }
        let d = Rc::new(graphics::draw(scene, view));
        self.cache.insert(gid, (view, d.clone()));
        d
    }

    /// Forget cached drawings of outputs that no longer exist.
    pub fn retain(&mut self, live: &std::collections::HashSet<u64>) {
        self.cache.retain(|k, _| live.contains(k));
        self.views.retain(|k, _| live.contains(k));
    }

    pub fn show(&mut self, ui: &mut egui::Ui, gid: u64, scene: &Scene) {
        let d = self.drawing(gid, scene);
        let avail = ui.available_width().max(60.0);
        let scale = (avail / d.size[0]).min(1.0);
        let size = Vec2::new(d.size[0] * scale, d.size[1] * scale);
        let is3d = initial_view(scene).is_some();
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        if ui.is_rect_visible(rect) {
            paint(ui.painter_at(rect.expand(1.0)), rect, &d, scale);
        }
        if is3d {
            if resp.hovered() {
                ui.ctx().set_cursor_icon(if resp.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
            }
            if resp.dragged() {
                let dl = resp.drag_delta();
                if dl != Vec2::ZERO {
                    let v = self.views.get(&gid).copied().or_else(|| initial_view(scene)).unwrap();
                    self.views.insert(gid, layout3d::rotate(v, dl.x as f64 * 0.012, dl.y as f64 * 0.012));
                }
            }
            if resp.double_clicked() {
                self.views.remove(&gid);
            }
        }
        resp.context_menu(|ui| {
            #[cfg(target_arch = "wasm32")]
            if ui.button("Download Graphic as SVG").clicked() {
                ui.close();
                if let Err(e) = crate::web::download("graphic.svg", graphics::svg::to_svg(&d).as_bytes(), "image/svg+xml") {
                    self.error = Some(e);
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            if ui.button("Save Graphic As SVG...").clicked() {
                ui.close();
                if let Some(mut p) = rfd::FileDialog::new().add_filter("SVG image", &["svg"]).set_file_name("graphic.svg").save_file() {
                    if p.extension().is_none() {
                        p.set_extension("svg");
                    }
                    if let Err(e) = std::fs::write(&p, graphics::svg::to_svg(&d)) {
                        self.error = Some(format!("Could not save {}:\n{}", p.display(), e));
                    }
                }
            }
            if ui.button("Copy SVG").clicked() {
                ui.ctx().copy_text(graphics::svg::to_svg(&d));
                ui.close();
            }
            if is3d && ui.button("Reset View").clicked() {
                self.views.remove(&gid);
                ui.close();
            }
        });
    }
}

fn paint(p: egui::Painter, rect: Rect, d: &Drawing, s: f32) {
    let o = rect.min;
    let at = |q: [f32; 2]| Pos2::new(o.x + q[0] * s, o.y + q[1] * s);
    p.rect_filled(rect, 3.0, col(d.background));
    for c in &d.cmds {
        match c {
            Cmd::Mesh { pos, col: cs, idx } => {
                let m = epaint::Mesh {
                    indices: idx.clone(),
                    vertices: pos.iter().zip(cs).map(|(q, c)| epaint::Vertex { pos: at(*q), uv: epaint::WHITE_UV, color: col(*c) }).collect(),
                    ..Default::default()
                };
                p.add(Shape::mesh(m));
            }
            Cmd::Fill { pts, color } => {
                let idx = graphics::fill_triangles(pts);
                if !idx.is_empty() {
                    let m = epaint::Mesh {
                        indices: idx,
                        vertices: pts.iter().map(|q| epaint::Vertex { pos: at(*q), uv: epaint::WHITE_UV, color: col(*color) }).collect(),
                        ..Default::default()
                    };
                    p.add(Shape::mesh(m));
                }
                if color[3] > 0.99 {
                    // a thin outline in the same color smooths the edge
                    p.add(Shape::closed_line(pts.iter().map(|q| at(*q)).collect(), Stroke::new(0.7, col(*color))));
                }
            }
            Cmd::Line { pts, color, width, dash, closed } => {
                let mut v: Vec<Pos2> = pts.iter().map(|q| at(*q)).collect();
                let stroke = Stroke::new((width * s).max(0.4), col(*color));
                if dash.len() >= 2 {
                    if *closed && !v.is_empty() {
                        v.push(v[0]);
                    }
                    p.extend(Shape::dashed_line(&v, stroke, dash[0] * s, dash[1] * s));
                } else if *closed {
                    p.add(Shape::closed_line(v, stroke));
                } else {
                    p.add(Shape::line(v, stroke));
                }
            }
            Cmd::Dot { c, r, color } => {
                p.circle_filled(at(*c), r * s, col(*color));
            }
            Cmd::Text { at: q, text, size, color, anchor, angle } => {
                let galley = p.layout_no_wrap(text.clone(), FontId::proportional((size * s).max(6.0)), col(*color));
                let (w, h) = (galley.size().x, galley.size().y);
                let pt = at(*q);
                let fx = |a: i8| match a {
                    -1 => 0.0,
                    1 => 1.0,
                    _ => 0.5,
                };
                if *angle == 0.0 {
                    let pos = Pos2::new(pt.x - w * fx(anchor[0]), pt.y - h * fx(anchor[1]));
                    p.galley(pos, galley, col(*color));
                } else {
                    // rotated a quarter turn counterclockwise, centered on the point
                    let pos = Pos2::new(pt.x - h / 2.0, pt.y + w / 2.0);
                    p.add(epaint::TextShape::new(pos, galley, col(*color)).with_angle(-angle));
                }
            }
        }
    }
}
