//! Placing boxes: a small TeX-like layout. Each box gets a width, a height
//! above the baseline (ascent) and a depth below it (descent); fractions and
//! delimiters center on the math axis. Coordinates: x to the right, y down,
//! baseline at y = 0.

use super::{St, B};

/// Text measurement, supplied by whoever draws (the notebook uses its fonts).
pub trait Measure {
    fn width(&mut self, s: &str, size: f32, italic: bool) -> f32;
}

/// Approximate widths, for tests and when no fonts are at hand.
pub struct Approx;

impl Measure for Approx {
    fn width(&mut self, s: &str, size: f32, _italic: bool) -> f32 {
        crate::graphics::text_width(s, size)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// text with its baseline at (x, y)
    Text { x: f32, y: f32, s: String, size: f32, italic: bool },
    Line { a: [f32; 2], b: [f32; 2], w: f32 },
    Path { pts: Vec<[f32; 2]>, w: f32 },
}

#[derive(Clone, Debug, Default)]
pub struct Laid {
    pub w: f32,
    pub asc: f32,
    pub desc: f32,
    pub items: Vec<Item>,
}

const ASC: f32 = 0.70;
const DESC: f32 = 0.24;
const AXIS: f32 = 0.27;

fn shift(items: &mut Vec<Item>, src: Vec<Item>, dx: f32, dy: f32) {
    for it in src {
        items.push(match it {
            Item::Text { x, y, s, size, italic } => Item::Text { x: x + dx, y: y + dy, s, size, italic },
            Item::Line { a, b, w } => Item::Line { a: [a[0] + dx, a[1] + dy], b: [b[0] + dx, b[1] + dy], w },
            Item::Path { pts, w } => Item::Path { pts: pts.into_iter().map(|p| [p[0] + dx, p[1] + dy]).collect(), w },
        });
    }
}

struct L<'a> {
    m: &'a mut dyn Measure,
}

impl<'a> L<'a> {
    fn text(&mut self, s: &str, size: f32, italic: bool) -> Laid {
        // italic correction: the slant leans into whatever follows
        let ic = if italic { (if s.ends_with('f') { 0.12 } else { 0.05 }) * size } else { 0.0 };
        let w = self.m.width(s, size, italic) + ic;
        Laid { w, asc: ASC * size, desc: DESC * size, items: vec![Item::Text { x: 0.0, y: 0.0, s: s.to_string(), size, italic }] }
    }

    fn hcat(&mut self, parts: Vec<Laid>) -> Laid {
        let mut out = Laid::default();
        for p in parts {
            out.asc = out.asc.max(p.asc);
            out.desc = out.desc.max(p.desc);
            let x = out.w;
            shift(&mut out.items, p.items, x, 0.0);
            out.w += p.w;
        }
        out
    }

    fn space(&self, w: f32) -> Laid {
        Laid { w, ..Laid::default() }
    }

    fn lay(&mut self, b: &B, size: f32) -> Laid {
        match b {
            B::T(s, st) => self.text(s, size, *st == St::It),
            B::Space(em) => self.space(em * size),
            B::Op(s) => {
                let gap = if s == "×" { 0.15 } else { 0.25 } * size;
                let t = self.text(s, size, false);
                let (g1, g2) = (self.space(gap), self.space(gap));
                self.hcat(vec![g1, t, g2])
            }
            B::Sep(s) => {
                let t = self.text(s, size, false);
                let g = self.space(0.3 * size);
                self.hcat(vec![t, g])
            }
            B::Row(v) => {
                let parts: Vec<Laid> = v.iter().map(|x| self.lay(x, size)).collect();
                self.hcat(parts)
            }
            B::Frac(n, d) => {
                let cs = if size > 15.0 { size * 0.9 } else { size * 0.85 }.max(9.0);
                let ln = self.lay(n, cs);
                let ld = self.lay(d, cs);
                let pad = 0.12 * size;
                let w = ln.w.max(ld.w) + 2.0 * pad;
                let t = (0.055 * size).max(0.9);
                let gap = 0.16 * size;
                let bar_y = -AXIS * size;
                let nb = bar_y - t / 2.0 - gap - ln.desc;
                let db = bar_y + t / 2.0 + gap + ld.asc;
                let mut out = Laid { w: w + 0.1 * size, asc: -(nb - ln.asc), desc: db + ld.desc, items: Vec::new() };
                let x0 = 0.05 * size;
                shift(&mut out.items, ln.items, x0 + (w - ln.w) / 2.0, nb);
                shift(&mut out.items, ld.items, x0 + (w - ld.w) / 2.0, db);
                out.items.push(Item::Line { a: [x0, bar_y], b: [x0 + w, bar_y], w: t });
                out
            }
            B::Sup(base, x) => {
                let lb = self.lay(base, size);
                let es = (size * 0.71).max(8.0);
                let le = self.lay(x, es);
                let up = (0.42 * size).max(lb.asc - 0.45 * es);
                let gap = 0.04 * size;
                let mut out = Laid { w: lb.w + gap + le.w, asc: lb.asc.max(up + le.asc), desc: lb.desc.max(le.desc - up), items: Vec::new() };
                let bw = lb.w;
                shift(&mut out.items, lb.items, 0.0, 0.0);
                shift(&mut out.items, le.items, bw + gap, -up);
                out
            }
            B::Sub(base, x) => {
                let lb = self.lay(base, size);
                let es = (size * 0.71).max(8.0);
                let le = self.lay(x, es);
                let down = (0.22 * size).max(lb.desc + 0.5 * le.asc - 0.35 * size);
                let mut out = Laid { w: lb.w + le.w + 0.03 * size, asc: lb.asc.max(le.asc - down), desc: lb.desc.max(down + le.desc), items: Vec::new() };
                let bw = lb.w;
                shift(&mut out.items, lb.items, 0.0, 0.0);
                shift(&mut out.items, le.items, bw + 0.02 * size, down);
                out
            }
            B::Sqrt(r) => self.radical(r, None, size),
            B::Root(r, i) => self.radical(r, Some(i), size),
            B::Fence(o, inner, c) => {
                let li = self.lay(inner, size);
                let half = (li.asc - AXIS * size).max(li.desc + AXIS * size);
                let tall = 2.0 * half > 1.3 * size;
                let lo = self.delim(*o, half, size, tall, true);
                let lc = self.delim(*c, half, size, tall, false);
                // drawn delimiters need a little air; font glyphs have their own
                let g = if tall { 0.06 * size } else { 0.01 * size };
                let (g1, g2) = (self.space(g), self.space(g));
                self.hcat(vec![lo, g1, li, g2, lc])
            }
            B::Grid(rows) => {
                let cells: Vec<Vec<Laid>> = rows.iter().map(|r| r.iter().map(|x| self.lay(x, size)).collect()).collect();
                let ncols = cells.iter().map(|r| r.len()).max().unwrap_or(0);
                let mut colw = vec![0.0f32; ncols];
                for r in &cells {
                    for (j, c) in r.iter().enumerate() {
                        colw[j] = colw[j].max(c.w);
                    }
                }
                let rowa: Vec<f32> = cells.iter().map(|r| r.iter().map(|c| c.asc).fold(ASC * size, f32::max)).collect();
                let rowd: Vec<f32> = cells.iter().map(|r| r.iter().map(|c| c.desc).fold(DESC * size, f32::max)).collect();
                let (cg, rg) = (0.9 * size, 0.3 * size);
                let total_h: f32 = rowa.iter().zip(&rowd).map(|(a, d)| a + d).sum::<f32>() + rg * (cells.len().saturating_sub(1)) as f32;
                let top = -AXIS * size - total_h / 2.0;
                let w: f32 = colw.iter().sum::<f32>() + cg * (ncols.saturating_sub(1)) as f32;
                let mut out = Laid { w, asc: -top, desc: top + total_h, items: Vec::new() };
                let mut y = top;
                for (i, r) in cells.into_iter().enumerate() {
                    let base = y + rowa[i];
                    let mut x = 0.0;
                    for (j, c) in r.into_iter().enumerate() {
                        let cw = c.w;
                        shift(&mut out.items, c.items, x + (colw[j] - cw) / 2.0, base);
                        x += colw[j] + cg;
                    }
                    y += rowa[i] + rowd[i] + rg;
                }
                out
            }
            B::Big(op, lo, hi) => self.big(op, lo.as_deref(), hi.as_deref(), size),
            B::Bar(inner) => {
                let li = self.lay(inner, size);
                let y = -li.asc - 0.08 * size;
                let mut out = Laid { w: li.w, asc: li.asc + 0.14 * size, desc: li.desc, items: Vec::new() };
                let w = li.w;
                shift(&mut out.items, li.items, 0.0, 0.0);
                out.items.push(Item::Line { a: [0.05 * size, y], b: [w - 0.02 * size, y], w: (0.05 * size).max(0.8) });
                out
            }
        }
    }

    fn radical(&mut self, r: &B, index: Option<&B>, size: f32) -> Laid {
        let lr = self.lay(r, size);
        let t = (0.055 * size).max(0.9);
        let gap = 0.12 * size;
        let y_top = -(lr.asc + gap + t / 2.0);
        let y_bot = lr.desc.max(DESC * size * 0.6) + 0.04 * size;
        let h = y_bot - y_top;
        let sw = 0.42 * size + 0.08 * h;
        let mut lead = 0.0;
        let mut items = Vec::new();
        let mut idx_asc = 0.0;
        if let Some(i) = index {
            let li = self.lay(i, (size * 0.55).max(7.0));
            // index sits in the crook of the sign
            let need = li.w - 0.32 * sw;
            if need > 0.0 {
                lead = need;
            }
            let base = y_bot - 0.45 * h;
            idx_asc = -(base - li.asc);
            shift(&mut items, li.items, lead + 0.32 * sw - li.w, base);
        }
        let x0 = lead;
        let ym = y_bot - 0.42 * h;
        let pts = vec![
            [x0 + 0.0, ym + 0.05 * size],
            [x0 + 0.12 * sw, ym - 0.03 * size],
            [x0 + 0.45 * sw, y_bot],
            [x0 + sw, y_top],
            [x0 + sw + lr.w + 0.12 * size, y_top],
        ];
        items.push(Item::Path { pts, w: t });
        shift(&mut items, lr.items, x0 + sw + 0.06 * size, 0.0);
        Laid { w: x0 + sw + lr.w + 0.18 * size, asc: (-y_top + t).max(idx_asc), desc: y_bot.max(lr.desc), items }
    }

    /// A delimiter: the font's glyph when the contents are one line high,
    /// otherwise drawn to the needed height.
    fn delim(&mut self, ch: char, half: f32, size: f32, tall: bool, left: bool) -> Laid {
        if ch == ' ' {
            return self.space(0.0);
        }
        if !tall {
            return self.text(&ch.to_string(), size, false);
        }
        let axis = -AXIS * size;
        let (top, bot) = (axis - half - 0.06 * size, axis + half + 0.06 * size);
        let hgt = bot - top;
        let t = (0.06 * size).max(0.9);
        let w = match ch {
            '(' | ')' => 0.22 * size + 0.04 * hgt,
            '{' | '}' => 0.3 * size,
            _ => 0.22 * size,
        };
        let mut pts: Vec<[f32; 2]> = Vec::new();
        // drawn as for an opening delimiter, then mirrored for a closing one
        match ch {
            '(' | ')' => {
                for i in 0..=16 {
                    let a = -1.0 + 2.0 * i as f32 / 16.0;
                    let x = w * 0.85 * (1.0 - (1.0 - a * a).sqrt()) + 0.12 * w;
                    pts.push([x, axis + a * hgt / 2.0]);
                }
            }
            '[' | ']' => pts.extend([[w * 0.85, top], [w * 0.2, top], [w * 0.2, bot], [w * 0.85, bot]]),
            '⌊' | '⌋' => pts.extend([[w * 0.2, top], [w * 0.2, bot], [w * 0.85, bot]]),
            '⌈' | '⌉' => pts.extend([[w * 0.85, top], [w * 0.2, top], [w * 0.2, bot]]),
            '|' => pts.extend([[w * 0.5, top], [w * 0.5, bot]]),
            '{' | '}' => {
                let (xr, xm, xl) = (w * 0.9, w * 0.5, w * 0.1);
                let q = 0.08 * hgt.min(4.0 * size);
                let mid = axis;
                let curve = |p0: [f32; 2], c: [f32; 2], p1: [f32; 2], v: &mut Vec<[f32; 2]>| {
                    for i in 0..=6 {
                        let s = i as f32 / 6.0;
                        let u = 1.0 - s;
                        v.push([u * u * p0[0] + 2.0 * u * s * c[0] + s * s * p1[0], u * u * p0[1] + 2.0 * u * s * c[1] + s * s * p1[1]]);
                    }
                };
                curve([xr, top], [xm, top], [xm, top + q], &mut pts);
                curve([xm, mid - q], [xm, mid], [xl, mid], &mut pts);
                curve([xl, mid], [xm, mid], [xm, mid + q], &mut pts);
                curve([xm, bot - q], [xm, bot], [xr, bot], &mut pts);
            }
            _ => return self.text(&ch.to_string(), size, false),
        }
        let opening = matches!(ch, '(' | '[' | '{' | '⌊' | '⌈') || (ch == '|' && left);
        if !opening {
            for p in pts.iter_mut() {
                p[0] = w - p[0];
            }
        }
        Laid { w, asc: -top, desc: bot, items: vec![Item::Path { pts, w: t }] }
    }

    fn big(&mut self, op: &str, lo: Option<&B>, hi: Option<&B>, size: f32) -> Laid {
        let ls = (size * 0.7).max(8.0);
        let llo = lo.map(|b| self.lay(b, ls));
        let lhi = hi.map(|b| self.lay(b, ls));
        let axis = -AXIS * size;
        if op == "lim" {
            let lt = self.text("lim", size, false);
            let w = lt.w.max(llo.as_ref().map_or(0.0, |l| l.w));
            let mut out = Laid { w, asc: lt.asc, desc: lt.desc, items: Vec::new() };
            let lw = lt.w;
            shift(&mut out.items, lt.items, (w - lw) / 2.0, 0.0);
            if let Some(l) = llo {
                let y = lt.desc + 0.1 * size + l.asc;
                out.desc = y + l.desc;
                let lw = l.w;
                shift(&mut out.items, l.items, (w - lw) / 2.0, y);
            }
            return out;
        }
        let integral = op == "∫";
        let gs = if integral { size * 1.6 } else { size * 1.45 };
        let g = self.text(op, gs, false);
        // center the glyph on the axis
        let gy = axis + 0.32 * gs;
        let g_top = gy - 0.78 * gs;
        let g_bot = gy + 0.22 * gs;
        let mut items = Vec::new();
        let gw = g.w;
        if integral {
            let mut w = gw;
            let mut asc = -g_top;
            let mut desc = g_bot;
            shift(&mut items, g.items, 0.0, gy);
            if let Some(l) = llo {
                let y = g_bot + 0.12 * size;
                desc = desc.max(y + l.desc);
                w = w.max(gw * 0.7 + l.w);
                shift(&mut items, l.items, gw * 0.7, y);
            }
            if let Some(h) = lhi {
                let y = g_top + 0.15 * size;
                asc = asc.max(-(y - h.asc));
                w = w.max(gw + 0.15 * size + h.w);
                shift(&mut items, h.items, gw + 0.15 * size, y);
            }
            return Laid { w: w + 0.2 * size, asc, desc, items };
        }
        let w = gw.max(llo.as_ref().map_or(0.0, |l| l.w)).max(lhi.as_ref().map_or(0.0, |l| l.w));
        let mut asc = -g_top;
        let mut desc = g_bot;
        shift(&mut items, g.items, (w - gw) / 2.0, gy);
        if let Some(l) = llo {
            let y = g_bot + 0.08 * size + l.asc;
            desc = y + l.desc;
            let lw = l.w;
            shift(&mut items, l.items, (w - lw) / 2.0, y);
        }
        if let Some(h) = lhi {
            let y = g_top - 0.08 * size - h.desc;
            asc = -(y - h.asc);
            let hw = h.w;
            shift(&mut items, h.items, (w - hw) / 2.0, y);
        }
        Laid { w: w + 0.15 * size, asc, desc, items }
    }
}

/// A laid-out result, possibly on several lines.
#[derive(Clone, Debug)]
pub struct Block {
    pub w: f32,
    pub h: f32,
    pub items: Vec<Item>,
}

fn flatten_top(b: &B) -> Vec<B> {
    match b {
        B::Row(v) => v.iter().flat_map(flatten_top).collect(),
        B::Fence('{', inner, '}') => {
            let mut v = vec![B::T("{".into(), St::Up)];
            v.extend(flatten_top(inner));
            v.push(B::T("}".into(), St::Up));
            v
        }
        other => vec![other.clone()],
    }
}

/// Lay out a result at the given size, breaking it into lines at operators
/// and commas when it is wider than `max_w`. None if it cannot be made to fit.
pub fn layout(b: &B, size: f32, m: &mut dyn Measure, max_w: f32) -> Option<Block> {
    let mut l = L { m };
    let whole = l.lay(b, size);
    if whole.w <= max_w {
        let dy = whole.asc;
        let mut items = Vec::new();
        shift(&mut items, whole.items, 0.0, dy);
        return Some(Block { w: whole.w, h: whole.asc + whole.desc, items });
    }
    // break the top level into pieces that end at break opportunities
    let toks = flatten_top(b);
    let mut pieces: Vec<Vec<B>> = Vec::new();
    let mut cur: Vec<B> = Vec::new();
    for tk in toks {
        let before = matches!(tk, B::Op(_));
        if before && !cur.is_empty() {
            pieces.push(std::mem::take(&mut cur));
        }
        let after = matches!(tk, B::Sep(_));
        cur.push(tk);
        if after {
            pieces.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        pieces.push(cur);
    }
    if pieces.len() < 2 {
        return None;
    }
    let indent = size;
    let mut lines: Vec<Laid> = Vec::new();
    let mut line: Vec<B> = Vec::new();
    let mut line_w = 0.0;
    for p in pieces {
        let pw = l.lay(&B::Row(p.clone()), size).w;
        let avail = if lines.is_empty() { max_w } else { max_w - indent };
        if !line.is_empty() && line_w + pw > avail {
            lines.push(l.lay(&B::Row(std::mem::take(&mut line)), size));
            line_w = 0.0;
        }
        line_w += pw;
        line.extend(p);
    }
    if !line.is_empty() {
        lines.push(l.lay(&B::Row(line), size));
    }
    let mut items = Vec::new();
    let mut y = 0.0;
    let mut w: f32 = 0.0;
    for (i, ln) in lines.into_iter().enumerate() {
        let x = if i == 0 { 0.0 } else { indent };
        if x + ln.w > max_w * 1.02 {
            return None;
        }
        y += ln.asc;
        w = w.max(x + ln.w);
        shift(&mut items, ln.items, x, y);
        y += ln.desc + 0.3 * size;
    }
    Some(Block { w, h: y - 0.3 * size, items })
}
