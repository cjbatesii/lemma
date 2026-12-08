//! ContourPlot and DensityPlot.
//!
//! The function is sampled on a grid split into triangles. Filled contour
//! bands are exact for the piecewise-linear interpolant: each triangle is
//! clipped to each band. Contour lines come from the same triangles
//! (marching triangles) and are joined into polylines.

use super::build::{opt, options};
use super::color;
use super::compile::Fun;
use super::layout2d::ticks;
use super::plot::{c, curve_style, graphics_options, iterator, pt, real, rule, split_args};
use crate::eval::{Kernel, R};
use crate::expr::Expr;
use std::collections::HashMap;

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> R<Option<Expr>> {
    let (pos, user) = split_args(e.args());
    if pos.len() != 3 {
        return Ok(None);
    }
    let o = options(&user);
    let (x, a, b) = match iterator(k, name, &pos[1])? {
        Some(v) => v,
        None => return Ok(None),
    };
    let (y, cc, d) = match iterator(k, name, &pos[2])? {
        Some(v) => v,
        None => return Ok(None),
    };
    let vars = [x.as_str(), y.as_str()];
    let body = if pos[0].has_head("Evaluate") && pos[0].args().len() == 1 { k.eval(&pos[0].args()[0])? } else { pos[0].clone() };
    let implicit = body.has_head("Equal") || (body.is_list() && !body.args().is_empty() && body.args().iter().all(|q| q.has_head("Equal")));
    let default_n = if implicit { 100 } else if name == "DensityPlot" { 70 } else { 60 };
    let n = match opt(&o, "PlotPoints") {
        Some(v) => k.eval(v)?.as_i64().map(|n| (n as usize).clamp(5, 400)).unwrap_or(default_n),
        None => default_n,
    };
    let grid = Grid { a, b, c: cc, d, n };
    let defaults = vec![
        rule("Frame", Expr::tru()),
        rule("AspectRatio", real(1.0)),
        rule("PlotRange", Expr::list(vec![pt([a, b]), pt([cc, d])])),
        rule("PlotRangePadding", Expr::sym("None")),
    ];
    let prims = if implicit {
        let eqs: Vec<Expr> = if body.is_list() { body.args().to_vec() } else { vec![body.clone()] };
        let mut groups = Vec::new();
        for (i, eq) in eqs.iter().enumerate() {
            if eq.args().len() != 2 {
                continue;
            }
            let diff = c("Plus", vec![eq.args()[0].clone(), c("Times", vec![Expr::int(-1), eq.args()[1].clone()])]);
            let f = Fun::new(k, &diff, &vars)?;
            let vals = grid.sample(k, &f)?;
            let lines = contour_lines(&grid, &vals, &[0.0]);
            let mut g = vec![curve_style(&o, i, vec![c("AbsoluteThickness", vec![real(1.6)])])];
            for l in lines {
                g.push(c("Line", vec![Expr::list(l.1.iter().map(|p| pt(*p)).collect())]));
            }
            groups.push(Expr::list(g));
        }
        groups
    } else {
        let f = Fun::new(k, &body, &vars)?;
        let vals = grid.sample(k, &f)?;
        let fin: Vec<f64> = vals.iter().cloned().filter(|v| v.is_finite()).collect();
        if fin.is_empty() {
            vec![]
        } else {
            let lo = fin.iter().cloned().fold(f64::INFINITY, f64::min);
            let hi = fin.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            let cf = opt(&o, "ColorFunction").cloned();
            if name == "DensityPlot" {
                density(k, &grid, &vals, lo, hi, cf.as_ref())?
            } else {
                filled(k, &grid, &vals, lo, hi, &o, cf.as_ref())?
            }
        }
    };
    let mut args = vec![Expr::list(prims)];
    args.extend(graphics_options(&user, defaults));
    Ok(Some(c("Graphics", args)))
}

pub(crate) struct Grid {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub n: usize,
}

impl Grid {
    pub fn xy(&self, i: usize, j: usize) -> [f64; 2] {
        let n = (self.n - 1) as f64;
        [self.a + (self.b - self.a) * i as f64 / n, self.c + (self.d - self.c) * j as f64 / n]
    }
    pub fn id(&self, i: usize, j: usize) -> usize {
        j * self.n + i
    }
    pub fn sample(&self, k: &mut Kernel, f: &Fun) -> R<Vec<f64>> {
        let mut v = Vec::with_capacity(self.n * self.n);
        for j in 0..self.n {
            k.check_abort()?;
            for i in 0..self.n {
                let p = self.xy(i, j);
                v.push(f.eval(k, &p)?);
            }
        }
        Ok(v)
    }
    /// Triangles of the grid (vertex ids), two per cell, split along the
    /// diagonal that better follows the data.
    pub fn triangles(&self, vals: &[f64]) -> Vec<[usize; 3]> {
        let mut t = Vec::with_capacity(2 * (self.n - 1) * (self.n - 1));
        for j in 0..self.n - 1 {
            for i in 0..self.n - 1 {
                let (p00, p10, p01, p11) = (self.id(i, j), self.id(i + 1, j), self.id(i, j + 1), self.id(i + 1, j + 1));
                let d1 = (vals[p00] - vals[p11]).abs();
                let d2 = (vals[p10] - vals[p01]).abs();
                if d1.is_nan() || d2.is_nan() || d1 <= d2 {
                    t.push([p00, p10, p11]);
                    t.push([p00, p11, p01]);
                } else {
                    t.push([p00, p10, p01]);
                    t.push([p10, p11, p01]);
                }
            }
        }
        t
    }
    pub fn pos(&self, id: usize) -> [f64; 2] {
        self.xy(id % self.n, id / self.n)
    }
}

/// Contour levels: nice numbers inside the range, or as given.
fn levels(k: &mut Kernel, o: &[(String, Expr)], lo: f64, hi: f64) -> R<Vec<f64>> {
    if hi.is_nan() || lo.is_nan() || hi <= lo {
        return Ok(vec![]);
    }
    if let Some(v) = opt(o, "Contours") {
        let v = k.eval(v)?;
        if let Some(n) = v.as_i64() {
            let n = n.clamp(0, 200) as usize;
            return Ok((1..=n).map(|i| lo + (hi - lo) * i as f64 / (n + 1) as f64).collect());
        }
        if v.is_list() {
            let mut out = Vec::new();
            for x in v.args() {
                if let Some(f) = crate::builtins::arith::nvalue(k, x)? {
                    out.push(f);
                }
            }
            out.sort_by(|a, b| a.total_cmp(b));
            return Ok(out);
        }
    }
    let t = ticks(lo, hi, 9.0);
    Ok(t.major.into_iter().filter(|&l| l > lo && l < hi).collect())
}

fn color_at(k: &mut Kernel, cf: Option<&Expr>, t: f64) -> R<[f32; 4]> {
    match cf {
        Some(Expr::Str(s)) if color::has_gradient(s) => Ok(color::gradient(s, t)),
        Some(f) if !f.is_sym("Automatic") => {
            let r = k.eval_quiet(&Expr::new(f.clone(), vec![real(t)]))?;
            Ok(color::parse(&r).unwrap_or(color::gradient("Lemma", t)))
        }
        _ => Ok(color::gradient("Lemma", t)),
    }
}

fn clip_band(poly: &[([f64; 2], f64)], level: f64, keep_above: bool) -> Vec<([f64; 2], f64)> {
    let mut out = Vec::new();
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let ka = if keep_above { a.1 >= level } else { a.1 <= level };
        let kb = if keep_above { b.1 >= level } else { b.1 <= level };
        if ka {
            out.push(a);
        }
        if ka != kb {
            let t = (level - a.1) / (b.1 - a.1);
            out.push(([a.0[0] + (b.0[0] - a.0[0]) * t, a.0[1] + (b.0[1] - a.0[1]) * t], level));
        }
    }
    out
}

fn filled(k: &mut Kernel, g: &Grid, vals: &[f64], lo: f64, hi: f64, o: &[(String, Expr)], cf: Option<&Expr>) -> R<Vec<Expr>> {
    let lv = levels(k, o, lo, hi)?;
    let shading = !opt(o, "ContourShading").is_some_and(|v| v.is_sym("None") || v.is_false());
    let tris = g.triangles(vals);
    let mut prims = Vec::new();
    if shading {
        let nb = lv.len() + 1;
        // per band: its points and triangles
        type Band = (Vec<[f64; 2]>, Vec<[usize; 3]>);
        let mut bands: Vec<Band> = vec![(Vec::new(), Vec::new()); nb];
        // vertices shared by neighbouring triangles are stored once
        let mut seen: Vec<HashMap<(i64, i64), usize>> = vec![HashMap::new(); nb];
        let qx = 1e9 / (g.b - g.a).abs().max(1e-300);
        let qy = 1e9 / (g.d - g.c).abs().max(1e-300);
        for t in &tris {
            let v = [vals[t[0]], vals[t[1]], vals[t[2]]];
            if v.iter().any(|x| !x.is_finite()) {
                continue;
            }
            let tri: Vec<([f64; 2], f64)> = (0..3).map(|i| (g.pos(t[i]), v[i])).collect();
            let tmin = v[0].min(v[1]).min(v[2]);
            let tmax = v[0].max(v[1]).max(v[2]);
            for bi in 0..nb {
                let l0 = if bi == 0 { f64::NEG_INFINITY } else { lv[bi - 1] };
                let l1 = if bi == nb - 1 { f64::INFINITY } else { lv[bi] };
                if tmax < l0 || tmin > l1 {
                    continue;
                }
                let mut p = tri.clone();
                if l0.is_finite() && tmin < l0 {
                    p = clip_band(&p, l0, true);
                }
                if l1.is_finite() && tmax > l1 {
                    p = clip_band(&p, l1, false);
                }
                if p.len() < 3 {
                    continue;
                }
                let (pts, ts) = &mut bands[bi];
                let ids: Vec<usize> = p
                    .iter()
                    .map(|q| {
                        let key = (((q.0[0] - g.a) * qx).round() as i64, ((q.0[1] - g.c) * qy).round() as i64);
                        *seen[bi].entry(key).or_insert_with(|| {
                            pts.push(q.0);
                            pts.len() - 1
                        })
                    })
                    .collect();
                for i in 1..ids.len() - 1 {
                    if ids[0] != ids[i] && ids[i] != ids[i + 1] && ids[0] != ids[i + 1] {
                        ts.push([ids[0], ids[i], ids[i + 1]]);
                    }
                }
            }
        }
        for (bi, (pts, ts)) in bands.into_iter().enumerate() {
            if ts.is_empty() {
                continue;
            }
            let col = color_at(k, cf, (bi as f64 + 0.5) / nb as f64)?;
            prims.push(Expr::list(vec![
                c("Directive", vec![color::to_expr(col), c("EdgeForm", vec![])]),
                gc(&pts, &ts),
            ]));
        }
    }
    let style = match opt(o, "ContourStyle") {
        Some(s) => s.clone(),
        None => c("Directive", vec![c("GrayLevel", vec![real(0.0), real(0.45)]), c("AbsoluteThickness", vec![real(0.8)])]),
    };
    if !style.is_sym("None") {
        let mut g2 = vec![style];
        for (_, l) in contour_lines(g, vals, &lv) {
            g2.push(c("Line", vec![Expr::list(l.iter().map(|p| pt(*p)).collect())]));
        }
        prims.push(Expr::list(g2));
    }
    Ok(prims)
}

fn gc(pts: &[[f64; 2]], tris: &[[usize; 3]]) -> Expr {
    let pe: Vec<Expr> = pts.iter().map(|p| pt(*p)).collect();
    let te: Vec<Expr> = tris.iter().map(|t| Expr::list(t.iter().map(|&i| Expr::int(i as i64 + 1)).collect())).collect();
    c("GraphicsComplex", vec![Expr::list(pe), c("Polygon", vec![Expr::list(te)])])
}

/// Marching triangles; segments sharing an edge crossing are joined.
pub(crate) fn contour_lines(g: &Grid, vals: &[f64], levels: &[f64]) -> Vec<(usize, Vec<[f64; 2]>)> {
    let tris = g.triangles(vals);
    let mut out = Vec::new();
    for (li, &lv) in levels.iter().enumerate() {
        type Key = (usize, usize);
        let mut segs: Vec<(Key, Key)> = Vec::new();
        let mut at: HashMap<Key, [f64; 2]> = HashMap::new();
        for t in &tris {
            let v = [vals[t[0]] - lv, vals[t[1]] - lv, vals[t[2]] - lv];
            if v.iter().any(|x| !x.is_finite()) {
                continue;
            }
            let mut cross: Vec<Key> = Vec::new();
            for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                let (a, b) = (v[i], v[j]);
                if (a < 0.0) != (b < 0.0) {
                    let key = (t[i].min(t[j]), t[i].max(t[j]));
                    at.entry(key).or_insert_with(|| {
                        let (pa, pb) = (g.pos(t[i]), g.pos(t[j]));
                        let s = a / (a - b);
                        [pa[0] + (pb[0] - pa[0]) * s, pa[1] + (pb[1] - pa[1]) * s]
                    });
                    cross.push(key);
                }
            }
            if cross.len() == 2 {
                segs.push((cross[0], cross[1]));
            }
        }
        // join segments into polylines
        let mut adj: HashMap<Key, Vec<usize>> = HashMap::new();
        for (i, s) in segs.iter().enumerate() {
            adj.entry(s.0).or_default().push(i);
            adj.entry(s.1).or_default().push(i);
        }
        let mut used = vec![false; segs.len()];
        // start from ends (keys with one segment) first, then loops
        let mut starts: Vec<usize> = (0..segs.len()).filter(|&i| adj[&segs[i].0].len() == 1 || adj[&segs[i].1].len() == 1).collect();
        starts.extend(0..segs.len());
        for s0 in starts {
            if used[s0] {
                continue;
            }
            used[s0] = true;
            let (mut a, mut b) = segs[s0];
            if adj[&b].len() == 1 && adj[&a].len() != 1 {
                std::mem::swap(&mut a, &mut b);
            }
            let mut chain = vec![a, b];
            let mut cur = b;
            loop {
                let next = adj[&cur].iter().copied().find(|&i| !used[i]);
                match next {
                    Some(i) => {
                        used[i] = true;
                        let (p, q) = segs[i];
                        cur = if p == cur { q } else { p };
                        chain.push(cur);
                    }
                    None => break,
                }
            }
            out.push((li, chain.iter().map(|key| at[key]).collect()));
        }
    }
    out
}

fn density(k: &mut Kernel, g: &Grid, vals: &[f64], lo: f64, hi: f64, cf: Option<&Expr>) -> R<Vec<Expr>> {
    let tris: Vec<[usize; 3]> = g.triangles(vals).into_iter().filter(|t| t.iter().all(|&i| vals[i].is_finite())).collect();
    let pts: Vec<[f64; 2]> = (0..g.n * g.n).map(|i| g.pos(i)).collect();
    let span = if hi > lo { hi - lo } else { 1.0 };
    let mut cols = Vec::with_capacity(vals.len());
    for v in vals {
        let t = if v.is_finite() { (v - lo) / span } else { 0.0 };
        cols.push(color::to_expr(color_at(k, cf, t)?));
    }
    let pe: Vec<Expr> = pts.iter().map(|p| pt(*p)).collect();
    let te: Vec<Expr> = tris.iter().map(|t| Expr::list(t.iter().map(|&i| Expr::int(i as i64 + 1)).collect())).collect();
    Ok(vec![Expr::list(vec![
        c("EdgeForm", vec![]),
        c("GraphicsComplex", vec![Expr::list(pe), c("Polygon", vec![Expr::list(te)]), rule("VertexColors", Expr::list(cols))]),
    ])])
}
