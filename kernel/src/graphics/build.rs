//! From Graphics[...] and Graphics3D[...] expressions to scenes: graphics
//! directives, primitives, GraphicsComplex, and the options that control
//! the frame around them. Also Show.

use super::color;
use super::{Legend, Prim2, Rgba, Scene, Scene2, Scene3, Size, Style};
use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::num;

// ---------------------------------------------------------------------------
// Options
// ---------------------------------------------------------------------------

/// Rules among the arguments (lists of rules are flattened), in order.
pub fn options(args: &[Expr]) -> Vec<(String, Expr)> {
    let mut out = Vec::new();
    for a in args {
        if (a.has_head("Rule") || a.has_head("RuleDelayed")) && a.args().len() == 2 {
            if let Some(n) = a.args()[0].sym_name() {
                out.push((n.to_string(), a.args()[1].clone()));
            } else if let Some(s) = a.args()[0].as_str() {
                out.push((s.to_string(), a.args()[1].clone()));
            }
        } else if a.is_list() && !a.args().is_empty() && a.args().iter().all(|r| r.has_head("Rule") || r.has_head("RuleDelayed")) {
            out.extend(options(a.args()));
        }
    }
    out
}

pub fn is_option(a: &Expr) -> bool {
    (a.has_head("Rule") || a.has_head("RuleDelayed")) && a.args().len() == 2 && (a.args()[0].sym_name().is_some() || a.args()[0].as_str().is_some())
}

/// First value given for an option.
pub fn opt<'a>(o: &'a [(String, Expr)], name: &str) -> Option<&'a Expr> {
    o.iter().find(|(n, _)| n == name).map(|(_, v)| v)
}

pub fn is_auto(e: Option<&Expr>) -> bool {
    match e {
        None => true,
        Some(e) => e.is_sym("Automatic"),
    }
}

/// Text for a label option: strings as they are, other expressions formatted.
pub fn label_text(e: &Expr) -> String {
    match e {
        Expr::Str(s) => s.to_string(),
        _ if e.is_sym("None") || e.is_sym("Automatic") => String::new(),
        _ if e.has_head("Style") && !e.args().is_empty() => label_text(&e.args()[0]),
        _ if e.has_head("HoldForm") && e.args().len() == 1 => crate::format::standard(&e.args()[0]),
        _ => crate::format::standard(e),
    }
}

fn truth(e: &Expr) -> Option<bool> {
    if e.is_true() {
        Some(true)
    } else if e.is_false() || e.is_sym("None") {
        Some(false)
    } else {
        None
    }
}

pub(crate) fn image_width(e: Option<&Expr>, default: f32) -> f32 {
    let e = match e {
        Some(e) => e,
        None => return default,
    };
    if let Some(v) = num::num_f64(e) {
        return (v as f32).clamp(40.0, 4000.0);
    }
    if e.is_list() && !e.args().is_empty() {
        if let Some(v) = num::num_f64(&e.args()[0]) {
            return (v as f32).clamp(40.0, 4000.0);
        }
    }
    match e.sym_name() {
        Some("Tiny") => 100.0,
        Some("Small") => 200.0,
        Some("Medium") => 360.0,
        Some("Large") => 576.0,
        _ => default,
    }
}

fn padding(e: Option<&Expr>, dims: usize) -> Vec<Option<f64>> {
    let one = |e: &Expr| -> Option<f64> {
        if e.is_sym("None") {
            Some(0.0)
        } else if e.has_head("Scaled") && e.args().len() == 1 {
            num::num_f64(&e.args()[0])
        } else {
            None
        }
    };
    match e {
        Some(e) if e.is_list() && e.args().len() == dims => e.args().iter().map(one).collect(),
        Some(e) => vec![one(e); dims],
        None => vec![None; dims],
    }
}

/// PlotRange: explicit [min, max] for each dimension where one is given.
fn range_spec(k: &mut Kernel, e: Option<&Expr>, dims: usize) -> R<Vec<Option<[f64; 2]>>> {
    let mut out = vec![None; dims];
    let e = match e {
        Some(e) => e,
        None => return Ok(out),
    };
    let pair = |k: &mut Kernel, e: &Expr| -> R<Option<[f64; 2]>> {
        if e.is_list() && e.args().len() == 2 {
            let a = crate::builtins::arith::nvalue(k, &e.args()[0])?;
            let b = crate::builtins::arith::nvalue(k, &e.args()[1])?;
            if let (Some(a), Some(b)) = (a, b) {
                if a.is_finite() && b.is_finite() && a < b {
                    return Ok(Some([a, b]));
                }
            }
        }
        Ok(None)
    };
    if let Some(s) = crate::builtins::arith::nvalue(k, e)? {
        if s > 0.0 && s.is_finite() {
            out[dims - 1] = Some([-s, s]);
        }
        return Ok(out);
    }
    if e.is_list() && e.args().len() == dims && e.args().iter().all(|a| a.is_list() || a.is_sym("Automatic") || a.is_sym("All") || a.is_sym("Full")) {
        for (i, a) in e.args().iter().enumerate() {
            out[i] = pair(k, a)?;
        }
        return Ok(out);
    }
    out[dims - 1] = pair(k, e)?;
    Ok(out)
}

// ---------------------------------------------------------------------------
// Directives
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct Cur {
    pub color: Rgba,
    pub face: Option<Rgba>,
    pub edge: Option<(Rgba, Size)>,
    pub thick: Size,
    pub dash: Vec<Size>,
    pub point: Size,
    pub opacity: Option<f32>,
    pub font: f32,
}

pub const FACE3: Rgba = [0.86, 0.84, 0.80, 1.0];

impl Cur {
    pub fn default2() -> Cur {
        Cur {
            color: [0.0, 0.0, 0.0, 1.0],
            face: None,
            edge: None,
            thick: Size::Abs(1.0),
            dash: Vec::new(),
            point: Size::Rel(0.012),
            opacity: None,
            font: 12.0,
        }
    }
    pub fn default3() -> Cur {
        Cur { face: Some(FACE3), edge: Some(([0.15, 0.15, 0.15, 0.7], Size::Abs(0.7))), ..Cur::default2() }
    }
    pub fn style(&self) -> Style {
        let o = self.opacity.unwrap_or(1.0);
        let fade = |c: Rgba| [c[0], c[1], c[2], c[3] * o];
        Style {
            color: fade(self.color),
            face: self.face.map(fade),
            edge: self.edge,
            thick: self.thick,
            dash: self.dash.clone(),
            point: self.point,
            font: self.font,
        }
    }
}

fn named_size(e: &Expr, tiny: f32, small: f32, medium: f32, large: f32) -> Option<f32> {
    match e.sym_name()? {
        "Tiny" => Some(tiny),
        "Small" => Some(small),
        "Medium" => Some(medium),
        "Large" => Some(large),
        _ => None,
    }
}

fn fnum(e: &Expr) -> Option<f32> {
    num::num_f64(e).map(|v| v as f32)
}

/// Apply a graphics directive; false if `e` is not one.
pub fn directive(cur: &mut Cur, e: &Expr) -> bool {
    if let Some(c) = color::parse(e) {
        cur.color = c;
        cur.face = None;
        return true;
    }
    let a = e.args();
    if let Some(n) = e.sym_name() {
        match n {
            "Thick" => cur.thick = Size::Abs(2.0),
            "Thin" => cur.thick = Size::Abs(0.5),
            "Dashed" => cur.dash = vec![Size::Abs(6.0), Size::Abs(4.0)],
            "Dotted" => cur.dash = vec![Size::Abs(1.5), Size::Abs(3.0)],
            "DotDashed" => cur.dash = vec![Size::Abs(7.0), Size::Abs(3.0), Size::Abs(1.5), Size::Abs(3.0)],
            _ => return false,
        }
        return true;
    }
    match e.head_name() {
        Some("Directive") | Some("List") => {
            for d in a {
                directive(cur, d);
            }
            true
        }
        Some("Opacity") if !a.is_empty() => {
            if a.len() == 2 {
                if let Some(c) = color::parse(&a[1]) {
                    cur.color = c;
                    cur.face = None;
                }
            }
            if let Some(v) = fnum(&a[0]) {
                cur.opacity = Some(v.clamp(0.0, 1.0));
            }
            true
        }
        Some("Thickness") if a.len() == 1 => {
            if let Some(v) = fnum(&a[0]).or_else(|| named_size(&a[0], 0.001, 0.003, 0.006, 0.01)) {
                cur.thick = Size::Rel(v.max(0.0));
            }
            true
        }
        Some("AbsoluteThickness") if a.len() == 1 => {
            if let Some(v) = fnum(&a[0]).or_else(|| named_size(&a[0], 0.25, 0.5, 1.5, 2.5)) {
                cur.thick = Size::Abs(v.max(0.0));
            }
            true
        }
        Some("PointSize") if a.len() == 1 => {
            if let Some(v) = fnum(&a[0]).or_else(|| named_size(&a[0], 0.004, 0.008, 0.012, 0.02)) {
                cur.point = Size::Rel(v.max(0.0));
            }
            true
        }
        Some("AbsolutePointSize") if a.len() == 1 => {
            if let Some(v) = fnum(&a[0]).or_else(|| named_size(&a[0], 1.5, 3.0, 5.0, 8.0)) {
                cur.point = Size::Abs(v.max(0.0));
            }
            true
        }
        Some(h @ ("Dashing" | "AbsoluteDashing")) if a.len() == 1 => {
            let mk = |v: f32| if h == "Dashing" { Size::Rel(v) } else { Size::Abs(v) };
            if let Some(v) = fnum(&a[0]).or_else(|| named_size(&a[0], 0.005, 0.01, 0.02, 0.04)) {
                cur.dash = vec![mk(v), mk(v)];
            } else if a[0].is_list() {
                let vs: Vec<Size> = a[0].args().iter().filter_map(|x| fnum(x).or_else(|| named_size(x, 0.005, 0.01, 0.02, 0.04))).map(mk).collect();
                cur.dash = if vs.len() == 1 { vec![vs[0], vs[0]] } else { vs };
            } else if a[0].is_sym("None") {
                cur.dash.clear();
            }
            true
        }
        Some("EdgeForm") => {
            if a.is_empty() || a[0].is_sym("None") {
                cur.edge = None;
            } else {
                let mut ec = Cur::default2();
                if let Some((c, t)) = cur.edge {
                    ec.color = c;
                    ec.thick = t;
                }
                for d in a {
                    directive(&mut ec, d);
                }
                let mut c = ec.color;
                if let Some(o) = ec.opacity {
                    c[3] *= o;
                }
                cur.edge = Some((c, ec.thick));
            }
            true
        }
        Some("FaceForm") => {
            if a.is_empty() || a[0].is_sym("None") {
                cur.face = Some([0.0, 0.0, 0.0, 0.0]);
            } else {
                let mut fc = Cur::default2();
                fc.color = cur.fill_color();
                for d in a {
                    directive(&mut fc, d);
                }
                let mut c = fc.color;
                if let Some(o) = fc.opacity {
                    c[3] *= o;
                }
                cur.face = Some(c);
            }
            true
        }
        _ => false,
    }
}

impl Cur {
    fn fill_color(&self) -> Rgba {
        self.face.unwrap_or(self.color)
    }
}

fn intern_style(styles: &mut Vec<Style>, s: Style) -> u16 {
    if let Some(i) = styles.iter().position(|t| *t == s) {
        return i as u16;
    }
    styles.push(s);
    (styles.len() - 1).min(u16::MAX as usize) as u16
}

// ---------------------------------------------------------------------------
// Coordinates
// ---------------------------------------------------------------------------

fn value(k: &mut Kernel, e: &Expr) -> R<Option<f64>> {
    if let Some(v) = num::num_f64(e) {
        return Ok(Some(v));
    }
    crate::builtins::arith::nvalue(k, e)
}

fn point_n(k: &mut Kernel, e: &Expr, n: usize) -> R<Option<Vec<f64>>> {
    if !e.is_list() || e.args().len() != n {
        return Ok(None);
    }
    let mut v = Vec::with_capacity(n);
    for a in e.args() {
        match value(k, a)? {
            Some(x) if x.is_finite() => v.push(x),
            _ => return Ok(None),
        }
    }
    Ok(Some(v))
}

/// Vertex coordinates shared by the primitives inside a GraphicsComplex.
struct Gc {
    pts: Vec<Vec<f64>>,
    vcol: Option<Vec<Rgba>>,
}

/// One point: explicit coordinates, or a GraphicsComplex index.
fn coord(k: &mut Kernel, e: &Expr, n: usize, gc: Option<&Gc>) -> R<Option<Vec<f64>>> {
    if let (Some(g), Some(i)) = (gc, e.as_i64()) {
        return Ok(if i >= 1 && (i as usize) <= g.pts.len() { Some(g.pts[i as usize - 1].clone()) } else { None });
    }
    point_n(k, e, n)
}

fn is_point_like(e: &Expr, n: usize, gc: bool) -> bool {
    (gc && e.as_i64().is_some()) || (e.is_list() && e.args().len() == n && e.args().iter().all(|a| !a.is_list()))
}

/// A list of points, or a list of lists of points (several lines or polygons).
fn coord_lists(k: &mut Kernel, e: &Expr, n: usize, gc: Option<&Gc>) -> R<Vec<Vec<Vec<f64>>>> {
    if !e.is_list() {
        return Ok(vec![]);
    }
    let a = e.args();
    let single = a.is_empty() || is_point_like(&a[0], n, gc.is_some());
    let groups: Vec<&Expr> = if single { vec![e] } else { a.iter().collect() };
    let mut out = Vec::new();
    for g in groups {
        let mut pts = Vec::new();
        if g.is_list() {
            for p in g.args() {
                if let Some(v) = coord(k, p, n, gc)? {
                    pts.push(v);
                }
            }
        }
        out.push(pts);
    }
    Ok(out)
}

fn indices(e: &Expr) -> Option<Vec<Vec<usize>>> {
    if !e.is_list() {
        return None;
    }
    let a = e.args();
    let one = |l: &Expr| -> Option<Vec<usize>> {
        l.args().iter().map(|x| x.as_i64().filter(|&i| i >= 1).map(|i| i as usize - 1)).collect()
    };
    if !a.is_empty() && a[0].as_i64().is_some() {
        return Some(vec![one(e)?]);
    }
    a.iter().map(|l| if l.is_list() { one(l) } else { None }).collect()
}

fn to2(v: &[f64]) -> [f64; 2] {
    [v[0], v[1]]
}

fn to3(v: &[f64]) -> [f64; 3] {
    [v[0], v[1], v[2]]
}

/// Ear-clipping triangulation of a simple polygon (indices into `p`).
pub fn triangulate(p: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let n = p.len();
    if n < 3 {
        return vec![];
    }
    let area: f64 = (0..n).map(|i| {
        let (a, b) = (p[i], p[(i + 1) % n]);
        a[0] * b[1] - b[0] * a[1]
    }).sum();
    let ccw = area > 0.0;
    let mut idx: Vec<usize> = (0..n).collect();
    let mut out = Vec::new();
    let cross = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let mut guard = 0;
    while idx.len() > 3 && guard < 4 * n * n {
        guard += 1;
        let m = idx.len();
        let mut found = false;
        for i in 0..m {
            let (ia, ib, ic) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let c = cross(p[ia], p[ib], p[ic]);
            if (ccw && c <= 0.0) || (!ccw && c >= 0.0) {
                continue;
            }
            let inside = idx.iter().any(|&j| {
                if j == ia || j == ib || j == ic {
                    return false;
                }
                let (d1, d2, d3) = (cross(p[ia], p[ib], p[j]), cross(p[ib], p[ic], p[j]), cross(p[ic], p[ia], p[j]));
                if ccw {
                    d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0
                } else {
                    d1 <= 0.0 && d2 <= 0.0 && d3 <= 0.0
                }
            });
            if inside {
                continue;
            }
            out.push([ia, ib, ic]);
            idx.remove(i);
            found = true;
            break;
        }
        if !found {
            // degenerate or self-intersecting: fall back to a fan
            for i in 1..idx.len() - 1 {
                out.push([idx[0], idx[i], idx[i + 1]]);
            }
            return out;
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

// ---------------------------------------------------------------------------
// 2D
// ---------------------------------------------------------------------------

struct B2<'a> {
    k: &'a mut Kernel,
    prims: Vec<Prim2>,
    styles: Vec<Style>,
}

impl<'a> B2<'a> {
    fn sid(&mut self, cur: &Cur) -> u16 {
        intern_style(&mut self.styles, cur.style())
    }

    fn walk(&mut self, e: &Expr, cur: &mut Cur, gc: Option<&Gc>) -> R<()> {
        self.k.check_abort()?;
        if e.is_list() {
            let mut inner = cur.clone();
            for a in e.args() {
                self.walk(a, &mut inner, gc)?;
            }
            return Ok(());
        }
        if directive(cur, e) {
            return Ok(());
        }
        let a = e.args();
        match e.head_name() {
            Some("Style") if !a.is_empty() => {
                let mut c = cur.clone();
                for d in &a[1..] {
                    directive(&mut c, d);
                }
                self.walk(&a[0], &mut c, gc)?;
            }
            Some("GraphicsComplex") if a.len() >= 2 => {
                let mut pts = Vec::new();
                if a[0].is_list() {
                    for p in a[0].args() {
                        match point_n(self.k, p, 2)? {
                            Some(v) => pts.push(v),
                            None => pts.push(vec![f64::NAN, f64::NAN]),
                        }
                    }
                }
                let o = options(&a[2..]);
                let vcol = opt(&o, "VertexColors").map(|v| v.args().iter().map(|c| color::parse(c).unwrap_or([0.0, 0.0, 0.0, 1.0])).collect::<Vec<_>>());
                let g = Gc { pts, vcol: vcol.filter(|v| !v.is_empty()) };
                self.walk(&a[1], cur, Some(&g))?;
            }
            Some("Point") if a.len() == 1 => {
                let s = self.sid(cur);
                let pts: Vec<[f64; 2]> = if is_point_like(&a[0], 2, gc.is_some()) {
                    coord(self.k, &a[0], 2, gc)?.map(|v| vec![to2(&v)]).unwrap_or_default()
                } else {
                    coord_lists(self.k, &a[0], 2, gc)?.concat().iter().map(|v| to2(v)).collect()
                };
                if !pts.is_empty() {
                    self.prims.push(Prim2::Points { s, pts });
                }
            }
            Some(h @ ("Line" | "Arrow")) if !a.is_empty() => {
                let s = self.sid(cur);
                for l in coord_lists(self.k, &a[0], 2, gc)? {
                    if l.len() >= 2 {
                        let pts = l.iter().map(|v| to2(v)).collect();
                        self.prims.push(if h == "Line" { Prim2::Line { s, pts } } else { Prim2::Arrow { s, pts } });
                    }
                }
            }
            Some("Polygon") if !a.is_empty() => {
                if let Some(g) = gc {
                    if let Some(ix) = indices(&a[0]) {
                        self.gc_polygons(g, &ix, cur);
                        return Ok(());
                    }
                }
                let s = self.sid(cur);
                for l in coord_lists(self.k, &a[0], 2, gc)? {
                    if l.len() >= 3 {
                        self.prims.push(Prim2::Polygon { s, pts: l.iter().map(|v| to2(v)).collect() });
                    }
                }
            }
            Some("Rectangle") => {
                let p0 = match a.first() {
                    Some(p) => coord(self.k, p, 2, gc)?,
                    None => Some(vec![0.0, 0.0]),
                };
                let p0 = match p0 {
                    Some(p) => p,
                    None => return Ok(()),
                };
                let p1 = match a.get(1) {
                    Some(p) => coord(self.k, p, 2, gc)?,
                    None => Some(vec![p0[0] + 1.0, p0[1] + 1.0]),
                };
                if let Some(p1) = p1 {
                    let s = self.sid(cur);
                    let pts = vec![[p0[0], p0[1]], [p1[0], p0[1]], [p1[0], p1[1]], [p0[0], p1[1]]];
                    self.prims.push(Prim2::Polygon { s, pts });
                }
            }
            Some(h @ ("Circle" | "Disk")) => {
                let c = match a.first() {
                    Some(p) => coord(self.k, p, 2, gc)?,
                    None => Some(vec![0.0, 0.0]),
                };
                let c = match c {
                    Some(c) => to2(&c),
                    None => return Ok(()),
                };
                let r = match a.get(1) {
                    None => Some([1.0, 1.0]),
                    Some(r) => match value(self.k, r)? {
                        Some(v) => Some([v, v]),
                        None => point_n(self.k, r, 2)?.map(|v| to2(&v)),
                    },
                };
                let r = match r {
                    Some(r) => r,
                    None => return Ok(()),
                };
                let ang = match a.get(2) {
                    Some(t) => point_n(self.k, t, 2)?.map(|v| to2(&v)),
                    None => None,
                };
                let s = self.sid(cur);
                self.prims.push(if h == "Circle" { Prim2::Circle { s, c, r, a: ang } } else { Prim2::Disk { s, c, r, a: ang } });
            }
            Some("Text") if a.len() >= 2 => {
                let mut c = cur.clone();
                let text = text_of(&a[0], &mut c);
                if let Some(p) = coord(self.k, &a[1], 2, gc)? {
                    let off = match a.get(2) {
                        Some(o) => point_n(self.k, o, 2)?.map(|v| [v[0] as f32, v[1] as f32]).unwrap_or([0.0, 0.0]),
                        None => [0.0, 0.0],
                    };
                    let s = self.sid(&c);
                    self.prims.push(Prim2::Text { s, text, at: to2(&p), off });
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn gc_polygons(&mut self, g: &Gc, ix: &[Vec<usize>], cur: &Cur) {
        let st = cur.style();
        let fill = st.fill();
        let mut map = std::collections::HashMap::new();
        let mut pts: Vec<[f64; 2]> = Vec::new();
        let mut col = Vec::new();
        let mut tris = Vec::new();
        let mut outlines = Vec::new();
        for poly in ix {
            if poly.len() < 3 || poly.iter().any(|&i| i >= g.pts.len() || !g.pts[i][0].is_finite() || !g.pts[i][1].is_finite()) {
                continue;
            }
            let mut local = Vec::new();
            for &i in poly {
                let j = *map.entry(i).or_insert_with(|| {
                    pts.push(to2(&g.pts[i]));
                    let c = match &g.vcol {
                        Some(v) if i < v.len() => {
                            let mut c = v[i];
                            c[3] *= fill[3];
                            c
                        }
                        _ => fill,
                    };
                    col.push(color::pack(c));
                    pts.len() as u32 - 1
                });
                local.push(j);
            }
            if local.len() == 3 {
                tris.push([local[0], local[1], local[2]]);
            } else {
                let p: Vec<[f64; 2]> = local.iter().map(|&j| pts[j as usize]).collect();
                for t in triangulate(&p) {
                    tris.push([local[t[0]], local[t[1]], local[t[2]]]);
                }
            }
            if st.edge.is_some() {
                let mut l: Vec<[f64; 2]> = poly.iter().map(|&i| to2(&g.pts[i])).collect();
                l.push(l[0]);
                outlines.push(l);
            }
        }
        if !tris.is_empty() {
            self.prims.push(Prim2::Mesh { pts, tris, col });
        }
        if let Some((c, t)) = st.edge {
            let mut ec = cur.clone();
            ec.color = c;
            ec.thick = t;
            ec.opacity = None;
            ec.dash.clear();
            let es = self.sid(&ec);
            for l in outlines {
                self.prims.push(Prim2::Line { s: es, pts: l });
            }
        }
    }
}

/// The string of a Text primitive; Style[...] inside it sets size and color.
fn text_of(e: &Expr, cur: &mut Cur) -> String {
    if e.has_head("Style") && !e.args().is_empty() {
        for d in &e.args()[1..] {
            if let Some(v) = fnum(d) {
                cur.font = v.clamp(4.0, 200.0);
            } else if d.is_rule_named("FontSize") {
                if let Some(v) = fnum(&d.args()[1]) {
                    cur.font = v.clamp(4.0, 200.0);
                }
            } else {
                directive(cur, d);
            }
        }
        return text_of(&e.args()[0], cur);
    }
    label_text(e)
}

trait RuleNamed {
    fn is_rule_named(&self, n: &str) -> bool;
}

impl RuleNamed for Expr {
    fn is_rule_named(&self, n: &str) -> bool {
        self.has_head("Rule") && self.args().len() == 2 && self.args()[0].is_sym(n)
    }
}

fn grow(b: &mut [[f64; 2]], dim: usize, v: f64) {
    if v.is_finite() {
        b[dim][0] = b[dim][0].min(v);
        b[dim][1] = b[dim][1].max(v);
    }
}

fn bounds2(prims: &[Prim2]) -> [[f64; 2]; 2] {
    let mut b = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
    let add = |p: [f64; 2], b: &mut [[f64; 2]; 2]| {
        grow(b, 0, p[0]);
        grow(b, 1, p[1]);
    };
    for p in prims {
        match p {
            Prim2::Line { pts, .. } | Prim2::Arrow { pts, .. } | Prim2::Points { pts, .. } | Prim2::Polygon { pts, .. } | Prim2::Mesh { pts, .. } => {
                for &q in pts {
                    add(q, &mut b);
                }
            }
            Prim2::Disk { c, r, .. } | Prim2::Circle { c, r, .. } => {
                add([c[0] - r[0], c[1] - r[1]], &mut b);
                add([c[0] + r[0], c[1] + r[1]], &mut b);
            }
            Prim2::Text { at, .. } => add(*at, &mut b),
        }
    }
    b
}

fn finish_range(auto: [f64; 2], explicit: Option<[f64; 2]>, pad: Option<f64>) -> [f64; 2] {
    let (mut lo, mut hi, is_auto) = match explicit {
        Some(r) => (r[0], r[1], false),
        None => (auto[0], auto[1], true),
    };
    if !lo.is_finite() || !hi.is_finite() {
        lo = 0.0;
        hi = 1.0;
    }
    if hi - lo <= 1e-300_f64.max(1e-12 * lo.abs().max(hi.abs())) {
        let d = if lo == 0.0 { 1.0 } else { lo.abs() * 0.1 };
        lo -= d;
        hi += d;
    }
    let p = pad.unwrap_or(if is_auto { 0.02 } else { 0.0 });
    let d = (hi - lo) * p;
    [lo - d, hi + d]
}

fn graphics2(k: &mut Kernel, e: &Expr) -> R<Scene2> {
    let a = e.args();
    let o = options(&a[1.min(a.len())..]);
    let mut b = B2 { k, prims: Vec::new(), styles: Vec::new() };
    if let Some(p) = a.first() {
        if !is_option(p) {
            let mut cur = Cur::default2();
            b.walk(p, &mut cur, None)?;
        }
    }
    let k = b.k;
    let auto = bounds2(&b.prims);
    let spec = range_spec(k, opt(&o, "PlotRange"), 2)?;
    let pad = padding(opt(&o, "PlotRangePadding"), 2);
    let range = [finish_range(auto[0], spec[0], pad[0]), finish_range(auto[1], spec[1], pad[1])];
    let aspect = match opt(&o, "AspectRatio") {
        None => None,
        Some(v) if v.is_sym("Automatic") => None,
        Some(v) if v.is_sym("Full") => Some(1.0 / 1.618),
        Some(v) => crate::builtins::arith::nvalue(k, v)?.filter(|x| x.is_finite() && *x > 0.0),
    };
    let axes = match opt(&o, "Axes") {
        Some(v) if v.is_list() && v.args().len() == 2 => [truth(&v.args()[0]).unwrap_or(false), truth(&v.args()[1]).unwrap_or(false)],
        Some(v) => {
            let t = truth(v).unwrap_or(false);
            [t, t]
        }
        None => [false, false],
    };
    let origin = match opt(&o, "AxesOrigin") {
        Some(v) => point_n(k, v, 2)?.map(|v| to2(&v)),
        None => None,
    };
    let two_labels = |v: Option<&Expr>| -> [String; 2] {
        match v {
            Some(v) if v.is_list() && v.args().len() == 2 => [label_text(&v.args()[0]), label_text(&v.args()[1])],
            Some(v) if v.is_list() && v.args().len() == 1 => [label_text(&v.args()[0]), String::new()],
            Some(v) => [String::new(), label_text(v)],
            None => [String::new(), String::new()],
        }
    };
    let axes_label = two_labels(opt(&o, "AxesLabel"));
    let mut frame_label = two_labels(opt(&o, "FrameLabel"));
    if let Some(v) = opt(&o, "FrameLabel") {
        if !v.is_list() {
            frame_label = [label_text(v), String::new()];
        }
    }
    let label = opt(&o, "PlotLabel").map(label_text).unwrap_or_default();
    let frame = opt(&o, "Frame").and_then(truth).unwrap_or(false);
    let grid = match opt(&o, "GridLines") {
        Some(v) if v.is_sym("Automatic") || v.is_true() => [true, true],
        Some(v) if v.is_list() && v.args().len() == 2 => [v.args()[0].is_sym("Automatic"), v.args()[1].is_sym("Automatic")],
        _ => [false, false],
    };
    let width = image_width(opt(&o, "ImageSize"), 400.0);
    let background = opt(&o, "Background").and_then(color::parse);
    let mut styles = b.styles;
    let mut legend = Vec::new();
    if let Some(l) = opt(&o, "PlotLegends") {
        for item in l.args() {
            let it = item.args();
            if item.is_list() && it.len() == 3 {
                let mut cur = Cur::default2();
                directive(&mut cur, &it[1]);
                let s = intern_style(&mut styles, cur.style());
                let kind = match it[2].as_str() {
                    Some("Point") => 1,
                    Some("Swatch") => 2,
                    _ => 0,
                };
                legend.push(Legend { label: label_text(&it[0]), s, kind });
            }
        }
    }
    let mut tick_spec: [Option<Vec<(f64, String)>>; 2] = [None, None];
    if let Some(v) = opt(&o, "Ticks") {
        let specs: Vec<Expr> = if v.is_list() && v.args().len() == 2 { v.args().to_vec() } else { vec![v.clone(), v.clone()] };
        for (i, sp) in specs.iter().enumerate() {
            if sp.is_sym("None") {
                tick_spec[i] = Some(vec![]);
            } else if sp.is_list() {
                let mut marks = Vec::new();
                for t in sp.args() {
                    let (pos, lab) = if t.is_list() && !t.args().is_empty() { (&t.args()[0], t.args().get(1)) } else { (t, None) };
                    if let Some(p) = crate::builtins::arith::nvalue(k, pos)? {
                        let text = match lab {
                            Some(l) => label_text(l),
                            None => crate::format::standard(pos),
                        };
                        marks.push((p, text));
                    }
                }
                tick_spec[i] = Some(marks);
            }
        }
    }
    Ok(Scene2 { prims: b.prims, styles, range, aspect, axes, origin, axes_label, label, frame, frame_label, grid, width, legend, background, ticks: tick_spec })
}

// ---------------------------------------------------------------------------
// 3D
// ---------------------------------------------------------------------------

struct B3<'a> {
    k: &'a mut Kernel,
    s: Scene3,
}

impl<'a> B3<'a> {
    fn sid(&mut self, cur: &Cur) -> u16 {
        intern_style(&mut self.s.styles, cur.style())
    }

    fn vert(&mut self, p: [f64; 3], c: Option<Rgba>) -> u32 {
        self.s.verts.push(p);
        if let Some(c) = c {
            while self.s.vcol.len() + 1 < self.s.verts.len() {
                self.s.vcol.push(0);
            }
            self.s.vcol.push(color::pack(c));
        }
        self.s.verts.len() as u32 - 1
    }

    fn edge_style(&mut self, cur: &Cur) -> Option<u16> {
        let (c, t) = cur.edge?;
        let mut ec = cur.clone();
        ec.color = c;
        ec.thick = t;
        ec.opacity = None;
        ec.dash.clear();
        Some(self.sid(&ec))
    }

    /// Add a planar polygon given by vertex indices (fan triangulation).
    fn polygon(&mut self, ix: &[u32], cur: &Cur, edges: bool) {
        if ix.len() < 3 {
            return;
        }
        let s = self.sid(cur);
        for i in 1..ix.len() - 1 {
            self.s.tris.push([ix[0], ix[i], ix[i + 1]]);
            self.s.tri_s.push(s);
        }
        if edges {
            if let Some(es) = self.edge_style(cur) {
                let mut l = ix.to_vec();
                l.push(ix[0]);
                self.s.lines.push((es, l));
            }
        }
    }

    fn walk(&mut self, e: &Expr, cur: &mut Cur, gc: Option<(&Gc, u32)>) -> R<()> {
        self.k.check_abort()?;
        if e.is_list() {
            let mut inner = cur.clone();
            for a in e.args() {
                self.walk(a, &mut inner, gc)?;
            }
            return Ok(());
        }
        if directive(cur, e) {
            return Ok(());
        }
        let a = e.args();
        let gcp = gc.map(|g| g.0);
        match e.head_name() {
            Some("Style") if !a.is_empty() => {
                let mut c = cur.clone();
                for d in &a[1..] {
                    directive(&mut c, d);
                }
                self.walk(&a[0], &mut c, gc)?;
            }
            Some("GraphicsComplex") if a.len() >= 2 => {
                let mut pts = Vec::new();
                if a[0].is_list() {
                    for p in a[0].args() {
                        pts.push(point_n(self.k, p, 3)?.unwrap_or_else(|| vec![f64::NAN; 3]));
                    }
                }
                let o = options(&a[2..]);
                let vcol = opt(&o, "VertexColors").map(|v| v.args().iter().map(|c| color::parse(c).unwrap_or(FACE3)).collect::<Vec<_>>());
                let g = Gc { pts, vcol: vcol.filter(|v| !v.is_empty()) };
                // add the shared vertices once
                let base = self.s.verts.len() as u32;
                for (i, p) in g.pts.iter().enumerate() {
                    let c = g.vcol.as_ref().and_then(|v| v.get(i).copied());
                    self.vert(to3(p), c);
                }
                self.walk(&a[1], cur, Some((&g, base)))?;
            }
            Some("Polygon") if !a.is_empty() => {
                if let Some((g, base)) = gc {
                    if let Some(ix) = indices(&a[0]) {
                        for poly in ix {
                            if poly.iter().all(|&i| i < g.pts.len() && g.pts[i].iter().all(|v| v.is_finite())) {
                                let v: Vec<u32> = poly.iter().map(|&i| base + i as u32).collect();
                                self.polygon(&v, cur, true);
                            }
                        }
                        return Ok(());
                    }
                }
                for l in coord_lists(self.k, &a[0], 3, gcp)? {
                    let v: Vec<u32> = l.iter().map(|p| self.vert(to3(p), None)).collect();
                    self.polygon(&v, cur, true);
                }
            }
            Some(h @ ("Line" | "Arrow")) if !a.is_empty() => {
                let s = self.sid(cur);
                if let Some((g, base)) = gc {
                    if let Some(ix) = indices(&a[0]) {
                        for l in ix {
                            let v: Vec<u32> = l.iter().filter(|&&i| i < g.pts.len()).map(|&i| base + i as u32).collect();
                            if v.len() >= 2 {
                                self.s.lines.push((s, v));
                            }
                        }
                        return Ok(());
                    }
                }
                let _ = h;
                for l in coord_lists(self.k, &a[0], 3, gcp)? {
                    if l.len() >= 2 {
                        let v: Vec<u32> = l.iter().map(|p| self.vert(to3(p), None)).collect();
                        self.s.lines.push((s, v));
                    }
                }
            }
            Some("Point") if a.len() == 1 => {
                let s = self.sid(cur);
                if let Some((g, base)) = gc {
                    if let Some(ix) = indices(&a[0]) {
                        for i in ix.concat() {
                            if i < g.pts.len() {
                                self.s.points.push((s, base + i as u32));
                            }
                        }
                        return Ok(());
                    }
                }
                let pts = if is_point_like(&a[0], 3, false) {
                    point_n(self.k, &a[0], 3)?.map(|v| vec![v]).unwrap_or_default()
                } else {
                    coord_lists(self.k, &a[0], 3, None)?.concat()
                };
                for p in pts {
                    let v = self.vert(to3(&p), None);
                    self.s.points.push((s, v));
                }
            }
            Some("Sphere") => {
                let centers = match a.first() {
                    None => vec![vec![0.0, 0.0, 0.0]],
                    Some(c) if is_point_like(c, 3, false) => point_n(self.k, c, 3)?.into_iter().collect(),
                    Some(c) => coord_lists(self.k, c, 3, None)?.concat(),
                };
                let r = match a.get(1) {
                    Some(r) => value(self.k, r)?.unwrap_or(1.0),
                    None => 1.0,
                };
                for c in centers {
                    self.sphere(to3(&c), r, cur);
                }
            }
            Some("Cuboid") => {
                let p0 = match a.first() {
                    Some(p) => point_n(self.k, p, 3)?,
                    None => Some(vec![0.0; 3]),
                };
                if let Some(p0) = p0 {
                    let p1 = match a.get(1) {
                        Some(p) => point_n(self.k, p, 3)?,
                        None => Some(p0.iter().map(|v| v + 1.0).collect()),
                    };
                    if let Some(p1) = p1 {
                        self.cuboid(to3(&p0), to3(&p1), cur);
                    }
                }
            }
            Some("Cylinder") => {
                let ends = match a.first() {
                    Some(l) => coord_lists(self.k, l, 3, None)?.concat(),
                    None => vec![vec![0.0, 0.0, -1.0], vec![0.0, 0.0, 1.0]],
                };
                let r = match a.get(1) {
                    Some(r) => value(self.k, r)?.unwrap_or(1.0),
                    None => 1.0,
                };
                if ends.len() == 2 {
                    self.cylinder(to3(&ends[0]), to3(&ends[1]), r, cur);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn sphere(&mut self, c: [f64; 3], r: f64, cur: &Cur) {
        let (nl, nm) = (18usize, 36usize);
        let s = self.sid(cur);
        let base = self.s.verts.len() as u32;
        for i in 0..=nl {
            let th = std::f64::consts::PI * i as f64 / nl as f64;
            for j in 0..nm {
                let ph = 2.0 * std::f64::consts::PI * j as f64 / nm as f64;
                self.vert([c[0] + r * th.sin() * ph.cos(), c[1] + r * th.sin() * ph.sin(), c[2] + r * th.cos()], None);
            }
        }
        let id = |i: usize, j: usize| base + (i * nm + j % nm) as u32;
        for i in 0..nl {
            for j in 0..nm {
                if i > 0 {
                    self.s.tris.push([id(i, j), id(i + 1, j), id(i, j + 1)]);
                    self.s.tri_s.push(s);
                }
                if i + 1 < nl {
                    self.s.tris.push([id(i, j + 1), id(i + 1, j), id(i + 1, j + 1)]);
                    self.s.tri_s.push(s);
                }
            }
        }
    }

    fn cuboid(&mut self, p: [f64; 3], q: [f64; 3], cur: &Cur) {
        let c = |i: usize| [if i & 1 == 0 { p[0] } else { q[0] }, if i & 2 == 0 { p[1] } else { q[1] }, if i & 4 == 0 { p[2] } else { q[2] }];
        let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        for f in faces {
            let v: Vec<u32> = f.iter().map(|&i| self.vert(c(i), None)).collect();
            self.polygon(&v, cur, true);
        }
    }

    fn cylinder(&mut self, p: [f64; 3], q: [f64; 3], r: f64, cur: &Cur) {
        let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if len == 0.0 {
            return;
        }
        let w = [d[0] / len, d[1] / len, d[2] / len];
        let t = if w[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let mut u = cross(w, t);
        let ul = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
        u = [u[0] / ul, u[1] / ul, u[2] / ul];
        let v = cross(w, u);
        let n = 36;
        let ring = |c: [f64; 3], k: usize| {
            let a = 2.0 * std::f64::consts::PI * k as f64 / n as f64;
            let (ca, sa) = (a.cos() * r, a.sin() * r);
            [c[0] + u[0] * ca + v[0] * sa, c[1] + u[1] * ca + v[1] * sa, c[2] + u[2] * ca + v[2] * sa]
        };
        let s = self.sid(cur);
        let base = self.s.verts.len() as u32;
        for k in 0..n {
            self.vert(ring(p, k), None);
            self.vert(ring(q, k), None);
        }
        for k in 0..n as u32 {
            let k1 = (k + 1) % n as u32;
            let (a0, b0, a1, b1) = (base + 2 * k, base + 2 * k + 1, base + 2 * k1, base + 2 * k1 + 1);
            self.s.tris.push([a0, a1, b1]);
            self.s.tri_s.push(s);
            self.s.tris.push([a0, b1, b0]);
            self.s.tri_s.push(s);
        }
        for (c, off) in [(p, 0u32), (q, 1u32)] {
            let cv: Vec<u32> = (0..n).map(|k| self.vert(ring(c, k), None)).collect();
            let _ = off;
            self.polygon(&cv, cur, true);
        }
    }
}

fn graphics3(k: &mut Kernel, e: &Expr) -> R<Scene3> {
    let a = e.args();
    let o = options(&a[1.min(a.len())..]);
    let empty = Scene3 {
        verts: vec![],
        tris: vec![],
        tri_s: vec![],
        vcol: vec![],
        lines: vec![],
        points: vec![],
        styles: vec![],
        range: [[0.0, 1.0]; 3],
        ratios: [1.0; 3],
        boxed: true,
        axes: false,
        axes_label: Default::default(),
        label: String::new(),
        width: 400.0,
        view: [1.3, -2.4, 2.0],
        background: None,
    };
    let mut b = B3 { k, s: empty };
    if let Some(p) = a.first() {
        if !is_option(p) {
            let mut cur = Cur::default3();
            b.walk(p, &mut cur, None)?;
        }
    }
    let k = b.k;
    let mut s = b.s;
    if !s.vcol.is_empty() {
        while s.vcol.len() < s.verts.len() {
            s.vcol.push(0);
        }
    }
    // bounds of the vertices actually used
    let mut used = vec![false; s.verts.len()];
    for t in &s.tris {
        for &i in t {
            used[i as usize] = true;
        }
    }
    for (_, l) in &s.lines {
        for &i in l {
            used[i as usize] = true;
        }
    }
    for &(_, i) in &s.points {
        used[i as usize] = true;
    }
    let mut bd = [[f64::INFINITY, f64::NEG_INFINITY]; 3];
    for (i, p) in s.verts.iter().enumerate() {
        if used[i] {
            for d in 0..3 {
                if p[d].is_finite() {
                    bd[d][0] = bd[d][0].min(p[d]);
                    bd[d][1] = bd[d][1].max(p[d]);
                }
            }
        }
    }
    let spec = range_spec(k, opt(&o, "PlotRange"), 3)?;
    let pad = padding(opt(&o, "PlotRangePadding"), 3);
    for d in 0..3 {
        s.range[d] = finish_range(bd[d], spec[d], Some(pad[d].unwrap_or(0.0)));
    }
    s.ratios = match opt(&o, "BoxRatios") {
        Some(v) if v.is_list() && v.args().len() == 3 => {
            let r: Option<Vec<f64>> = v.args().iter().map(num::num_f64).collect();
            match r {
                Some(r) if r.iter().all(|x| *x > 0.0) => [r[0], r[1], r[2]],
                _ => [1.0; 3],
            }
        }
        _ => {
            let w: Vec<f64> = (0..3).map(|d| s.range[d][1] - s.range[d][0]).collect();
            let m = w.iter().cloned().fold(0.0, f64::max);
            // keep very thin boxes visible
            [(w[0] / m).max(0.05), (w[1] / m).max(0.05), (w[2] / m).max(0.05)]
        }
    };
    s.boxed = opt(&o, "Boxed").and_then(truth).unwrap_or(true);
    s.axes = opt(&o, "Axes").and_then(|v| if v.is_list() { v.args().first().and_then(truth) } else { truth(v) }).unwrap_or(false);
    if let Some(v) = opt(&o, "AxesLabel") {
        if v.is_list() {
            for (i, l) in v.args().iter().take(3).enumerate() {
                s.axes_label[i] = label_text(l);
            }
        } else {
            s.axes_label[2] = label_text(v);
        }
    }
    s.label = opt(&o, "PlotLabel").map(label_text).unwrap_or_default();
    s.width = image_width(opt(&o, "ImageSize"), 400.0);
    if let Some(v) = opt(&o, "ViewPoint") {
        if let Some(p) = point_n(k, v, 3)? {
            if p.iter().any(|x| *x != 0.0) {
                s.view = to3(&p);
            }
        } else {
            s.view = match v.sym_name() {
                Some("Front") => [0.0, -3.0, 0.0],
                Some("Back") => [0.0, 3.0, 0.0],
                Some("Above") | Some("Top") => [0.0, -0.01, 3.0],
                Some("Below") | Some("Bottom") => [0.0, -0.01, -3.0],
                Some("Left") => [-3.0, 0.0, 0.0],
                Some("Right") => [3.0, 0.0, 0.0],
                _ => s.view,
            };
        }
    }
    s.background = opt(&o, "Background").and_then(color::parse);
    Ok(s)
}

// ---------------------------------------------------------------------------
// Entry points
// ---------------------------------------------------------------------------

pub fn is_graphics(e: &Expr) -> bool {
    e.has_head("Graphics") || e.has_head("Graphics3D")
}

/// The scene for a result, if it is graphics (or a row of graphics).
pub fn scene_of(k: &mut Kernel, e: &Expr) -> R<Option<Scene>> {
    match e.head_name() {
        Some("Graphics") => Ok(Some(Scene::G2(Box::new(graphics2(k, e)?)))),
        Some("Graphics3D") => Ok(Some(Scene::G3(Box::new(graphics3(k, e)?)))),
        Some("GraphicsRow") if !e.args().is_empty() && e.args()[0].is_list() => row(k, e.args()[0].args()),
        Some("List") if !e.args().is_empty() && e.args().len() <= 8 && e.args().iter().all(is_graphics) => row(k, e.args()),
        _ => Ok(None),
    }
}

fn row(k: &mut Kernel, items: &[Expr]) -> R<Option<Scene>> {
    let n = items.iter().filter(|g| is_graphics(g)).count().max(1);
    let w = (760.0 / n as f32).clamp(160.0, 400.0);
    let mut v = Vec::new();
    for g in items {
        if !is_graphics(g) {
            continue;
        }
        let has_size = options(&g.args()[1.min(g.args().len())..]).iter().any(|(n, _)| n == "ImageSize");
        let g = if has_size {
            g.clone()
        } else {
            let mut a = g.args().to_vec();
            a.push(Expr::call("Rule", vec![Expr::sym("ImageSize"), Expr::Real(w as f64)]));
            g.with_args(a)
        };
        if let Some(s) = scene_of(k, &g)? {
            v.push(s);
        }
    }
    Ok(if v.is_empty() { None } else { Some(Scene::Row(v)) })
}

/// Show[g1, g2, ..., opts]: the primitives of all graphics, with the options
/// of the first; plot ranges given by the plots are combined.
pub fn show(_k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let mut gs: Vec<Expr> = Vec::new();
    let mut extra: Vec<Expr> = Vec::new();
    fn collect(a: &Expr, gs: &mut Vec<Expr>) -> bool {
        if is_graphics(a) {
            gs.push(a.clone());
            true
        } else if a.is_list() && a.args().iter().all(|x| is_graphics(x) || x.is_list()) && !a.args().is_empty() {
            a.args().iter().all(|x| collect(x, gs))
        } else {
            false
        }
    }
    for a in e.args() {
        if is_option(a) {
            extra.push(a.clone());
        } else if !collect(a, &mut gs) {
            return Ok(None);
        }
    }
    if gs.is_empty() {
        return Ok(None);
    }
    let head = gs[0].head();
    if gs.iter().any(|g| g.head() != head) {
        return Ok(None);
    }
    let mut prims = Vec::new();
    let mut ranges: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut all_ranges = true;
    let mut legends = Vec::new();
    for g in &gs {
        let a = g.args();
        if let Some(p) = a.first() {
            if !is_option(p) {
                prims.push(p.clone());
            }
        }
        let o = options(&a[1.min(a.len())..]);
        match opt(&o, "PlotRange") {
            Some(r) if r.is_list() && r.args().iter().all(|x| x.is_list() && x.args().len() == 2) => {
                let v: Option<Vec<[f64; 2]>> = r.args().iter().map(|x| Some([num::num_f64(&x.args()[0])?, num::num_f64(&x.args()[1])?])).collect();
                match v {
                    Some(v) => ranges.push(v),
                    None => all_ranges = false,
                }
            }
            _ => all_ranges = false,
        }
        if let Some(l) = opt(&o, "PlotLegends") {
            legends.extend(l.args().iter().cloned());
        }
    }
    let mut opts: Vec<Expr> = extra.clone();
    let given = |n: &str| extra.iter().any(|r| r.args()[0].is_sym(n));
    if !given("PlotRange") && all_ranges && ranges.iter().all(|r| r.len() == ranges[0].len()) {
        let mut u = ranges[0].clone();
        for r in &ranges[1..] {
            for d in 0..u.len() {
                u[d][0] = u[d][0].min(r[d][0]);
                u[d][1] = u[d][1].max(r[d][1]);
            }
        }
        let l: Vec<Expr> = u.iter().map(|p| Expr::list(vec![Expr::Real(p[0]), Expr::Real(p[1])])).collect();
        opts.push(Expr::call("Rule", vec![Expr::sym("PlotRange"), Expr::list(l)]));
    }
    if !given("PlotLegends") && !legends.is_empty() {
        opts.push(Expr::call("Rule", vec![Expr::sym("PlotLegends"), Expr::list(legends)]));
    }
    let first = gs[0].args();
    for r in &first[1.min(first.len())..] {
        if is_option(r) {
            let n = &r.args()[0];
            if !opts.iter().any(|x| x.args()[0] == *n) {
                opts.push(r.clone());
            }
        }
    }
    let mut args = vec![Expr::list(prims)];
    args.extend(opts);
    Ok(Some(Expr::new(head, args)))
}
