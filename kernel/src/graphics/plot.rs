//! Plot, ParametricPlot, PolarPlot, ListPlot, ListLinePlot.
//!
//! Curves are sampled adaptively: an even start (slightly jittered so that
//! special points like 0 are not hit exactly), then intervals are split
//! where the curve bends, where it meets a gap, or where it jumps. Jumps that
//! survive bisection are discontinuities and the line is broken there.

use super::build::{is_option, label_text, opt, options};
use super::color;
use super::compile::Fun;
use crate::eval::{Kernel, R};
use crate::expr::Expr;

pub(crate) fn c(h: &str, a: Vec<Expr>) -> Expr {
    Expr::call(h, a)
}

pub(crate) fn rule(n: &str, v: Expr) -> Expr {
    c("Rule", vec![Expr::sym(n), v])
}

pub(crate) fn real(v: f64) -> Expr {
    Expr::Real(v)
}

pub(crate) fn pt(p: [f64; 2]) -> Expr {
    Expr::list(vec![real(p[0]), real(p[1])])
}

/// Options that belong to the plot function itself (the rest go to Graphics).
const PLOT_OPTS: &[&str] = &[
    "PlotStyle", "PlotPoints", "MaxRecursion", "Exclusions", "Filling", "FillingStyle", "PlotLegends", "Joined", "PlotMarkers",
    "Mesh", "MeshStyle", "ColorFunction", "ColorFunctionScaling", "Contours", "ContourStyle", "ContourShading", "ContourLines",
    "RegionFunction", "Evaluated", "WorkingPrecision", "DataRange", "PlotRange",
];

/// Graphics options: user's first, then the defaults not given.
pub(crate) fn graphics_options(user: &[Expr], defaults: Vec<Expr>) -> Vec<Expr> {
    let mut out: Vec<Expr> = Vec::new();
    for r in user {
        if let Some(n) = r.args()[0].sym_name() {
            if PLOT_OPTS.contains(&n) {
                continue;
            }
        }
        out.push(r.clone());
    }
    for d in defaults {
        if !out.iter().any(|r| r.args()[0] == d.args()[0]) {
            out.push(d);
        }
    }
    out
}

pub(crate) fn split_args(a: &[Expr]) -> (Vec<Expr>, Vec<Expr>) {
    let mut pos = Vec::new();
    let mut opts = Vec::new();
    for x in a {
        if is_option(x) {
            opts.push(x.clone());
        } else if x.is_list() && !x.args().is_empty() && x.args().iter().all(is_option) {
            opts.extend(x.args().iter().cloned());
        } else {
            pos.push(x.clone());
        }
    }
    (pos, opts)
}

/// {x, a, b} → (x, a, b)
pub(crate) fn iterator(k: &mut Kernel, fname: &str, e: &Expr) -> R<Option<(String, f64, f64)>> {
    let bad = |k: &mut Kernel| {
        k.message(fname, "pllim", &format!("Range specification {} is not of the form {{x, xmin, xmax}}.", crate::format::standard(e)));
    };
    if !e.is_list() || e.args().len() != 3 {
        bad(k);
        return Ok(None);
    }
    let v = match e.args()[0].sym_name() {
        Some(s) => s.to_string(),
        None => {
            bad(k);
            return Ok(None);
        }
    };
    let a = k.eval(&e.args()[1])?;
    let b = k.eval(&e.args()[2])?;
    let (a, b) = (crate::builtins::arith::nvalue(k, &a)?, crate::builtins::arith::nvalue(k, &b)?);
    match (a, b) {
        (Some(a), Some(b)) if a.is_finite() && b.is_finite() && a < b => Ok(Some((v, a, b))),
        (Some(a), Some(b)) if a.is_finite() && b.is_finite() && a > b => Ok(Some((v, b, a))),
        _ => {
            bad(k);
            Ok(None)
        }
    }
}

/// The functions to plot: a literal list is several functions; otherwise
/// the body is evaluated (with a fresh variable) and a list result also
/// counts as several. Returns (expression, its variable names, label).
pub(crate) fn functions(k: &mut Kernel, body: &Expr, vars: &[&str], inner_list: bool) -> R<Vec<(Expr, Vec<String>, String)>> {
    let mut body = body.clone();
    if body.has_head("Evaluate") && body.args().len() == 1 {
        body = k.eval(&body.args()[0])?;
    }
    let is_multi = |b: &Expr| b.is_list() && (!inner_list || b.args().iter().all(|x| x.is_list()));
    let orig: Vec<String> = vars.iter().map(|s| s.to_string()).collect();
    if is_multi(&body) {
        return Ok(body.args().iter().map(|f| (f.clone(), orig.clone(), label_text(f))).collect());
    }
    if inner_list && body.is_list() {
        return Ok(vec![(body.clone(), orig.clone(), label_text(&body))]);
    }
    // not a literal list: maybe it evaluates to one
    let fresh: Vec<String> = vars.iter().map(|v| format!("Plot${}", v)).collect();
    let renamed = crate::pattern::subst_with(&body, &|s| vars.iter().position(|v| *v == s).map(|i| Expr::sym(&fresh[i])));
    let ev = k.eval_quiet(&renamed)?;
    if is_multi(&ev) {
        let back = |e: &Expr| crate::pattern::subst_with(e, &|s| fresh.iter().position(|v| v == s).map(|i| Expr::sym(&orig[i])));
        return Ok(ev.args().iter().map(|f| (f.clone(), fresh.clone(), label_text(&back(f)))).collect());
    }
    Ok(vec![(body.clone(), orig, label_text(&body))])
}

/// Style for curve i: the palette color, then PlotStyle.
pub(crate) fn curve_style(o: &[(String, Expr)], i: usize, base: Vec<Expr>) -> Expr {
    let mut d = vec![color::to_expr(color::palette(i))];
    d.extend(base);
    if let Some(ps) = opt(o, "PlotStyle") {
        if ps.is_list() && !ps.args().is_empty() {
            // a list of styles, one per curve (cycled)
            let n = ps.args().len();
            d.push(ps.args()[i % n].clone());
        } else if !ps.is_sym("Automatic") {
            d.push(ps.clone());
        }
    }
    c("Directive", d)
}

pub(crate) fn legend_option(o: &[(String, Expr)], labels: &[String], styles: &[Expr], kind: &str) -> Option<Expr> {
    let spec = opt(o, "PlotLegends")?;
    let labels: Vec<String> = if spec.is_sym("Automatic") || spec.as_str() == Some("Expressions") {
        labels.to_vec()
    } else if spec.is_list() {
        spec.args().iter().map(label_text).collect()
    } else if spec.is_sym("None") {
        return None;
    } else {
        labels.to_vec()
    };
    let items: Vec<Expr> = labels.iter().zip(styles).map(|(l, s)| Expr::list(vec![Expr::string(l), s.clone(), Expr::string(kind)])).collect();
    Some(rule("PlotLegends", Expr::list(items)))
}

fn int_opt(k: &mut Kernel, o: &[(String, Expr)], name: &str, default: usize, lo: usize, hi: usize) -> R<usize> {
    match opt(o, name) {
        Some(v) => {
            let v = k.eval(v)?;
            Ok(v.as_i64().map(|n| (n.max(0) as usize).clamp(lo, hi)).unwrap_or(default))
        }
        None => Ok(default),
    }
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let x = q * (sorted.len() - 1) as f64;
    let i = x.floor() as usize;
    let f = x - i as f64;
    if i + 1 < sorted.len() {
        sorted[i] * (1.0 - f) + sorted[i + 1] * f
    } else {
        sorted[i]
    }
}

/// Robust spread of values: the 5%–95% range.
fn robust(vals: &[f64]) -> Option<(f64, f64)> {
    let mut v: Vec<f64> = vals.iter().cloned().filter(|x| x.is_finite()).collect();
    if v.len() < 4 {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    Some((quantile(&v, 0.05), quantile(&v, 0.95)))
}

fn jitter(i: usize) -> f64 {
    let h = ((i as f64 * 12.9898).sin() * 43758.5453).fract();
    (h - 0.5) * 0.16
}

// ---------------------------------------------------------------------------
// Adaptive sampling
// ---------------------------------------------------------------------------

/// A sampled curve: points with t, and the 2D point (NaN = no point).
pub(crate) struct Curve {
    pub pts: Vec<(f64, [f64; 2])>,
    pub uniform: Vec<[f64; 2]>,
    /// jumps or blow-ups were found (use a robust range)
    pub spiky: bool,
}

fn valid(p: &[f64; 2]) -> bool {
    p[0].is_finite() && p[1].is_finite()
}

pub(crate) fn sample<F>(k: &mut Kernel, f: &mut F, a: f64, b: f64, n: usize, maxrec: usize, jumps: bool) -> R<Curve>
where
    F: FnMut(&mut Kernel, f64) -> R<[f64; 2]>,
{
    let n = n.max(3);
    let mut pts: Vec<(f64, [f64; 2])> = Vec::with_capacity(n * 4);
    for i in 0..n {
        let mut t = a + (b - a) * i as f64 / (n - 1) as f64;
        if i > 0 && i + 1 < n {
            t += (b - a) / (n - 1) as f64 * jitter(i);
        }
        pts.push((t, f(k, t)?));
    }
    let uniform: Vec<[f64; 2]> = pts.iter().map(|p| p.1).collect();
    // scales for measuring bends
    let scale = |d: usize, v: &[[f64; 2]]| -> f64 {
        let vals: Vec<f64> = v.iter().map(|p| p[d]).collect();
        match robust(&vals) {
            Some((lo, hi)) if hi > lo => hi - lo,
            _ => {
                let fin: Vec<f64> = vals.into_iter().filter(|x| x.is_finite()).collect();
                let lo = fin.iter().cloned().fold(f64::INFINITY, f64::min);
                let hi = fin.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                if hi > lo {
                    hi - lo
                } else {
                    1.0
                }
            }
        }
    };
    let sx = scale(0, &uniform);
    let sy = scale(1, &uniform);
    let norm = |p: [f64; 2]| [p[0] / sx, p[1] / sy];
    let min_dt = (b - a) / ((n - 1) as f64 * (1u64 << maxrec.min(20)) as f64);
    let mut spiky = false;

    for _pass in 0..maxrec {
        k.check_abort()?;
        let m = pts.len();
        let mut split = vec![false; m.saturating_sub(1)];
        let bend = |i: usize, pts: &[(f64, [f64; 2])]| -> bool {
            if i == 0 || i + 1 >= pts.len() {
                return false;
            }
            let (p0, p1, p2) = (pts[i - 1].1, pts[i].1, pts[i + 1].1);
            if !(valid(&p0) && valid(&p1) && valid(&p2)) {
                return false;
            }
            let (a, b, c) = (norm(p0), norm(p1), norm(p2));
            let u = [b[0] - a[0], b[1] - a[1]];
            let v = [c[0] - b[0], c[1] - b[1]];
            let (lu, lv) = ((u[0] * u[0] + u[1] * u[1]).sqrt(), (v[0] * v[0] + v[1] * v[1]).sqrt());
            if lu < 1e-12 || lv < 1e-12 {
                return false;
            }
            let cos = (u[0] * v[0] + u[1] * v[1]) / (lu * lv);
            // small segments may bend more before it shows
            let tol = if lu.max(lv) < 0.01 { 0.94 } else { 0.992 };
            cos < tol
        };
        for i in 0..m - 1 {
            let (t0, p0) = pts[i];
            let (t1, p1) = pts[i + 1];
            if t1 - t0 <= min_dt * 1.01 {
                continue;
            }
            let (v0, v1) = (valid(&p0), valid(&p1));
            if v0 != v1 {
                split[i] = true;
            } else if v0 && v1 {
                let (q0, q1) = (norm(p0), norm(p1));
                if (q1[1] - q0[1]).abs() > 0.15 || (q1[0] - q0[0]).abs() > 0.15 {
                    split[i] = true;
                }
            }
        }
        for i in 1..m.saturating_sub(1) {
            if bend(i, &pts) {
                if pts[i].0 - pts[i - 1].0 > min_dt * 1.01 {
                    split[i - 1] = true;
                }
                if pts[i + 1].0 - pts[i].0 > min_dt * 1.01 {
                    split[i] = true;
                }
            }
        }
        if !split.iter().any(|&s| s) {
            break;
        }
        let mut next = Vec::with_capacity(m * 2);
        for i in 0..m {
            next.push(pts[i]);
            if i + 1 < m && split[i] {
                let t = (pts[i].0 + pts[i + 1].0) / 2.0;
                next.push((t, f(k, t)?));
            }
        }
        pts = next;
        if pts.len() > 20000 {
            break;
        }
    }

    // gaps next to large values mean the curve blows up there
    for i in 0..pts.len().saturating_sub(1) {
        if valid(&pts[i].1) != valid(&pts[i + 1].1) {
            spiky = true;
        }
    }

    if jumps {
        let mut out: Vec<(f64, [f64; 2])> = Vec::with_capacity(pts.len() + 16);
        let mut checked = 0;
        for i in 0..pts.len() {
            out.push(pts[i]);
            if i + 1 == pts.len() || checked > 200 {
                continue;
            }
            let ((mut tl, mut pl), (mut tr, mut pr)) = (pts[i], pts[i + 1]);
            if !(valid(&pl) && valid(&pr)) || ((pr[1] - pl[1]) / sy).abs() < 0.08 {
                continue;
            }
            checked += 1;
            let mut gap = false;
            for _ in 0..60 {
                let tm = (tl + tr) / 2.0;
                if tm <= tl || tm >= tr {
                    break;
                }
                let pm = f(k, tm)?;
                if !valid(&pm) {
                    gap = true;
                    break;
                }
                if (pm[1] - pl[1]).abs() >= (pr[1] - pm[1]).abs() {
                    tr = tm;
                    pr = pm;
                } else {
                    tl = tm;
                    pl = pm;
                }
                if ((pr[1] - pl[1]) / sy).abs() < 0.01 {
                    break;
                }
            }
            if gap || ((pr[1] - pl[1]) / sy).abs() >= 0.01 {
                spiky = true;
                out.push((tl, pl));
                out.push(((tl + tr) / 2.0, [f64::NAN, f64::NAN]));
                out.push((tr, pr));
            }
        }
        pts = out;
    }
    Ok(Curve { pts, uniform, spiky })
}

/// Pieces of a curve between gaps.
pub(crate) fn pieces(c: &Curve) -> Vec<Vec<[f64; 2]>> {
    let mut out = Vec::new();
    let mut cur: Vec<[f64; 2]> = Vec::new();
    for (_, p) in &c.pts {
        if valid(p) {
            cur.push(*p);
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The y range to show: all of the curve, unless it has spikes, in which
/// case the bulk of the evenly spaced samples decides.
pub(crate) fn auto_range(curves: &[Curve], dim: usize, all: bool) -> Option<[f64; 2]> {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    let mut res: Option<[f64; 2]> = None;
    for c in curves {
        let mut flo = f64::INFINITY;
        let mut fhi = f64::NEG_INFINITY;
        for (_, p) in &c.pts {
            if valid(p) {
                flo = flo.min(p[dim]);
                fhi = fhi.max(p[dim]);
            }
        }
        if !flo.is_finite() {
            continue;
        }
        let (mut clo, mut chi) = (flo, fhi);
        if c.spiky && !all {
            let vals: Vec<f64> = c.uniform.iter().filter(|p| valid(p)).map(|p| p[dim]).collect();
            if let Some((q0, q1)) = robust(&vals) {
                let span = (q1 - q0).max(1e-12 * q0.abs().max(q1.abs())).max(1e-300);
                let (r0, r1) = (q0 - 0.35 * span, q1 + 0.35 * span);
                if fhi - flo > 1.6 * (r1 - r0) {
                    clo = flo.max(r0);
                    chi = fhi.min(r1);
                }
            }
        }
        lo = lo.min(clo);
        hi = hi.max(chi);
        res = Some([lo, hi]);
    }
    res
}

/// The x range, the y range, and whether PlotRange -> All was given.
type Ranges = (Option<[f64; 2]>, Option<[f64; 2]>, bool);

fn y_range_option(k: &mut Kernel, o: &[(String, Expr)]) -> R<Ranges> {
    // returns (explicit x, explicit y, All)
    let v = match opt(o, "PlotRange") {
        Some(v) => k.eval(v)?,
        None => return Ok((None, None, false)),
    };
    if v.is_sym("All") || v.is_sym("Full") {
        return Ok((None, None, true));
    }
    let pair = |k: &mut Kernel, e: &Expr| -> R<Option<[f64; 2]>> {
        if e.is_list() && e.args().len() == 2 {
            let a = crate::builtins::arith::nvalue(k, &e.args()[0])?;
            let b = crate::builtins::arith::nvalue(k, &e.args()[1])?;
            if let (Some(a), Some(b)) = (a, b) {
                if a < b && a.is_finite() && b.is_finite() {
                    return Ok(Some([a, b]));
                }
            }
        }
        Ok(None)
    };
    if let Some(s) = crate::builtins::arith::nvalue(k, &v)? {
        if s > 0.0 && s.is_finite() {
            return Ok((None, Some([-s, s]), false));
        }
    }
    if v.is_list() && v.args().len() == 2 && (v.args()[0].is_list() || v.args()[1].is_list() || v.args()[0].is_sym("All") || v.args()[0].is_sym("Automatic")) && !(v.args()[0].is_number() || v.args()[1].is_number()) {
        let x = pair(k, &v.args()[0])?;
        let y = pair(k, &v.args()[1])?;
        let all = v.args()[1].is_sym("All");
        return Ok((x, y, all));
    }
    Ok((None, pair(k, &v)?, false))
}

fn range_expr(r: [[f64; 2]; 2]) -> Expr {
    Expr::list(vec![pt(r[0]), pt(r[1])])
}

// ---------------------------------------------------------------------------
// Filling
// ---------------------------------------------------------------------------

#[derive(Clone)]
enum FillTo {
    Value(f64),
    Bottom,
    Top,
    Curve(usize),
}

fn fill_spec(k: &mut Kernel, o: &[(String, Expr)], ncurves: usize) -> R<Vec<Option<FillTo>>> {
    let mut out = vec![None; ncurves];
    let v = match opt(o, "Filling") {
        Some(v) => k.eval(v)?,
        None => return Ok(out),
    };
    let one = |k: &mut Kernel, e: &Expr| -> R<Option<FillTo>> {
        Ok(match e.sym_name() {
            Some("Axis") => Some(FillTo::Value(0.0)),
            Some("Bottom") => Some(FillTo::Bottom),
            Some("Top") => Some(FillTo::Top),
            Some("None") => None,
            _ => {
                if e.is_list() && e.args().len() == 1 {
                    e.args()[0].as_i64().filter(|&j| j >= 1).map(|j| FillTo::Curve(j as usize - 1))
                } else {
                    crate::builtins::arith::nvalue(k, e)?.filter(|x| x.is_finite()).map(FillTo::Value)
                }
            }
        })
    };
    if v.is_list() {
        for r in v.args() {
            if r.has_head("Rule") && r.args().len() == 2 {
                if let Some(i) = r.args()[0].as_i64() {
                    if i >= 1 && (i as usize) <= ncurves {
                        out[i as usize - 1] = one(k, &r.args()[1])?;
                    }
                }
            }
        }
    } else {
        let f = one(k, &v)?;
        for x in out.iter_mut() {
            *x = f.clone();
        }
    }
    Ok(out)
}

/// Triangles between a polyline and a base function, as GraphicsComplex data.
fn fill_between(line: &[[f64; 2]], base: &dyn Fn(f64) -> f64, pts: &mut Vec<[f64; 2]>, tris: &mut Vec<[usize; 3]>) {
    for w in line.windows(2) {
        let (p, q) = (w[0], w[1]);
        let (bp, bq) = (base(p[0]), base(q[0]));
        if !(bp.is_finite() && bq.is_finite()) {
            continue;
        }
        let (dp, dq) = (p[1] - bp, q[1] - bq);
        let i = pts.len();
        if dp * dq >= 0.0 {
            pts.extend_from_slice(&[p, q, [q[0], bq], [p[0], bp]]);
            tris.push([i, i + 1, i + 2]);
            tris.push([i, i + 2, i + 3]);
        } else {
            let t = dp / (dp - dq);
            let x = p[0] + (q[0] - p[0]) * t;
            let y = bp + (bq - bp) * t;
            pts.extend_from_slice(&[p, [x, y], [p[0], bp], q, [q[0], bq]]);
            tris.push([i, i + 1, i + 2]);
            tris.push([i + 3, i + 4, i + 1]);
        }
    }
}

fn interp(line: &[[f64; 2]], x: f64) -> f64 {
    if line.is_empty() || x < line[0][0] || x > line[line.len() - 1][0] {
        return f64::NAN;
    }
    let i = line.partition_point(|p| p[0] < x);
    if i == 0 {
        return line[0][1];
    }
    if i >= line.len() {
        return line[line.len() - 1][1];
    }
    let (a, b) = (line[i - 1], line[i]);
    if b[0] == a[0] {
        return b[1];
    }
    a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])
}

fn fill_group(pieces: &[Vec<[f64; 2]>], base: &dyn Fn(f64) -> f64, style: Expr) -> Option<Expr> {
    let mut pts = Vec::new();
    let mut tris = Vec::new();
    for l in pieces {
        fill_between(l, base, &mut pts, &mut tris);
    }
    if tris.is_empty() {
        return None;
    }
    let pe: Vec<Expr> = pts.iter().map(|p| pt(*p)).collect();
    let te: Vec<Expr> = tris.iter().map(|t| Expr::list(t.iter().map(|&i| Expr::int(i as i64 + 1)).collect())).collect();
    Some(Expr::list(vec![style, c("GraphicsComplex", vec![Expr::list(pe), c("Polygon", vec![Expr::list(te)])])]))
}

// ---------------------------------------------------------------------------
// Plot functions
// ---------------------------------------------------------------------------

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> R<Option<Expr>> {
    match name {
        "Plot" => plot(k, e),
        "ParametricPlot" => parametric(k, e, false),
        "PolarPlot" => parametric(k, e, true),
        "ListPlot" | "ListLinePlot" => list_plot(k, e, name == "ListLinePlot"),
        _ => Ok(None),
    }
}

fn plot(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let (pos, user) = split_args(e.args());
    if pos.len() != 2 {
        if pos.len() < 2 {
            k.message("Plot", "argr", "Plot called with too few arguments; a function and {x, xmin, xmax} are expected.");
        }
        return Ok(None);
    }
    let o = options(&user);
    let (x, a, b) = match iterator(k, "Plot", &pos[1])? {
        Some(v) => v,
        None => return Ok(None),
    };
    let fs = functions(k, &pos[0], &[x.as_str()], false)?;
    let n = int_opt(k, &o, "PlotPoints", 50, 5, 1000)?;
    let maxrec = int_opt(k, &o, "MaxRecursion", 6, 0, 15)?;
    let jumps = !opt(&o, "Exclusions").is_some_and(|v| v.is_sym("None"));
    let mut cs = Vec::new();
    for (f, vars, _) in &fs {
        let vr: Vec<&str> = vars.iter().map(|s| s.as_str()).collect();
        let fun = Fun::new(k, f, &vr)?;
        let mut ev = |k: &mut Kernel, t: f64| -> R<[f64; 2]> { Ok([t, fun.eval(k, &[t])?]) };
        cs.push(sample(k, &mut ev, a, b, n, maxrec, jumps)?);
    }
    let (_xr, yr_explicit, all) = y_range_option(k, &o)?;
    let yr = match yr_explicit {
        Some(r) => r,
        None => auto_range(&cs, 1, all).unwrap_or([0.0, 1.0]),
    };
    let xr = _xr.unwrap_or([a, b]);
    let yr = if yr[1] > yr[0] { yr } else { [yr[0] - 1.0, yr[0] + 1.0] };

    let mut groups = Vec::new();
    let mut fills = Vec::new();
    let mut styles = Vec::new();
    let all_pieces: Vec<Vec<Vec<[f64; 2]>>> = cs.iter().map(pieces).collect();
    let fill = fill_spec(k, &o, cs.len())?;
    for (i, ps) in all_pieces.iter().enumerate() {
        let style = curve_style(&o, i, vec![c("AbsoluteThickness", vec![real(1.6)])]);
        styles.push(style.clone());
        if let Some(to) = &fill[i] {
            let fill_style = c("Directive", vec![color::to_expr(color::palette(i)), c("Opacity", vec![real(0.22)]), c("EdgeForm", vec![])]);
            let fill_style = match opt(&o, "FillingStyle") {
                Some(fs) => c("Directive", vec![fill_style, fs.clone()]),
                None => fill_style,
            };
            let g = match to {
                FillTo::Value(v) => {
                    let v = *v;
                    fill_group(ps, &move |_| v, fill_style)
                }
                FillTo::Bottom => fill_group(ps, &|_| yr[0], fill_style),
                FillTo::Top => fill_group(ps, &|_| yr[1], fill_style),
                FillTo::Curve(j) if *j < all_pieces.len() && *j != i => {
                    let other: Vec<[f64; 2]> = all_pieces[*j].concat();
                    fill_group(ps, &move |x| interp(&other, x), fill_style)
                }
                _ => None,
            };
            if let Some(g) = g {
                fills.push(g);
            }
        }
        let mut g = vec![style];
        for p in ps {
            g.push(c("Line", vec![Expr::list(p.iter().map(|q| pt(*q)).collect())]));
        }
        groups.push(Expr::list(g));
    }
    let mut prims = fills;
    prims.extend(groups);
    let labels: Vec<String> = fs.iter().map(|f| f.2.clone()).collect();
    let mut defaults = vec![
        rule("AspectRatio", real(1.0 / std::f64::consts::GOLDEN_RATIO)),
        rule("Axes", Expr::tru()),
        rule("PlotRange", range_expr([xr, yr])),
        rule("PlotRangePadding", Expr::list(vec![c("Scaled", vec![real(0.02)]), c("Scaled", vec![real(0.04)])])),
    ];
    if let Some(l) = legend_option(&o, &labels, &styles, "Line") {
        defaults.push(l);
    }
    let mut args = vec![Expr::list(prims)];
    args.extend(graphics_options(&user, defaults));
    Ok(Some(c("Graphics", args)))
}

fn parametric(k: &mut Kernel, e: &Expr, polar: bool) -> R<Option<Expr>> {
    let fname = if polar { "PolarPlot" } else { "ParametricPlot" };
    let (pos, user) = split_args(e.args());
    if pos.len() != 2 {
        return Ok(None);
    }
    let o = options(&user);
    let (t, a, b) = match iterator(k, fname, &pos[1])? {
        Some(v) => v,
        None => return Ok(None),
    };
    let fs = functions(k, &pos[0], &[t.as_str()], !polar)?;
    let n = int_opt(k, &o, "PlotPoints", if polar { 100 } else { 60 }, 5, 2000)?;
    let maxrec = int_opt(k, &o, "MaxRecursion", 6, 0, 15)?;
    let mut cs = Vec::new();
    for (f, vars, _) in &fs {
        let vr: Vec<&str> = vars.iter().map(|s| s.as_str()).collect();
        if polar {
            let fun = Fun::new(k, f, &vr)?;
            let mut ev = |k: &mut Kernel, th: f64| -> R<[f64; 2]> {
                let r = fun.eval(k, &[th])?;
                Ok([r * th.cos(), r * th.sin()])
            };
            cs.push(sample(k, &mut ev, a, b, n, maxrec, false)?);
        } else {
            if !f.is_list() || f.args().len() != 2 {
                k.message("ParametricPlot", "pplr", &format!("{} is not a pair of functions {{fx, fy}}.", crate::format::standard(f)));
                return Ok(None);
            }
            let fx = Fun::new(k, &f.args()[0], &vr)?;
            let fy = Fun::new(k, &f.args()[1], &vr)?;
            let mut ev = |k: &mut Kernel, s: f64| -> R<[f64; 2]> { Ok([fx.eval(k, &[s])?, fy.eval(k, &[s])?]) };
            cs.push(sample(k, &mut ev, a, b, n, maxrec, false)?);
        }
    }
    let (xr_e, yr_e, all) = y_range_option(k, &o)?;
    let xr = xr_e.or_else(|| auto_range(&cs, 0, all)).unwrap_or([-1.0, 1.0]);
    let yr = yr_e.or_else(|| auto_range(&cs, 1, all)).unwrap_or([-1.0, 1.0]);
    let mut groups = Vec::new();
    let mut styles = Vec::new();
    for (i, cv) in cs.iter().enumerate() {
        let style = curve_style(&o, i, vec![c("AbsoluteThickness", vec![real(1.6)])]);
        styles.push(style.clone());
        let mut g = vec![style];
        for p in pieces(cv) {
            if p.len() >= 2 {
                g.push(c("Line", vec![Expr::list(p.iter().map(|q| pt(*q)).collect())]));
            } else {
                g.push(c("Point", vec![pt(p[0])]));
            }
        }
        groups.push(Expr::list(g));
    }
    let labels: Vec<String> = fs.iter().map(|f| f.2.clone()).collect();
    let mut defaults = vec![
        rule("AspectRatio", Expr::sym("Automatic")),
        rule("Axes", Expr::tru()),
        rule("PlotRange", range_expr([xr, yr])),
        rule("PlotRangePadding", c("Scaled", vec![real(0.03)])),
    ];
    if let Some(l) = legend_option(&o, &labels, &styles, "Line") {
        defaults.push(l);
    }
    let mut args = vec![Expr::list(groups)];
    args.extend(graphics_options(&user, defaults));
    Ok(Some(c("Graphics", args)))
}

/// Numbers of a data list: {y1, y2, ...} → (i, yi); {{x, y}, ...} as given.
fn data_set(k: &mut Kernel, e: &Expr) -> R<Option<Vec<[f64; 2]>>> {
    if !e.is_list() {
        return Ok(None);
    }
    let mut out = Vec::new();
    for (i, p) in e.args().iter().enumerate() {
        if p.is_list() && p.args().len() == 2 {
            let x = crate::builtins::arith::nvalue(k, &p.args()[0])?;
            let y = crate::builtins::arith::nvalue(k, &p.args()[1])?;
            out.push([x.unwrap_or(f64::NAN), y.unwrap_or(f64::NAN)]);
        } else if p.is_list() {
            return Ok(None);
        } else {
            let y = crate::builtins::arith::nvalue(k, p)?;
            out.push([(i + 1) as f64, y.unwrap_or(f64::NAN)]);
        }
    }
    Ok(Some(out))
}

fn list_plot(k: &mut Kernel, e: &Expr, lines: bool) -> R<Option<Expr>> {
    let fname = if lines { "ListLinePlot" } else { "ListPlot" };
    let (pos, user) = split_args(e.args());
    if pos.len() != 1 {
        return Ok(None);
    }
    let o = options(&user);
    let data = &pos[0];
    // one data set, or several
    let sets: Vec<Vec<[f64; 2]>> = match data_set(k, data)? {
        Some(s) => vec![s],
        None => {
            let mut v = Vec::new();
            for d in data.args() {
                match data_set(k, d)? {
                    Some(s) => v.push(s),
                    None => {
                        k.message(fname, "lpn", &format!("{} is not a list of numbers or pairs of numbers.", crate::format::standard(d)));
                        return Ok(None);
                    }
                }
            }
            v
        }
    };
    let joined = lines || opt(&o, "Joined").is_some_and(|v| v.is_true());
    let fill = fill_spec(k, &o, sets.len())?;
    let mut groups = Vec::new();
    let mut styles = Vec::new();
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for s in &sets {
        for p in s {
            if valid(p) {
                for d in 0..2 {
                    lo[d] = lo[d].min(p[d]);
                    hi[d] = hi[d].max(p[d]);
                }
            }
        }
    }
    for (i, s) in sets.iter().enumerate() {
        let base = if joined { vec![c("AbsoluteThickness", vec![real(1.6)])] } else { vec![c("AbsolutePointSize", vec![real(5.0)])] };
        let style = curve_style(&o, i, base);
        styles.push(style.clone());
        let mut g = vec![style];
        let good: Vec<[f64; 2]> = s.iter().cloned().filter(valid).collect();
        if let Some(to) = &fill[i] {
            let basev = match to {
                FillTo::Value(v) => *v,
                FillTo::Bottom => lo[1],
                FillTo::Top => hi[1],
                FillTo::Curve(_) => 0.0,
            };
            if joined {
                if let Some(f) = fill_group(std::slice::from_ref(&good), &move |_| basev, c("Directive", vec![color::to_expr(color::palette(i)), c("Opacity", vec![real(0.22)]), c("EdgeForm", vec![])])) {
                    groups.push(f);
                }
            } else {
                let stems: Vec<Expr> = good.iter().map(|p| Expr::list(vec![pt([p[0], basev]), pt(*p)])).collect();
                groups.push(Expr::list(vec![c("Directive", vec![color::to_expr(color::palette(i)), c("Opacity", vec![real(0.5)]), c("AbsoluteThickness", vec![real(1.2)])]), c("Line", vec![Expr::list(stems)])]));
            }
        }
        if joined {
            let mut cur: Vec<Expr> = Vec::new();
            for p in s {
                if valid(p) {
                    cur.push(pt(*p));
                } else if cur.len() >= 2 {
                    g.push(c("Line", vec![Expr::list(std::mem::take(&mut cur))]));
                } else {
                    cur.clear();
                }
            }
            if cur.len() >= 2 {
                g.push(c("Line", vec![Expr::list(cur)]));
            }
        } else {
            g.push(c("Point", vec![Expr::list(good.iter().map(|p| pt(*p)).collect())]));
        }
        groups.push(Expr::list(g));
    }
    let (xr_e, yr_e, _) = y_range_option(k, &o)?;
    let mut defaults = vec![rule("AspectRatio", real(1.0 / std::f64::consts::GOLDEN_RATIO)), rule("Axes", Expr::tru())];
    if lo[0].is_finite() {
        let xr = xr_e.unwrap_or(if hi[0] > lo[0] { [lo[0], hi[0]] } else { [lo[0] - 1.0, lo[0] + 1.0] });
        let yr = yr_e.unwrap_or(if hi[1] > lo[1] { [lo[1], hi[1]] } else { [lo[1] - 1.0, lo[1] + 1.0] });
        defaults.push(rule("PlotRange", range_expr([xr, yr])));
        defaults.push(rule("PlotRangePadding", Expr::list(vec![c("Scaled", vec![real(0.03)]), c("Scaled", vec![real(0.05)])])));
    }
    let labels: Vec<String> = (1..=sets.len()).map(|i| format!("data {}", i)).collect();
    if let Some(l) = legend_option(&o, &labels, &styles, if joined { "Line" } else { "Point" }) {
        defaults.push(l);
    }
    let mut args = vec![Expr::list(groups)];
    args.extend(graphics_options(&user, defaults));
    Ok(Some(c("Graphics", args)))
}
