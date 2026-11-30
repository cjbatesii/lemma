//! Plot3D and ParametricPlot3D: surfaces on a grid with mesh lines.

use super::build::{opt, options};
use super::color;
use super::compile::Fun;
use super::plot::{c, functions, graphics_options, iterator, real, rule, split_args};
use crate::eval::{Kernel, R};
use crate::expr::Expr;

fn p3(p: [f64; 3]) -> Expr {
    Expr::list(vec![real(p[0]), real(p[1]), real(p[2])])
}

fn surface_color(i: usize) -> [f32; 4] {
    color::mix(color::palette(i), [1.0, 1.0, 1.0, 1.0], 0.3)
}

/// Grid lines that carry mesh lines: m evenly spread interior lines.
fn mesh_indices(n: usize, m: usize) -> Vec<usize> {
    let mut v: Vec<usize> = (1..=m).map(|k| ((k as f64) * (n - 1) as f64 / (m + 1) as f64).round() as usize).collect();
    v.dedup();
    v.retain(|&i| i > 0 && i < n - 1);
    v
}

fn mesh_count(k: &mut Kernel, o: &[(String, Expr)]) -> R<usize> {
    Ok(match opt(o, "Mesh") {
        None => 15,
        Some(v) => {
            let v = k.eval(v)?;
            if v.is_sym("None") || v.is_false() {
                0
            } else if let Some(n) = v.as_i64() {
                n.clamp(0, 100) as usize
            } else {
                15
            }
        }
    })
}

fn quantile(v: &[f64], q: f64) -> f64 {
    let x = q * (v.len() - 1) as f64;
    let i = x.floor() as usize;
    if i + 1 < v.len() {
        v[i] + (v[i + 1] - v[i]) * (x - i as f64)
    } else {
        v[i]
    }
}

/// A grid surface: vertices (row-major n×n), validity, and the primitives.
struct Surface {
    pts: Vec<[f64; 3]>,
    ok: Vec<bool>,
    n: usize,
}

impl Surface {
    fn prims(&self, style: Expr, mesh: usize, mesh_style: &Expr, vcols: Option<Vec<Expr>>) -> Expr {
        let n = self.n;
        let id = |i: usize, j: usize| j * n + i;
        let mut tris = Vec::new();
        for j in 0..n - 1 {
            for i in 0..n - 1 {
                let (a, b, cc, d) = (id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1));
                if self.ok[a] && self.ok[b] && self.ok[cc] {
                    tris.push([a, b, cc]);
                }
                if self.ok[a] && self.ok[cc] && self.ok[d] {
                    tris.push([a, cc, d]);
                }
            }
        }
        let ie = |v: usize| Expr::int(v as i64 + 1);
        let poly = c("Polygon", vec![Expr::list(tris.iter().map(|t| Expr::list(t.iter().map(|&v| ie(v)).collect())).collect())]);
        let mut lines = Vec::new();
        if mesh > 0 {
            let push_runs = |ids: Vec<usize>, lines: &mut Vec<Expr>| {
                let mut run: Vec<Expr> = Vec::new();
                for v in ids {
                    if self.ok[v] {
                        run.push(ie(v));
                    } else {
                        if run.len() >= 2 {
                            lines.push(Expr::list(std::mem::take(&mut run)));
                        }
                        run.clear();
                    }
                }
                if run.len() >= 2 {
                    lines.push(Expr::list(run));
                }
            };
            for i in mesh_indices(n, mesh) {
                push_runs((0..n).map(|j| id(i, j)).collect(), &mut lines);
                push_runs((0..n).map(|j| id(j, i)).collect(), &mut lines);
            }
        }
        let mut body = vec![Expr::list(vec![style, c("EdgeForm", vec![]), poly])];
        if !lines.is_empty() {
            body.push(Expr::list(vec![mesh_style.clone(), c("Line", vec![Expr::list(lines)])]));
        }
        let pts = Expr::list(self.pts.iter().map(|p| p3(*p)).collect());
        let mut args = vec![pts, Expr::list(body)];
        if let Some(vc) = vcols {
            args.push(rule("VertexColors", Expr::list(vc)));
        }
        c("GraphicsComplex", args)
    }
}

fn color_fn(k: &mut Kernel, cf: Option<&Expr>, p: [f64; 3], t: f64) -> R<Option<Expr>> {
    match cf {
        None => Ok(None),
        Some(f) if f.is_sym("Automatic") || f.is_sym("None") => Ok(None),
        Some(Expr::Str(s)) => Ok(Some(color::to_expr(color::gradient(s, t)))),
        Some(f) => {
            // a function of x, y, z (scaled to 0..1)
            let r = k.eval_quiet(&Expr::new(f.clone(), vec![real(p[0]), real(p[1]), real(p[2])]))?;
            Ok(Some(color::parse(&r).map(color::to_expr).unwrap_or_else(|| color::to_expr(color::gradient("Lemma", t)))))
        }
    }
}

fn vertex_colors(k: &mut Kernel, cf: Option<&Expr>, s: &Surface, range: [[f64; 2]; 3]) -> R<Option<Vec<Expr>>> {
    if cf.map_or(true, |f| f.is_sym("Automatic") || f.is_sym("None")) {
        return Ok(None);
    }
    let mut out = Vec::with_capacity(s.pts.len());
    for p in &s.pts {
        let sc = |d: usize| (p[d] - range[d][0]) / (range[d][1] - range[d][0]).max(1e-300);
        let t = sc(2);
        match color_fn(k, cf, [sc(0), sc(1), sc(2)], t)? {
            Some(cx) => out.push(cx),
            None => return Ok(None),
        }
    }
    Ok(Some(out))
}

fn int_opt(k: &mut Kernel, o: &[(String, Expr)], name: &str, default: usize) -> R<usize> {
    Ok(match opt(o, name) {
        Some(v) => k.eval(v)?.as_i64().map(|n| (n as usize).clamp(4, 300)).unwrap_or(default),
        None => default,
    })
}

fn style_for(o: &[(String, Expr)], i: usize) -> Expr {
    let base = color::to_expr(surface_color(i));
    match opt(o, "PlotStyle") {
        Some(ps) if ps.is_list() && !ps.args().is_empty() => c("Directive", vec![base, ps.args()[i % ps.args().len()].clone()]),
        Some(ps) if !ps.is_sym("Automatic") => c("Directive", vec![base, ps.clone()]),
        _ => c("Directive", vec![base]),
    }
}

fn mesh_style(o: &[(String, Expr)]) -> Expr {
    match opt(o, "MeshStyle") {
        Some(s) => c("Directive", vec![c("GrayLevel", vec![real(0.15)]), c("Opacity", vec![real(0.4)]), s.clone()]),
        None => c("Directive", vec![c("GrayLevel", vec![real(0.15)]), c("Opacity", vec![real(0.35)]), c("AbsoluteThickness", vec![real(0.7)])]),
    }
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> R<Option<Expr>> {
    match name {
        "Plot3D" => plot3d(k, e),
        "ParametricPlot3D" => parametric3d(k, e),
        _ => Ok(None),
    }
}

fn z_range(k: &mut Kernel, o: &[(String, Expr)], zs: &[f64]) -> R<Option<[f64; 2]>> {
    let mut v: Vec<f64> = zs.iter().cloned().filter(|z| z.is_finite()).collect();
    if v.is_empty() {
        return Ok(None);
    }
    if let Some(pr) = opt(o, "PlotRange") {
        let pr = k.eval(pr)?;
        if let Some(s) = crate::builtins::arith::nvalue(k, &pr)? {
            if s > 0.0 {
                return Ok(Some([-s, s]));
            }
        }
        let pair = |k: &mut Kernel, e: &Expr| -> R<Option<[f64; 2]>> {
            if e.is_list() && e.args().len() == 2 {
                if let (Some(a), Some(b)) = (crate::builtins::arith::nvalue(k, &e.args()[0])?, crate::builtins::arith::nvalue(k, &e.args()[1])?) {
                    if a < b {
                        return Ok(Some([a, b]));
                    }
                }
            }
            Ok(None)
        };
        if pr.is_list() && pr.args().len() == 3 {
            if let Some(r) = pair(k, &pr.args()[2])? {
                return Ok(Some(r));
            }
        } else if let Some(r) = pair(k, &pr)? {
            return Ok(Some(r));
        }
        if pr.is_sym("All") || pr.is_sym("Full") {
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            return Ok(Some([v[0], v[v.len() - 1]]));
        }
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let (lo, hi) = (v[0], v[v.len() - 1]);
    let (q0, q1) = (quantile(&v, 0.02), quantile(&v, 0.98));
    let span = q1 - q0;
    if span > 0.0 && hi - lo > 2.5 * span {
        // spikes (poles): keep the bulk of the surface in view
        return Ok(Some([lo.max(q0 - 0.3 * span), hi.min(q1 + 0.3 * span)]));
    }
    Ok(Some(if hi > lo { [lo, hi] } else { [lo - 1.0, lo + 1.0] }))
}

fn plot3d(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let (pos, user) = split_args(e.args());
    if pos.len() != 3 {
        return Ok(None);
    }
    let o = options(&user);
    let (x, a, b) = match iterator(k, "Plot3D", &pos[1])? {
        Some(v) => v,
        None => return Ok(None),
    };
    let (y, c0, d) = match iterator(k, "Plot3D", &pos[2])? {
        Some(v) => v,
        None => return Ok(None),
    };
    let vars = [x.as_str(), y.as_str()];
    let fs = functions(k, &pos[0], &vars, false)?;
    let n = int_opt(k, &o, "PlotPoints", 49)?;
    let mesh = mesh_count(k, &o)?;
    let mut surfaces = Vec::new();
    let mut allz = Vec::new();
    for (f, vs, _) in &fs {
        let vr: Vec<&str> = vs.iter().map(|s| s.as_str()).collect();
        let fun = Fun::new(k, f, &vr)?;
        let mut pts = Vec::with_capacity(n * n);
        let mut ok = Vec::with_capacity(n * n);
        for j in 0..n {
            k.check_abort()?;
            for i in 0..n {
                let px = a + (b - a) * i as f64 / (n - 1) as f64;
                let py = c0 + (d - c0) * j as f64 / (n - 1) as f64;
                let z = fun.eval(k, &[px, py])?;
                ok.push(z.is_finite());
                pts.push([px, py, if z.is_finite() { z } else { 0.0 }]);
                if z.is_finite() {
                    allz.push(z);
                }
            }
        }
        surfaces.push(Surface { pts, ok, n });
    }
    let zr = z_range(k, &o, &allz)?.unwrap_or([0.0, 1.0]);
    // clip to the range: the cut parts become flat caps
    for s in surfaces.iter_mut() {
        for p in s.pts.iter_mut() {
            p[2] = p[2].clamp(zr[0], zr[1]);
        }
    }
    let ms = mesh_style(&o);
    let cf = opt(&o, "ColorFunction").cloned();
    let range = [[a, b], [c0, d], zr];
    let pad = (zr[1] - zr[0]) * 0.03;
    let zshow = [zr[0] - pad, zr[1] + pad];
    let mut prims = Vec::new();
    for (i, s) in surfaces.iter().enumerate() {
        let vc = vertex_colors(k, cf.as_ref(), s, range)?;
        let style = if vc.is_some() { c("Directive", vec![c("GrayLevel", vec![real(1.0)])]) } else { style_for(&o, i) };
        prims.push(s.prims(style, mesh, &ms, vc));
    }
    let defaults = vec![
        rule("BoxRatios", Expr::list(vec![real(1.0), real(1.0), real(0.4)])),
        rule("Axes", Expr::tru()),
        rule("PlotRange", Expr::list(vec![Expr::list(vec![real(a), real(b)]), Expr::list(vec![real(c0), real(d)]), Expr::list(vec![real(zshow[0]), real(zshow[1])])])),
    ];
    let mut args = vec![Expr::list(prims)];
    args.extend(graphics_options(&user, defaults));
    Ok(Some(c("Graphics3D", args)))
}

fn parametric3d(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let (pos, user) = split_args(e.args());
    if pos.len() != 2 && pos.len() != 3 {
        return Ok(None);
    }
    let o = options(&user);
    let (u, a, b) = match iterator(k, "ParametricPlot3D", &pos[1])? {
        Some(v) => v,
        None => return Ok(None),
    };
    let second = if pos.len() == 3 {
        match iterator(k, "ParametricPlot3D", &pos[2])? {
            Some(v) => Some(v),
            None => return Ok(None),
        }
    } else {
        None
    };
    let vars: Vec<&str> = match &second {
        Some((v, _, _)) => vec![u.as_str(), v.as_str()],
        None => vec![u.as_str()],
    };
    let fs = functions(k, &pos[0], &vars, true)?;
    let mut prims = Vec::new();
    for (i, (f, vs, _)) in fs.iter().enumerate() {
        if !f.is_list() || f.args().len() != 3 {
            k.message("ParametricPlot3D", "ppcom", &format!("{} is not a list of three functions.", crate::format::standard(f)));
            return Ok(None);
        }
        let vr: Vec<&str> = vs.iter().map(|s| s.as_str()).collect();
        let fx = Fun::new(k, &f.args()[0], &vr)?;
        let fy = Fun::new(k, &f.args()[1], &vr)?;
        let fz = Fun::new(k, &f.args()[2], &vr)?;
        match &second {
            None => {
                let n = int_opt(k, &o, "PlotPoints", 400)?.max(50);
                let mut line: Vec<Expr> = Vec::new();
                let mut lines = Vec::new();
                for s in 0..n {
                    k.check_abort()?;
                    let t = a + (b - a) * s as f64 / (n - 1) as f64;
                    let p = [fx.eval(k, &[t])?, fy.eval(k, &[t])?, fz.eval(k, &[t])?];
                    if p.iter().all(|v| v.is_finite()) {
                        line.push(p3(p));
                    } else if line.len() >= 2 {
                        lines.push(Expr::list(std::mem::take(&mut line)));
                    } else {
                        line.clear();
                    }
                }
                if line.len() >= 2 {
                    lines.push(Expr::list(line));
                }
                let mut style = vec![color::to_expr(color::palette(i)), c("AbsoluteThickness", vec![real(1.6)])];
                if let Some(ps) = opt(&o, "PlotStyle") {
                    style.push(ps.clone());
                }
                prims.push(Expr::list(vec![c("Directive", style), c("Line", vec![Expr::list(lines)])]));
            }
            Some((_, c0, d)) => {
                let n = int_opt(k, &o, "PlotPoints", 41)?;
                let mut pts = Vec::with_capacity(n * n);
                let mut ok = Vec::with_capacity(n * n);
                for j in 0..n {
                    k.check_abort()?;
                    for ii in 0..n {
                        let uu = a + (b - a) * ii as f64 / (n - 1) as f64;
                        let vv = c0 + (d - c0) * j as f64 / (n - 1) as f64;
                        let p = [fx.eval(k, &[uu, vv])?, fy.eval(k, &[uu, vv])?, fz.eval(k, &[uu, vv])?];
                        let good = p.iter().all(|v| v.is_finite());
                        ok.push(good);
                        pts.push(if good { p } else { [0.0; 3] });
                    }
                }
                let s = Surface { pts, ok, n };
                let mesh = mesh_count(k, &o)?;
                let mut lo = [f64::INFINITY; 3];
                let mut hi = [f64::NEG_INFINITY; 3];
                for (p, g) in s.pts.iter().zip(&s.ok) {
                    if *g {
                        for dd in 0..3 {
                            lo[dd] = lo[dd].min(p[dd]);
                            hi[dd] = hi[dd].max(p[dd]);
                        }
                    }
                }
                let range = [[lo[0], hi[0]], [lo[1], hi[1]], [lo[2], hi[2]]];
                let cf = opt(&o, "ColorFunction").cloned();
                let vc = vertex_colors(k, cf.as_ref(), &s, range)?;
                let style = if vc.is_some() { c("Directive", vec![c("GrayLevel", vec![real(1.0)])]) } else { style_for(&o, i) };
                prims.push(s.prims(style, mesh.min(n / 2), &mesh_style(&o), vc));
            }
        }
    }
    let mut defaults = vec![rule("Axes", Expr::tru())];
    if let Some(pr) = opt(&o, "PlotRange") {
        defaults.push(rule("PlotRange", pr.clone()));
    }
    let mut args = vec![Expr::list(prims)];
    args.extend(graphics_options(&user, defaults));
    Ok(Some(c("Graphics3D", args)))
}
