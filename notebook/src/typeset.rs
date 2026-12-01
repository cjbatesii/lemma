//! Typeset output in the notebook: lays out the kernel's boxes with the
//! STIX fonts and paints them, with Copy and Copy as LaTeX on right-click.

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Pos2, Sense, Shape, Stroke, Vec2};
use lemma_kernel::typeset::layout::{self, Block, Item, Measure};
use lemma_kernel::typeset::{tex, B};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

pub const MATH_SIZE: f32 = 18.5;

/// Add the math fonts (STIX, SIL Open Font License) to the font set.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("stix".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/STIXGeneral.ttf"))));
    fonts.font_data.insert("stix-i".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/STIXGeneralItalic.ttf"))));
    let fallback: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut up = vec!["stix".to_string()];
    up.extend(fallback.iter().cloned());
    let mut it = vec!["stix-i".to_string(), "stix".to_string()];
    it.extend(fallback.iter().cloned());
    fonts.families.insert(FontFamily::Name("math".into()), up);
    fonts.families.insert(FontFamily::Name("math-i".into()), it);
    ctx.set_fonts(fonts);
}

fn font(size: f32, italic: bool) -> FontId {
    FontId::new(size, FontFamily::Name(if italic { "math-i" } else { "math" }.into()))
}

struct EguiMeasure<'a> {
    ctx: &'a egui::Context,
    cache: &'a mut HashMap<(String, u32, bool), f32>,
}

impl<'a> Measure for EguiMeasure<'a> {
    fn width(&mut self, s: &str, size: f32, italic: bool) -> f32 {
        let key = (s.to_string(), size.to_bits(), italic);
        if let Some(w) = self.cache.get(&key) {
            return *w;
        }
        let w = self.ctx.fonts_mut(|f| f.layout_no_wrap(s.to_string(), font(size, italic), Color32::WHITE).size().x);
        self.cache.insert(key, w);
        w
    }
}

#[derive(Default)]
pub struct Typeset {
    /// laid-out results by output id, with the width they were laid out for
    cache: HashMap<u64, (u32, Option<Rc<Block>>)>,
    widths: HashMap<(String, u32, bool), f32>,
}

impl Typeset {
    pub fn retain(&mut self, live: &std::collections::HashSet<u64>) {
        self.cache.retain(|k, _| live.contains(k));
        if self.widths.len() > 20_000 {
            self.widths.clear();
        }
    }

    /// The laid-out result for this width; None if it does not fit (show text).
    pub fn prepare(&mut self, ctx: &egui::Context, gid: u64, b: &B, avail: f32) -> Option<Rc<Block>> {
        // lay out again only when the width changes noticeably
        let key = (avail.max(80.0) / 24.0).floor() as u32;
        match self.cache.get(&gid) {
            Some((k, bl)) if *k == key => bl.clone(),
            _ => {
                let mut m = EguiMeasure { ctx, cache: &mut self.widths };
                let bl = layout::layout(b, MATH_SIZE, &mut m, key as f32 * 24.0).map(Rc::new);
                self.cache.insert(gid, (key, bl.clone()));
                bl
            }
        }
    }

    pub fn paint(ui: &mut egui::Ui, block: &Block, b: &B, text: &str, color: Color32) {
        let pad = 3.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(block.w + 2.0, block.h + 2.0 * pad), Sense::click());
        if ui.is_rect_visible(rect) {
            let p = ui.painter_at(rect.expand(2.0));
            let o = Pos2::new(rect.min.x, rect.min.y + pad);
            for it in &block.items {
                match it {
                    Item::Text { x, y, s, size, italic } => {
                        let g = p.layout_no_wrap(s.clone(), font(*size, *italic), color);
                        // place the glyphs' baseline at y
                        let base = g.rows.first().map(|r| r.pos.y + r.row.glyphs.first().map_or(size * 0.8, |gl| gl.pos.y)).unwrap_or(size * 0.8);
                        p.galley(Pos2::new(o.x + x, o.y + y - base), g, color);
                    }
                    Item::Line { a, b, w } => {
                        p.line_segment([Pos2::new(o.x + a[0], o.y + a[1]), Pos2::new(o.x + b[0], o.y + b[1])], Stroke::new(*w, color));
                    }
                    Item::Path { pts, w } => {
                        p.add(Shape::line(pts.iter().map(|q| Pos2::new(o.x + q[0], o.y + q[1])).collect(), Stroke::new(*w, color)));
                    }
                }
            }
        }
        resp.context_menu(|ui| {
            if ui.button("Copy").clicked() {
                ui.ctx().copy_text(text.to_string());
                ui.close();
            }
            if ui.button("Copy as LaTeX").clicked() {
                ui.ctx().copy_text(tex::tex(b));
                ui.close();
            }
        });
    }
}
