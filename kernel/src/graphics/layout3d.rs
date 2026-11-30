//! 3D layout: perspective projection from the viewpoint, lighting with two
//! lights fixed to the camera, back-to-front ordering of triangles, lines and
//! points (painter's algorithm), and the bounding box with tick marks.

use super::color;
use super::layout2d::{ticks, TICK_FONT};
use super::{text_width, Cmd, Drawing, Rgba, Scene3, INK, WHITE};

type V3 = [f64; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 0.0 {
        mul(a, 1.0 / l)
    } else {
        a
    }
}

const BOX: Rgba = [0.55, 0.55, 0.58, 1.0];

pub struct Camera {
    pub eye: V3,
    f: V3,
    r: V3,
    u: V3,
    dist: f64,
    scale: f64,
    cx: f64,
    cy: f64,
}

impl Camera {
    pub fn new(view: V3, radius: f64, w: f32, h: f32, margin: f32) -> Camera {
        let mut eye = view;
        if dot(eye, eye) < 1e-6 {
            eye = [1.3, -2.4, 2.0];
        }
        let dist = dot(eye, eye).sqrt().max(radius * 1.2);
        eye = mul(norm(eye), dist);
        let f = norm(mul(eye, -1.0));
        let up = if cross(f, [0.0, 0.0, 1.0]).iter().map(|x| x * x).sum::<f64>() < 1e-8 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
        let r = norm(cross(f, up));
        let u = cross(r, f);
        // the box fits whatever the rotation: size from its bounding sphere
        let proj_r = radius * dist / (dist - radius).max(radius * 0.2);
        let avail = (w.min(h) - 2.0 * margin).max(40.0) as f64;
        let scale = avail / 2.0 / proj_r;
        Camera { eye, f, r, u, dist, scale, cx: w as f64 / 2.0, cy: h as f64 / 2.0 }
    }
    /// Scale and center so the given points fill the rectangle.
    pub fn fit(&mut self, pts: &[V3], x0: f64, y0: f64, x1: f64, y1: f64) {
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for &p in pts {
            let rel = sub(p, self.eye);
            let d = dot(rel, self.f).max(1e-6);
            let k = self.dist / d;
            let (x, y) = (dot(rel, self.r) * k, dot(rel, self.u) * k);
            lo = [lo[0].min(x), lo[1].min(y)];
            hi = [hi[0].max(x), hi[1].max(y)];
        }
        let (wx, wy) = ((hi[0] - lo[0]).max(1e-9), (hi[1] - lo[1]).max(1e-9));
        self.scale = ((x1 - x0) / wx).min((y1 - y0) / wy);
        let (mx, my) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0);
        self.cx = (x0 + x1) / 2.0 - mx * self.scale;
        self.cy = (y0 + y1) / 2.0 + my * self.scale;
    }

    pub fn depth(&self, p: V3) -> f64 {
        dot(sub(p, self.eye), self.f)
    }
    pub fn project(&self, p: V3) -> [f32; 2] {
        let rel = sub(p, self.eye);
        let d = dot(rel, self.f).max(1e-6);
        let k = self.dist / d * self.scale;
        [(self.cx + dot(rel, self.r) * k) as f32, (self.cy - dot(rel, self.u) * k) as f32]
    }
}

enum Item {
    Tri(usize),
    Seg(u16, u32, u32),
    Pt(u16, u32),
}

pub fn layout(s: &Scene3, view: [f64; 3]) -> Drawing {
    let w = s.width;
    let mut cmds = Vec::new();

    // box coordinates: centered at 0, longest side 1
    let m = s.ratios.iter().cloned().fold(0.0, f64::max).max(1e-12);
    let b: V3 = [s.ratios[0] / m, s.ratios[1] / m, s.ratios[2] / m];
    let r = s.range;
    let q = |p: &[f64; 3]| -> V3 {
        let mut o = [0.0; 3];
        for d in 0..3 {
            let span = r[d][1] - r[d][0];
            o[d] = if span > 0.0 { ((p[d] - r[d][0]) / span - 0.5) * b[d] } else { 0.0 };
        }
        o
    };
    let qs: Vec<V3> = s.verts.iter().map(q).collect();
    let radius = 0.5 * dot(b, b).sqrt();
    let top = if s.label.is_empty() { 0.0 } else { 22.0 };
    let margin = if s.axes { 38.0 } else { 10.0 };
    let corners: Vec<V3> = (0..8).map(|i| [if i & 1 == 0 { -b[0] / 2.0 } else { b[0] / 2.0 }, if i & 2 == 0 { -b[1] / 2.0 } else { b[1] / 2.0 }, if i & 4 == 0 { -b[2] / 2.0 } else { b[2] / 2.0 }]).collect();
    // the picture's proportions come from the initial view, so rotating
    // never changes its size on the page
    let h = {
        let mut c0 = Camera::new(s.view, radius, w, w, margin);
        c0.fit(&corners, 0.0, 0.0, 1.0, 1.0);
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut lx, mut hx) = (f32::INFINITY, f32::NEG_INFINITY);
        for &p in &corners {
            let q = c0.project(p);
            lo = lo.min(q[1]);
            hi = hi.max(q[1]);
            lx = lx.min(q[0]);
            hx = hx.max(q[0]);
        }
        let ratio = ((hi - lo) / (hx - lx).max(1e-6)).clamp(0.55, 1.25);
        ((w - 2.0 * margin) * ratio + 2.0 * margin + top).round()
    };
    let mut cam = Camera::new(view, radius, w, h - top, margin);
    cam.fit(&corners, margin as f64, (top + margin) as f64, (w - margin) as f64, (h - margin) as f64);

    // vertex normals (area weighted), for smooth shading
    let mut normals = vec![[0.0f64; 3]; qs.len()];
    for t in &s.tris {
        let (a, bb, c) = (qs[t[0] as usize], qs[t[1] as usize], qs[t[2] as usize]);
        let n = cross(sub(bb, a), sub(c, a));
        for &i in t {
            normals[i as usize] = add(normals[i as usize], n);
        }
    }
    // lights, fixed relative to the camera
    let toward_cam = mul(cam.f, -1.0);
    let l1 = norm(add(add(mul(cam.r, -0.55), mul(cam.u, 0.75)), mul(toward_cam, 0.6)));
    let l2 = norm(add(add(mul(cam.r, 0.8), mul(cam.u, -0.1)), mul(toward_cam, 0.5)));
    let shade = |base: Rgba, n: V3, p: V3| -> Rgba {
        let mut n = norm(n);
        let v = norm(sub(cam.eye, p));
        if dot(n, v) < 0.0 {
            n = mul(n, -1.0);
        }
        let d1 = dot(n, l1).max(0.0);
        let d2 = dot(n, l2).max(0.0);
        let hv = norm(add(l1, v));
        let spec = 0.22 * dot(n, hv).max(0.0).powi(40);
        let k = (0.38 + 0.52 * d1 + 0.22 * d2) as f32;
        let sp = spec as f32;
        [(base[0] * k + sp).min(1.0), (base[1] * k + sp).min(1.0), (base[2] * k + sp).min(1.0), base[3]]
    };
    let base_color = |i: u32, st: u16| -> Rgba {
        let face = s.styles[st as usize].fill();
        if !s.vcol.is_empty() {
            let c = s.vcol[i as usize];
            if c != 0 {
                let mut col = color::unpack(c);
                col[3] *= face[3];
                return col;
            }
        }
        face
    };
    let vcolors: Vec<Option<Rgba>> = vec![None; qs.len()];
    let _ = vcolors;

    // box edges
    let corner = |i: usize| -> V3 { [if i & 1 == 0 { -b[0] / 2.0 } else { b[0] / 2.0 }, if i & 2 == 0 { -b[1] / 2.0 } else { b[1] / 2.0 }, if i & 4 == 0 { -b[2] / 2.0 } else { b[2] / 2.0 }] };
    let edges: Vec<(usize, usize)> = (0..8).flat_map(|i| [1, 2, 4].into_iter().filter(move |&bit| i & bit == 0).map(move |bit| (i, i | bit))).collect();
    let center_depth = cam.depth([0.0; 3]);
    let mut front_edges = Vec::new();
    if s.boxed {
        for &(i, j) in &edges {
            let mid = mul(add(corner(i), corner(j)), 0.5);
            if cam.depth(mid) > center_depth {
                cmds.push(Cmd::Line { pts: vec![cam.project(corner(i)), cam.project(corner(j))], color: BOX, width: 0.8, dash: vec![], closed: false });
            } else {
                front_edges.push((i, j));
            }
        }
    }

    // everything else, far to near
    let mut items: Vec<(f64, Item)> = Vec::with_capacity(s.tris.len() + s.lines.len() * 8);
    for (ti, t) in s.tris.iter().enumerate() {
        let c = mul(add(add(qs[t[0] as usize], qs[t[1] as usize]), qs[t[2] as usize]), 1.0 / 3.0);
        items.push((cam.depth(c), Item::Tri(ti)));
    }
    let bias = 0.004 * radius;
    for (st, l) in &s.lines {
        for wnd in l.windows(2) {
            let mid = mul(add(qs[wnd[0] as usize], qs[wnd[1] as usize]), 0.5);
            items.push((cam.depth(mid) - bias, Item::Seg(*st, wnd[0], wnd[1])));
        }
    }
    for &(st, i) in &s.points {
        items.push((cam.depth(qs[i as usize]) - bias, Item::Pt(st, i)));
    }
    items.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut mesh_pos: Vec<[f32; 2]> = Vec::new();
    let mut mesh_col: Vec<Rgba> = Vec::new();
    let mut mesh_idx: Vec<u32> = Vec::new();
    let flush = |pos: &mut Vec<[f32; 2]>, col: &mut Vec<Rgba>, idx: &mut Vec<u32>, cmds: &mut Vec<Cmd>| {
        if !idx.is_empty() {
            cmds.push(Cmd::Mesh { pos: std::mem::take(pos), col: std::mem::take(col), idx: std::mem::take(idx) });
        }
    };
    let pw = w;
    for (_, it) in &items {
        match it {
            Item::Tri(ti) => {
                let t = s.tris[*ti];
                let st = s.tri_s[*ti];
                let base = mesh_pos.len() as u32;
                for &vi in &t {
                    let p = qs[vi as usize];
                    let mut n = normals[vi as usize];
                    if dot(n, n) == 0.0 {
                        n = cross(sub(qs[t[1] as usize], qs[t[0] as usize]), sub(qs[t[2] as usize], qs[t[0] as usize]));
                    }
                    mesh_pos.push(cam.project(p));
                    mesh_col.push(shade(base_color(vi, st), n, p));
                }
                mesh_idx.extend_from_slice(&[base, base + 1, base + 2]);
            }
            Item::Seg(st, a, bb) => {
                flush(&mut mesh_pos, &mut mesh_col, &mut mesh_idx, &mut cmds);
                let style = &s.styles[*st as usize];
                cmds.push(Cmd::Line {
                    pts: vec![cam.project(qs[*a as usize]), cam.project(qs[*bb as usize])],
                    color: style.color,
                    width: style.thick.px(pw * 0.5).max(0.4),
                    dash: vec![],
                    closed: false,
                });
            }
            Item::Pt(st, i) => {
                flush(&mut mesh_pos, &mut mesh_col, &mut mesh_idx, &mut cmds);
                let style = &s.styles[*st as usize];
                cmds.push(Cmd::Dot { c: cam.project(qs[*i as usize]), r: (style.point.px(pw * 0.5) / 2.0).max(1.0), color: style.color });
            }
        }
    }
    flush(&mut mesh_pos, &mut mesh_col, &mut mesh_idx, &mut cmds);

    for (i, j) in front_edges {
        cmds.push(Cmd::Line { pts: vec![cam.project(corner(i)), cam.project(corner(j))], color: BOX, width: 0.8, dash: vec![], closed: false });
    }

    if s.axes {
        let c2 = cam.project([0.0; 3]);
        // for each axis, the box edge to carry its ticks
        for d in 0..3 {
            let mut best: Option<(f64, usize, usize)> = None;
            for &(i, j) in &edges {
                let (a, bb) = (corner(i), corner(j));
                let along = (0..3).find(|&k| a[k] != bb[k]).unwrap();
                if along != d {
                    continue;
                }
                let mid = mul(add(a, bb), 0.5);
                let score = if d < 2 {
                    // bottom edges nearest the viewer
                    if mid[2] > 0.0 {
                        continue;
                    }
                    cam.depth(mid)
                } else {
                    // the vertical edge furthest left on screen, not the nearest one
                    let pm = cam.project(mid);
                    pm[0] as f64 + if cam.depth(mid) < center_depth - 0.3 * radius { 1e5 } else { 0.0 }
                };
                if best.map_or(true, |b| score < b.0) {
                    best = Some((score, i, j));
                }
            }
            let (_, i, j) = match best {
                Some(b) => b,
                None => continue,
            };
            let (a, bb) = (corner(i), corner(j));
            let mid = mul(add(a, bb), 0.5);
            let pm = cam.project(mid);
            let mut out = [pm[0] - c2[0], pm[1] - c2[1]];
            if d == 2 {
                // ticks of the vertical axis point left
                out = [-1.0, 0.0];
            }
            let ol = (out[0] * out[0] + out[1] * out[1]).sqrt().max(1e-3);
            let out = [out[0] / ol, out[1] / ol];
            let anchor: [i8; 2] = if out[0].abs() > out[1].abs() {
                [if out[0] > 0.0 { -1 } else { 1 }, 0]
            } else {
                [0, if out[1] > 0.0 { -1 } else { 1 }]
            };
            let pa = cam.project(a);
            let pb = cam.project(bb);
            let len_px = ((pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2)).sqrt();
            let tk = ticks(r[d][0], r[d][1], (len_px / 55.0).clamp(2.5, 6.0) as f64);
            let mut max_lw: f32 = 0.0;
            for (v, l) in tk.major.iter().zip(&tk.labels) {
                let f = (v - r[d][0]) / (r[d][1] - r[d][0]);
                let mut p = a;
                p[d] = (f - 0.5) * b[d];
                let pp = cam.project(p);
                cmds.push(Cmd::Line { pts: vec![pp, [pp[0] + out[0] * 4.0, pp[1] + out[1] * 4.0]], color: BOX, width: 0.8, dash: vec![], closed: false });
                cmds.push(Cmd::Text { at: [pp[0] + out[0] * 7.0, pp[1] + out[1] * 7.0], text: l.clone(), size: TICK_FONT - 1.0, color: INK, anchor, angle: 0.0 });
                max_lw = max_lw.max(text_width(l, TICK_FONT - 1.0));
            }
            if !s.axes_label[d].is_empty() {
                let dist = if anchor[1] == 0 { max_lw + 14.0 } else { TICK_FONT + 14.0 };
                cmds.push(Cmd::Text {
                    at: [pm[0] + out[0] * dist, pm[1] + out[1] * dist],
                    text: s.axes_label[d].clone(),
                    size: 12.0,
                    color: INK,
                    anchor,
                    angle: 0.0,
                });
            }
        }
    }
    if !s.label.is_empty() {
        cmds.push(Cmd::Text { at: [w / 2.0, 6.0], text: s.label.clone(), size: 13.0, color: INK, anchor: [0, -1], angle: 0.0 });
    }
    Drawing { size: [w, h], cmds, background: s.background.unwrap_or(WHITE) }
}

/// Rotate a viewpoint by screen drags (radians): dx turns around the vertical
/// axis, dy tilts, staying clear of the poles.
pub fn rotate(view: [f64; 3], dx: f64, dy: f64) -> [f64; 3] {
    let r = dot(view, view).sqrt().max(1e-6);
    let mut az = view[1].atan2(view[0]);
    let mut el = (view[2] / r).clamp(-1.0, 1.0).asin();
    az -= dx;
    el = (el + dy).clamp(-1.45, 1.45);
    [r * el.cos() * az.cos(), r * el.cos() * az.sin(), r * el.sin()]
}
