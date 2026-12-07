//! 2D layout: plot region, axes or frame with ticks, labels, legend, and the
//! primitives clipped to the plot range, all in pixels.

use super::color;
use super::{text_width, Cmd, Drawing, Prim2, Rgba, Scene2, Style, INK, WHITE};

pub const TICK_FONT: f32 = 11.0;
const LABEL_FONT: f32 = 12.0;
const TITLE_FONT: f32 = 13.0;
const AXIS: Rgba = [0.45, 0.45, 0.47, 1.0];
const GRID: Rgba = [0.88, 0.88, 0.9, 1.0];

pub struct Ticks {
    pub major: Vec<f64>,
    pub minor: Vec<f64>,
    pub labels: Vec<String>,
}

fn superscript(n: i32) -> String {
    const D: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    let mut s = String::new();
    if n < 0 {
        s.push('⁻');
    }
    for c in n.abs().to_string().chars() {
        s.push(D[c.to_digit(10).unwrap() as usize]);
    }
    s
}

/// Tick label text for value v on a scale with the given step.
pub fn tick_label(v: f64, step: f64, big: f64) -> String {
    if v == 0.0 || v.abs() < step * 1e-6 {
        return "0".into();
    }
    if big >= 1e5 || big < 1e-3 {
        let e = v.abs().log10().floor() as i32;
        let m = v / 10f64.powi(e);
        // digits needed for the mantissa at this step size
        let d = ((e as f64) - (step.log10().floor())).clamp(0.0, 6.0) as usize;
        let mut ms = format!("{:.*}", d, m);
        if ms.contains('.') {
            ms = ms.trim_end_matches('0').trim_end_matches('.').to_string();
        }
        return format!("{}×10{}", ms, superscript(e));
    }
    let d = (-(step.log10() + 1e-9).floor()).max(0.0) as usize;
    let s = format!("{:.*}", d.min(12), v);
    if s.starts_with('-') && s[1..].chars().all(|c| c == '0' || c == '.') {
        return s[1..].to_string();
    }
    s
}

pub fn nice_step(span: f64, target: f64) -> (f64, f64) {
    let raw = span / target.max(1.0);
    let mag = 10f64.powf(raw.log10().floor());
    let n = raw / mag;
    let (m, sub) = if n < 1.5 {
        (1.0, 5.0)
    } else if n < 3.0 {
        (2.0, 4.0)
    } else if n < 7.0 {
        (5.0, 5.0)
    } else {
        (10.0, 5.0)
    };
    (m * mag, m * mag / sub)
}

/// Ticks for one axis: the Ticks option's own marks, or automatic ones.
fn axis_ticks(s: &Scene2, axis: usize, lo: f64, hi: f64, target: f64) -> Ticks {
    match &s.ticks[axis] {
        Some(v) => {
            let (a, b) = (lo.min(hi), lo.max(hi));
            let inside: Vec<&(f64, String)> = v.iter().filter(|(p, _)| *p >= a && *p <= b).collect();
            Ticks { major: inside.iter().map(|t| t.0).collect(), minor: vec![], labels: inside.iter().map(|t| t.1.clone()).collect() }
        }
        None => ticks(lo, hi, target),
    }
}

pub fn ticks(lo: f64, hi: f64, target: f64) -> Ticks {
    let span = hi - lo;
    if !(span > 0.0) || !span.is_finite() {
        return Ticks { major: vec![], minor: vec![], labels: vec![] };
    }
    let (step, minor_step) = nice_step(span, target);
    let mut major = Vec::new();
    let k0 = (lo / step - 1e-9).ceil() as i64;
    let k1 = (hi / step + 1e-9).floor() as i64;
    for k in k0..=k1.min(k0 + 200) {
        major.push(k as f64 * step);
    }
    let mut minor = Vec::new();
    let m0 = (lo / minor_step - 1e-9).ceil() as i64;
    let m1 = (hi / minor_step + 1e-9).floor() as i64;
    for k in m0..=m1.min(m0 + 1000) {
        let v = k as f64 * minor_step;
        if !major.iter().any(|&t| (t - v).abs() < minor_step * 1e-3) {
            minor.push(v);
        }
    }
    let big = lo.abs().max(hi.abs());
    let labels = major.iter().map(|&v| tick_label(v, step, big)).collect();
    Ticks { major, minor, labels }
}

// ---------------------------------------------------------------------------
// Clipping in data coordinates
// ---------------------------------------------------------------------------

type R2 = [[f64; 2]; 2];

fn inside(p: [f64; 2], r: &R2) -> bool {
    p[0] >= r[0][0] && p[0] <= r[0][1] && p[1] >= r[1][0] && p[1] <= r[1][1]
}

/// Liang–Barsky clip of one segment.
fn clip_seg(a: [f64; 2], b: [f64; 2], r: &R2) -> Option<([f64; 2], [f64; 2])> {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let d = [b[0] - a[0], b[1] - a[1]];
    for dim in 0..2 {
        for (p, q) in [(-d[dim], a[dim] - r[dim][0]), (d[dim], r[dim][1] - a[dim])] {
            if p == 0.0 {
                if q < 0.0 {
                    return None;
                }
            } else {
                let t = q / p;
                if p < 0.0 {
                    if t > t1 {
                        return None;
                    }
                    t0 = t0.max(t);
                } else {
                    if t < t0 {
                        return None;
                    }
                    t1 = t1.min(t);
                }
            }
        }
    }
    let at = |t: f64| [a[0] + d[0] * t, a[1] + d[1] * t];
    Some((if t0 > 0.0 { at(t0) } else { a }, if t1 < 1.0 { at(t1) } else { b }))
}

pub fn clip_polyline(pts: &[[f64; 2]], r: &R2) -> Vec<Vec<[f64; 2]>> {
    let mut out: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut cur: Vec<[f64; 2]> = Vec::new();
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if !(a[0].is_finite() && a[1].is_finite() && b[0].is_finite() && b[1].is_finite()) {
            if cur.len() >= 2 {
                out.push(std::mem::take(&mut cur));
            }
            cur.clear();
            continue;
        }
        match clip_seg(a, b, r) {
            Some((p, q)) => {
                if cur.is_empty() {
                    cur.push(p);
                } else if p != a {
                    if cur.len() >= 2 {
                        out.push(std::mem::take(&mut cur));
                    }
                    cur.clear();
                    cur.push(p);
                }
                cur.push(q);
                if q != b {
                    if cur.len() >= 2 {
                        out.push(std::mem::take(&mut cur));
                    }
                    cur.clear();
                }
            }
            None => {
                if cur.len() >= 2 {
                    out.push(std::mem::take(&mut cur));
                }
                cur.clear();
            }
        }
    }
    if cur.len() >= 2 {
        out.push(cur);
    }
    out
}

/// Sutherland–Hodgman clip of a polygon whose vertices carry a color.
pub fn clip_poly(poly: &[([f64; 2], Rgba)], r: &R2) -> Vec<([f64; 2], Rgba)> {
    let mut cur: Vec<([f64; 2], Rgba)> = poly.to_vec();
    for dim in 0..2 {
        for side in 0..2 {
            if cur.is_empty() {
                return cur;
            }
            let lim = r[dim][side];
            let keep = |p: &[f64; 2]| if side == 0 { p[dim] >= lim } else { p[dim] <= lim };
            let mut next = Vec::new();
            for i in 0..cur.len() {
                let (a, b) = (&cur[i], &cur[(i + 1) % cur.len()]);
                let (ka, kb) = (keep(&a.0), keep(&b.0));
                if ka {
                    next.push(*a);
                }
                if ka != kb {
                    let t = (lim - a.0[dim]) / (b.0[dim] - a.0[dim]);
                    let p = [a.0[0] + (b.0[0] - a.0[0]) * t, a.0[1] + (b.0[1] - a.0[1]) * t];
                    next.push((p, color::mix(a.1, b.1, t as f32)));
                }
            }
            cur = next;
        }
    }
    cur
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

struct Map {
    r: R2,
    x0: f32,
    y0: f32,
    w: f32,
    h: f32,
}

impl Map {
    fn px(&self, p: [f64; 2]) -> [f32; 2] {
        let fx = (p[0] - self.r[0][0]) / (self.r[0][1] - self.r[0][0]);
        let fy = (p[1] - self.r[1][0]) / (self.r[1][1] - self.r[1][0]);
        [self.x0 + (fx as f32) * self.w, self.y0 + self.h - (fy as f32) * self.h]
    }
    fn sx(&self, x: f64) -> f32 {
        self.px([x, self.r[1][0]])[0]
    }
    fn sy(&self, y: f64) -> f32 {
        self.px([self.r[0][0], y])[1]
    }
}

fn line(pts: Vec<[f32; 2]>, color: Rgba, width: f32) -> Cmd {
    Cmd::Line { pts, color, width, dash: vec![], closed: false }
}

fn text(at: [f32; 2], s: &str, size: f32, color: Rgba, anchor: [i8; 2]) -> Cmd {
    Cmd::Text { at, text: s.to_string(), size, color, anchor, angle: 0.0 }
}

fn fill_poly(poly: &[([f64; 2], Rgba)], color: Rgba, m: &Map, out: &mut Vec<Cmd>) {
    if poly.len() < 3 {
        return;
    }
    out.push(Cmd::Fill { pts: poly.iter().map(|p| m.px(p.0)).collect(), color });
}

fn ellipse(c: [f64; 2], r: [f64; 2], a: Option<[f64; 2]>, sector: bool) -> Vec<[f64; 2]> {
    let (t0, t1) = match a {
        Some(a) => (a[0], a[1]),
        None => (0.0, 2.0 * std::f64::consts::PI),
    };
    let n = ((t1 - t0).abs() / (2.0 * std::f64::consts::PI) * 96.0).ceil().max(8.0) as usize;
    let mut pts: Vec<[f64; 2]> = (0..=n).map(|i| {
        let t = t0 + (t1 - t0) * i as f64 / n as f64;
        [c[0] + r[0] * t.cos(), c[1] + r[1] * t.sin()]
    }).collect();
    if a.is_some() && sector {
        pts.push(c);
    }
    if a.is_none() {
        pts.pop();
    }
    pts
}

fn stroke_cmds(pts: &[[f64; 2]], st: &Style, m: &Map, closed: bool, out: &mut Vec<Cmd>) {
    let mut p = pts.to_vec();
    if closed && !p.is_empty() {
        p.push(p[0]);
    }
    let width = st.thick.px(m.w).max(0.3);
    let dash: Vec<f32> = st.dash.iter().map(|d| d.px(m.w).max(0.5)).collect();
    for piece in clip_polyline(&p, &m.r) {
        out.push(Cmd::Line { pts: piece.iter().map(|&q| m.px(q)).collect(), color: st.color, width, dash: dash.clone(), closed: false });
    }
}

fn fill_cmds(pts: &[[f64; 2]], st: &Style, m: &Map, out: &mut Vec<Cmd>) {
    let fill = st.fill();
    if fill[3] > 0.0 {
        let poly: Vec<([f64; 2], Rgba)> = pts.iter().map(|&p| (p, fill)).collect();
        let c = clip_poly(&poly, &m.r);
        fill_poly(&c, fill, m, out);
    }
    if let Some((ec, t)) = st.edge {
        let es = Style { color: ec, thick: t, dash: vec![], ..st.clone() };
        stroke_cmds(pts, &es, m, true, out);
    }
}

fn prims(s: &Scene2, m: &Map, out: &mut Vec<Cmd>) {
    let st = |i: u16| &s.styles[i as usize];
    let loose = [[m.r[0][0] - 1e-9 * (m.r[0][1] - m.r[0][0]), m.r[0][1] + 1e-9 * (m.r[0][1] - m.r[0][0])], [m.r[1][0] - 1e-9 * (m.r[1][1] - m.r[1][0]), m.r[1][1] + 1e-9 * (m.r[1][1] - m.r[1][0])]];
    for p in &s.prims {
        match p {
            Prim2::Line { s: i, pts } => stroke_cmds(pts, st(*i), m, false, out),
            Prim2::Arrow { s: i, pts } => {
                let style = st(*i);
                stroke_cmds(pts, style, m, false, out);
                let n = pts.len();
                if n >= 2 && inside(pts[n - 1], &loose) {
                    let (a, b) = (m.px(pts[n - 2]), m.px(pts[n - 1]));
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    let l = (dx * dx + dy * dy).sqrt();
                    if l > 0.0 {
                        let (ux, uy) = (dx / l, dy / l);
                        let hl = 6.0 + 2.0 * style.thick.px(m.w);
                        let hw = hl * 0.45;
                        let base = [b[0] - ux * hl, b[1] - uy * hl];
                        out.push(Cmd::Fill { pts: vec![b, [base[0] - uy * hw, base[1] + ux * hw], [base[0] + uy * hw, base[1] - ux * hw]], color: style.color });
                    }
                }
            }
            Prim2::Points { s: i, pts } => {
                let style = st(*i);
                let r = (style.point.px(m.w) / 2.0).max(0.75);
                for &q in pts {
                    if inside(q, &loose) {
                        out.push(Cmd::Dot { c: m.px(q), r, color: style.color });
                    }
                }
            }
            Prim2::Polygon { s: i, pts } => fill_cmds(pts, st(*i), m, out),
            Prim2::Disk { s: i, c, r, a } => fill_cmds(&ellipse(*c, *r, *a, true), st(*i), m, out),
            Prim2::Circle { s: i, c, r, a } => {
                let pts = ellipse(*c, *r, *a, false);
                stroke_cmds(&pts, st(*i), m, a.is_none(), out);
            }
            Prim2::Mesh { pts, tris, col } => {
                let mut pos = Vec::new();
                let mut cs = Vec::new();
                let mut idx = Vec::new();
                for t in tris {
                    let v = [pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]];
                    let c = [color::unpack(col[t[0] as usize]), color::unpack(col[t[1] as usize]), color::unpack(col[t[2] as usize])];
                    if v.iter().all(|&q| inside(q, &loose)) {
                        let b = pos.len() as u32;
                        for j in 0..3 {
                            pos.push(m.px(v[j]));
                            cs.push(c[j]);
                        }
                        idx.extend_from_slice(&[b, b + 1, b + 2]);
                    } else {
                        let poly: Vec<([f64; 2], Rgba)> = (0..3).map(|j| (v[j], c[j])).collect();
                        let cp = clip_poly(&poly, &m.r);
                        if cp.len() >= 3 {
                            let b = pos.len() as u32;
                            for q in &cp {
                                pos.push(m.px(q.0));
                                cs.push(q.1);
                            }
                            for j in 1..cp.len() as u32 - 1 {
                                idx.extend_from_slice(&[b, b + j, b + j + 1]);
                            }
                        }
                    }
                }
                if !idx.is_empty() {
                    out.push(Cmd::Mesh { pos, col: cs, idx });
                }
            }
            Prim2::Text { s: i, text: t, at, off } => {
                if inside(*at, &loose) {
                    let style = st(*i);
                    let anchor = [(-off[0]).round().clamp(-1.0, 1.0) as i8, (off[1]).round().clamp(-1.0, 1.0) as i8];
                    out.push(Cmd::Text { at: m.px(*at), text: t.clone(), size: style.font, color: style.color, anchor, angle: 0.0 });
                }
            }
        }
    }
}

pub fn layout(s: &Scene2) -> Drawing {
    let w_total = s.width;
    let r = s.range;
    let has_axes = (s.axes[0] || s.axes[1]) && !s.frame;
    let mut cmds = Vec::new();

    // aspect of the plot region
    let data_aspect = ((r[1][1] - r[1][0]) / (r[0][1] - r[0][0])) as f32;
    let aspect = match s.aspect {
        Some(a) => a as f32,
        None => data_aspect,
    }
    .clamp(0.02, 50.0);

    // preliminary tick sets, used to size the margins
    let pre_x = axis_ticks(s, 0, r[0][0], r[0][1], (w_total / 80.0).clamp(3.0, 10.0) as f64);
    let pre_h = (w_total * aspect).min(w_total * 1.6);
    let pre_y = axis_ticks(s, 1, r[1][0], r[1][1], (pre_h / 55.0).clamp(2.0, 10.0) as f64);
    let ylab_w = pre_y.labels.iter().map(|l| text_width(l, TICK_FONT)).fold(0.0, f32::max);
    let xlab_last = pre_x.labels.last().map(|l| text_width(l, TICK_FONT)).unwrap_or(0.0);

    let (mut left, mut right, mut top, mut bottom) = (6.0f32, 8.0f32, 6.0f32, 6.0f32);
    if !s.label.is_empty() {
        top += TITLE_FONT + 8.0;
    }
    let legend_w = if s.legend.is_empty() { 0.0 } else { s.legend.iter().map(|l| text_width(&l.label, LABEL_FONT)).fold(0.0, f32::max) + 40.0 };
    right += legend_w;

    let (ox, oy) = match s.origin {
        Some(o) => (o[0].clamp(r[0][0], r[0][1]), o[1].clamp(r[1][0], r[1][1])),
        None => (0f64.clamp(r[0][0], r[0][1]), 0f64.clamp(r[1][0], r[1][1])),
    };
    let fx = ((ox - r[0][0]) / (r[0][1] - r[0][0])) as f32;
    let fy = ((oy - r[1][0]) / (r[1][1] - r[1][0])) as f32;
    if s.frame {
        left += ylab_w + 8.0;
        bottom += TICK_FONT + 8.0;
        right += xlab_last / 2.0;
        if !s.frame_label[0].is_empty() {
            bottom += LABEL_FONT + 6.0;
        }
        if !s.frame_label[1].is_empty() {
            left += LABEL_FONT + 8.0;
        }
        top += 2.0;
    } else if has_axes {
        if !s.axes_label[1].is_empty() && s.axes[1] {
            top += LABEL_FONT + 6.0;
        }
        if !s.axes_label[0].is_empty() && s.axes[0] {
            right += text_width(&s.axes_label[0], LABEL_FONT) + 8.0;
        } else {
            right += xlab_last / 2.0;
        }
    }
    let mut plot_w = (w_total - left - right).max(40.0);
    let mut plot_h = plot_w * aspect;
    if has_axes {
        // labels hang off the axes; add room only where an axis is near the edge
        let (mut need_left, mut need_bottom) = (0.0f32, 0.0f32);
        // the y-axis label is centred over the axis, so it needs half its width to the left
        let yname_half = if s.axes[1] && !s.axes_label[1].is_empty() { text_width(&s.axes_label[1], LABEL_FONT) / 2.0 + 2.0 } else { 0.0 };
        for _ in 0..3 {
            need_left = if s.axes[1] { (ylab_w.max(yname_half - 8.0) + 8.0 - fx * plot_w).max(0.0) } else { 0.0 };
            plot_w = (w_total - left - need_left - right).max(40.0);
            plot_h = plot_w * aspect;
            need_bottom = if s.axes[0] { (TICK_FONT + 6.0 - fy * plot_h).max(0.0) } else { 0.0 };
        }
        left += need_left;
        bottom += need_bottom;
    }
    let max_h = w_total * 1.6;
    if plot_h > max_h {
        plot_h = max_h;
        plot_w = plot_h / aspect;
    }
    let m = Map { r, x0: left, y0: top, w: plot_w, h: plot_h };
    let size = [left + plot_w + right, top + plot_h + bottom];

    let xt = axis_ticks(s, 0, r[0][0], r[0][1], (plot_w / 80.0).clamp(3.0, 10.0) as f64);
    let yt = axis_ticks(s, 1, r[1][0], r[1][1], (plot_h / 55.0).clamp(2.0, 10.0) as f64);

    if let Some(bg) = s.background {
        cmds.push(Cmd::Mesh {
            pos: vec![[0.0, 0.0], [size[0], 0.0], [size[0], size[1]], [0.0, size[1]]],
            col: vec![bg; 4],
            idx: vec![0, 1, 2, 0, 2, 3],
        });
    }
    // grid lines
    if s.grid[0] {
        for &x in &xt.major {
            let px = m.sx(x);
            cmds.push(line(vec![[px, m.y0], [px, m.y0 + m.h]], GRID, 1.0));
        }
    }
    if s.grid[1] {
        for &y in &yt.major {
            let py = m.sy(y);
            cmds.push(line(vec![[m.x0, py], [m.x0 + m.w, py]], GRID, 1.0));
        }
    }

    // axes (drawn under the data)
    if has_axes {
        let ax_y = m.sy(oy);
        let ax_x = m.sx(ox);
        let y_axis_inside = s.axes[1] && ox > r[0][0] && ox < r[0][1];
        let x_axis_inside = s.axes[0] && oy > r[1][0] && oy < r[1][1];
        if s.axes[0] {
            cmds.push(line(vec![[m.x0, ax_y], [m.x0 + m.w, ax_y]], AXIS, 1.0));
            for &x in &xt.minor {
                let px = m.sx(x);
                cmds.push(line(vec![[px, ax_y], [px, ax_y - 2.5]], AXIS, 0.6));
            }
            for (x, l) in xt.major.iter().zip(&xt.labels) {
                let px = m.sx(*x);
                cmds.push(line(vec![[px, ax_y], [px, ax_y - 4.5]], AXIS, 0.8));
                if y_axis_inside && (*x - ox).abs() < 1e-9 * (r[0][1] - r[0][0]) {
                    continue;
                }
                cmds.push(text([px, ax_y + 3.0], l, TICK_FONT, INK, [0, -1]));
            }
            if !s.axes_label[0].is_empty() {
                cmds.push(text([m.x0 + m.w + 6.0, ax_y], &s.axes_label[0], LABEL_FONT, INK, [-1, 0]));
            }
        }
        if s.axes[1] {
            cmds.push(line(vec![[ax_x, m.y0], [ax_x, m.y0 + m.h]], AXIS, 1.0));
            for &y in &yt.minor {
                let py = m.sy(y);
                cmds.push(line(vec![[ax_x, py], [ax_x + 2.5, py]], AXIS, 0.6));
            }
            for (y, l) in yt.major.iter().zip(&yt.labels) {
                let py = m.sy(*y);
                cmds.push(line(vec![[ax_x, py], [ax_x + 4.5, py]], AXIS, 0.8));
                if x_axis_inside && (*y - oy).abs() < 1e-9 * (r[1][1] - r[1][0]) {
                    continue;
                }
                cmds.push(text([ax_x - 4.0, py], l, TICK_FONT, INK, [1, 0]));
            }
            if !s.axes_label[1].is_empty() {
                cmds.push(text([ax_x, m.y0 - 5.0], &s.axes_label[1], LABEL_FONT, INK, [0, 1]));
            }
        }
    }

    prims(s, &m, &mut cmds);

    if s.frame {
        let (x0, y0, x1, y1) = (m.x0, m.y0, m.x0 + m.w, m.y0 + m.h);
        cmds.push(Cmd::Line { pts: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], color: AXIS, width: 1.0, dash: vec![], closed: true });
        for &x in &xt.minor {
            let px = m.sx(x);
            cmds.push(line(vec![[px, y1], [px, y1 - 3.0]], AXIS, 0.6));
            cmds.push(line(vec![[px, y0], [px, y0 + 3.0]], AXIS, 0.6));
        }
        for (x, l) in xt.major.iter().zip(&xt.labels) {
            let px = m.sx(*x);
            cmds.push(line(vec![[px, y1], [px, y1 - 5.0]], AXIS, 0.8));
            cmds.push(line(vec![[px, y0], [px, y0 + 5.0]], AXIS, 0.8));
            cmds.push(text([px, y1 + 4.0], l, TICK_FONT, INK, [0, -1]));
        }
        for &y in &yt.minor {
            let py = m.sy(y);
            cmds.push(line(vec![[x0, py], [x0 + 3.0, py]], AXIS, 0.6));
            cmds.push(line(vec![[x1, py], [x1 - 3.0, py]], AXIS, 0.6));
        }
        for (y, l) in yt.major.iter().zip(&yt.labels) {
            let py = m.sy(*y);
            cmds.push(line(vec![[x0, py], [x0 + 5.0, py]], AXIS, 0.8));
            cmds.push(line(vec![[x1, py], [x1 - 5.0, py]], AXIS, 0.8));
            cmds.push(text([x0 - 5.0, py], l, TICK_FONT, INK, [1, 0]));
        }
        if !s.frame_label[0].is_empty() {
            cmds.push(text([(x0 + x1) / 2.0, y1 + TICK_FONT + 10.0], &s.frame_label[0], LABEL_FONT, INK, [0, -1]));
        }
        if !s.frame_label[1].is_empty() {
            let lx = x0 - ylab_w - 12.0 - LABEL_FONT / 2.0;
            cmds.push(Cmd::Text {
                at: [lx, (y0 + y1) / 2.0],
                text: s.frame_label[1].clone(),
                size: LABEL_FONT,
                color: INK,
                anchor: [0, 0],
                angle: std::f32::consts::FRAC_PI_2,
            });
        }
    }

    if !s.label.is_empty() {
        cmds.push(text([m.x0 + m.w / 2.0, 6.0], &s.label, TITLE_FONT, INK, [0, -1]));
    }

    if !s.legend.is_empty() {
        let row = 18.0;
        let total = row * s.legend.len() as f32;
        let lx = m.x0 + m.w + right - legend_w + 8.0;
        let mut y = m.y0 + (m.h - total) / 2.0 + row / 2.0;
        for l in &s.legend {
            let st = &s.styles[l.s as usize];
            match l.kind {
                1 => cmds.push(Cmd::Dot { c: [lx + 10.0, y], r: 3.5, color: st.color }),
                2 => cmds.push(Cmd::Fill { pts: vec![[lx + 3.0, y - 6.0], [lx + 17.0, y - 6.0], [lx + 17.0, y + 6.0], [lx + 3.0, y + 6.0]], color: st.fill() }),
                _ => cmds.push(Cmd::Line {
                    pts: vec![[lx, y], [lx + 20.0, y]],
                    color: st.color,
                    width: st.thick.px(m.w).clamp(1.0, 4.0),
                    dash: st.dash.iter().map(|d| d.px(m.w)).collect(),
                    closed: false,
                }),
            }
            cmds.push(text([lx + 26.0, y], &l.label, LABEL_FONT, INK, [-1, 0]));
            y += row;
        }
    }

    Drawing { size, cmds, background: s.background.unwrap_or(WHITE) }
}
