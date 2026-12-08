//! Statistical charts built from Graphics primitives: Histogram,
//! HistogramList, BarChart, BoxWhiskerChart and MatrixPlot.

use super::{assoc::is_assoc, c, rule, values};
use crate::eval::{Kernel, R};
use crate::expr::Expr;

/// Mathematica's default chart color.
const BAR: [f64; 3] = [0.987, 0.807, 0.495];

fn rgb(c3: [f64; 3]) -> Expr {
    c("RGBColor", c3.iter().map(|v| Expr::Real(*v)).collect())
}

fn series_color(i: usize, n: usize) -> Expr {
    if n == 1 {
        return rgb(BAR);
    }
    let p = crate::graphics::color::palette(i);
    rgb([p[0] as f64, p[1] as f64, p[2] as f64])
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Expr {
    c("Rectangle", vec![Expr::list(vec![Expr::Real(x0), Expr::Real(y0)]), Expr::list(vec![Expr::Real(x1), Expr::Real(y1)])])
}

fn line(pts: &[[f64; 2]]) -> Expr {
    c("Line", vec![Expr::list(pts.iter().map(|p| Expr::list(vec![Expr::Real(p[0]), Expr::Real(p[1])])).collect())])
}

fn edge() -> Expr {
    c("EdgeForm", vec![c("GrayLevel", vec![Expr::Real(0.45)])])
}

/// Options: the chart's own, then pass-through ones for Graphics.
fn split_opts(args: &[Expr]) -> (Vec<Expr>, Vec<(String, Expr)>) {
    let mut pos = Vec::new();
    let mut opts = Vec::new();
    for a in args {
        if (a.has_head("Rule") || a.has_head("RuleDelayed")) && a.args().len() == 2 {
            if let Some(n) = a.args()[0].sym_name() {
                opts.push((n.to_string(), a.args()[1].clone()));
                continue;
            }
        }
        pos.push(a.clone());
    }
    (pos, opts)
}

fn take_opt(opts: &mut Vec<(String, Expr)>, name: &str) -> Option<Expr> {
    let i = opts.iter().position(|(n, _)| n == name)?;
    Some(opts.remove(i).1)
}

fn graphics(prims: Vec<Expr>, mut defaults: Vec<(String, Expr)>, user: Vec<(String, Expr)>) -> Expr {
    for (n, v) in user {
        defaults.retain(|(m, _)| *m != n);
        defaults.push((n, v));
    }
    let mut args = vec![Expr::list(prims)];
    args.extend(defaults.into_iter().map(|(n, v)| rule(Expr::sym(&n), v)));
    c("Graphics", args)
}

fn numbers(k: &mut Kernel, e: &Expr) -> R<Option<Vec<f64>>> {
    let v = match values(e) {
        Some(v) => v,
        None => return Ok(None),
    };
    let mut out = Vec::new();
    for x in v {
        if x.has_head("Missing") {
            continue;
        }
        match crate::builtins::arith::nvalue(k, &x)? {
            Some(f) if f.is_finite() => out.push(f),
            _ => return Ok(None),
        }
    }
    Ok(Some(out))
}

/// Several data sets, or one: a list of lists (or an association of lists).
/// Several data sets and their labels.
type Sets = (Vec<Vec<f64>>, Vec<String>);

fn datasets(k: &mut Kernel, e: &Expr) -> R<Option<Sets>> {
    let multi = (e.is_list() && !e.args().is_empty() && e.args().iter().all(|x| x.is_list() || is_assoc(x)))
        || (is_assoc(e) && e.args().iter().all(|r| r.args()[1].is_list()));
    if multi {
        let mut sets = Vec::new();
        for d in values(e).unwrap() {
            match numbers(k, &d)? {
                Some(v) => sets.push(v),
                None => return Ok(None),
            }
        }
        let names = if is_assoc(e) { e.args().iter().map(|r| label(&r.args()[0])).collect() } else { vec![] };
        return Ok(Some((sets, names)));
    }
    Ok(numbers(k, e)?.map(|v| (vec![v], vec![])))
}

fn label(e: &Expr) -> String {
    match e.as_str() {
        Some(s) => s.to_string(),
        None => crate::format::standard(e),
    }
}

fn nice(w: f64) -> f64 {
    if !w.is_finite() || w <= 0.0 {
        return 1.0;
    }
    let p = 10f64.powf(w.log10().floor());
    let m = w / p;
    let step = if m < 1.5 {
        1.0
    } else if m < 3.5 {
        2.0
    } else if m < 7.5 {
        5.0
    } else {
        10.0
    };
    step * p
}

fn quantile_lin(s: &[f64], q: f64) -> f64 {
    // Mathematica's Quartiles parameters {{1/2, 0}, {0, 1}}
    let n = s.len();
    let r = 0.5 + n as f64 * q;
    let fl = r.floor();
    let at = |i: f64| s[(i as i64).clamp(1, n as i64) as usize - 1];
    at(fl) + (at(r.ceil()) - at(fl)) * (r - fl)
}

/// Bin edges: automatic (Freedman–Diaconis, rounded to 1, 2 or 5 × 10^k),
/// about n bins, {dx}, or {min, max, dx}.
fn bins(all: &[f64], spec: Option<&Expr>) -> Option<(f64, f64, f64)> {
    let mut s = all.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let (mn, mx) = (*s.first()?, *s.last()?);
    let range = (mx - mn).max(f64::EPSILON);
    let w = match spec {
        Some(e) if e.is_list() && e.args().len() == 3 => {
            let v: Vec<f64> = e.args().iter().filter_map(crate::num::num_f64).collect();
            if v.len() == 3 && v[2] > 0.0 {
                return Some((v[0], v[1], v[2]));
            }
            return None;
        }
        Some(e) if e.is_list() && e.args().len() == 1 => crate::num::num_f64(&e.args()[0]).filter(|w| *w > 0.0)?,
        Some(e) => match e.as_i64() {
            Some(n) if n > 0 => nice(range / n as f64),
            _ => return None,
        },
        None => {
            let iqr = quantile_lin(&s, 0.75) - quantile_lin(&s, 0.25);
            let n = s.len() as f64;
            let fd = 2.0 * iqr / n.cbrt();
            if fd > 0.0 {
                nice(fd)
            } else {
                nice(range / (n.log2() + 1.0))
            }
        }
    };
    let lo = (mn / w).floor() * w;
    let hi = ((mx / w).floor() + 1.0) * w;
    Some((lo, hi, w))
}

fn counts(data: &[f64], lo: f64, hi: f64, w: f64) -> Vec<f64> {
    let nb = ((hi - lo) / w).round().max(1.0) as usize;
    let mut out = vec![0.0; nb];
    for &v in data {
        if v >= lo && v <= hi {
            let i = (((v - lo) / w).floor() as usize).min(nb - 1);
            out[i] += 1.0;
        }
    }
    out
}

fn heights(cnt: &[f64], n: usize, w: f64, kind: &str) -> Vec<f64> {
    match kind {
        "Probability" => cnt.iter().map(|c| c / n.max(1) as f64).collect(),
        "PDF" => cnt.iter().map(|c| c / (n.max(1) as f64 * w)).collect(),
        _ => cnt.to_vec(),
    }
}

fn histogram(k: &mut Kernel, e: &Expr, list: bool) -> R<Option<Expr>> {
    let (pos, mut opts) = split_opts(e.args());
    let data = match pos.first() {
        Some(d) => d.clone(),
        None => return Ok(None),
    };
    let (sets, _) = match datasets(k, &data)? {
        Some(s) if s.0.iter().any(|v| !v.is_empty()) => s,
        _ => return Ok(None),
    };
    let all: Vec<f64> = sets.iter().flatten().cloned().collect();
    let spec = pos.get(1).filter(|s| !s.is_sym("Automatic"));
    let (lo, hi, w) = match bins(&all, spec) {
        Some(b) => b,
        None => {
            k.message(e.head_name().unwrap_or("Histogram"), "bspec", "The bin specification should be a number of bins, {dx} or {min, max, dx}.");
            return Ok(None);
        }
    };
    let kind = pos.get(2).and_then(|x| x.as_str()).unwrap_or("Count").to_string();
    let nb = ((hi - lo) / w).round().max(1.0) as usize;
    let edges: Vec<f64> = (0..=nb).map(|i| lo + i as f64 * w).collect();
    if list {
        let hs: Vec<Expr> = sets.iter().map(|d| Expr::list(heights(&counts(d, lo, hi, w), d.len(), w, &kind).into_iter().map(num_out).collect())).collect();
        let edges_e = Expr::list(edges.iter().map(|x| num_out(*x)).collect());
        return Ok(Some(Expr::list(vec![edges_e, if hs.len() == 1 { hs[0].clone() } else { Expr::list(hs) }])));
    }
    let mut prims = vec![edge()];
    let ns = sets.len();
    for (si, d) in sets.iter().enumerate() {
        prims.push(series_color(si, ns));
        if ns > 1 {
            prims.push(c("Opacity", vec![Expr::Real(0.6)]));
        }
        let hs = heights(&counts(d, lo, hi, w), d.len(), w, &kind);
        for (i, h) in hs.iter().enumerate() {
            if *h > 0.0 {
                prims.push(rect(edges[i], 0.0, edges[i + 1], *h));
            }
        }
    }
    let legend = take_opt(&mut opts, "ChartLegends");
    let mut defaults = vec![
        ("Axes".to_string(), Expr::tru()),
        ("AxesOrigin".to_string(), Expr::list(vec![Expr::Real(lo), Expr::Real(0.0)])),
        ("AspectRatio".to_string(), Expr::Real(1.0 / 1.618)),
        ("PlotRangePadding".to_string(), Expr::list(vec![c("Scaled", vec![Expr::Real(0.02)]), Expr::list(vec![Expr::Real(0.0), c("Scaled", vec![Expr::Real(0.05)])])])),
    ];
    if let Some(l) = legend {
        defaults.push(("PlotLegends".to_string(), legend_items(&l, ns)));
    }
    Ok(Some(graphics(prims, defaults, opts)))
}

fn num_out(x: f64) -> Expr {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        Expr::int(x as i64)
    } else {
        Expr::Real(x)
    }
}

fn legend_items(l: &Expr, n: usize) -> Expr {
    let names: Vec<Expr> = if l.is_list() { l.args().to_vec() } else { vec![l.clone()] };
    Expr::list(names.iter().take(n).enumerate().map(|(i, name)| Expr::list(vec![Expr::string(&label(name)), series_color(i, n), Expr::string("Swatch")])).collect())
}

fn ticks_for(labels: &[String], at: &[f64]) -> Expr {
    Expr::list(labels.iter().zip(at).map(|(l, x)| Expr::list(vec![Expr::Real(*x), Expr::string(l)])).collect())
}

fn bar_chart(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let (pos, mut opts) = split_opts(e.args());
    let data = match pos.first() {
        Some(d) => d.clone(),
        None => return Ok(None),
    };
    let (groups, keys) = match datasets(k, &data)? {
        Some(s) => s,
        None => return Ok(None),
    };
    // an empty association: no data sets at all
    if groups.is_empty() {
        return Ok(None);
    }
    let multi = groups.len() > 1 || (data.is_list() && data.args().iter().all(|x| x.is_list()));
    // one data set: bar i at x = i; several: groups of bars
    let mut labels: Vec<String> = if is_assoc(&data) && !multi { data.args().iter().map(|r| label(&r.args()[0])).collect() } else { keys.clone() };
    if let Some(l) = take_opt(&mut opts, "ChartLabels") {
        if l.is_list() {
            labels = l.args().iter().map(label).collect();
        }
    }
    let legend = take_opt(&mut opts, "ChartLegends");
    let mut prims = vec![edge()];
    let mut centers = Vec::new();
    let (mut ymin, mut ymax) = (0.0f64, 0.0f64);
    if !multi {
        prims.push(rgb(BAR));
        for (i, h) in groups[0].iter().enumerate() {
            let x = i as f64 + 1.0;
            prims.push(rect(x - 0.4, 0.0, x + 0.4, *h));
            centers.push(x);
            ymin = ymin.min(*h);
            ymax = ymax.max(*h);
        }
    } else {
        let m = groups.iter().map(|g| g.len()).max().unwrap_or(0);
        let w = 0.8 / m.max(1) as f64;
        for (gi, g) in groups.iter().enumerate() {
            let x0 = gi as f64 + 1.0 - 0.4;
            centers.push(gi as f64 + 1.0);
            for (j, h) in g.iter().enumerate() {
                prims.push(series_color(j, m.max(2)));
                prims.push(rect(x0 + j as f64 * w, 0.0, x0 + (j as f64 + 1.0) * w, *h));
                ymin = ymin.min(*h);
                ymax = ymax.max(*h);
            }
        }
    }
    let n = centers.len() as f64;
    let mut defaults = vec![
        ("Axes".to_string(), Expr::list(vec![Expr::tru(), Expr::tru()])),
        ("AxesOrigin".to_string(), Expr::list(vec![Expr::Real(0.4), Expr::Real(0.0)])),
        ("AspectRatio".to_string(), Expr::Real(1.0 / 1.618)),
        ("PlotRange".to_string(), Expr::list(vec![Expr::list(vec![Expr::Real(0.4), Expr::Real(n + 0.6)]), Expr::sym("All")])),
        (
            "Ticks".to_string(),
            Expr::list(vec![if labels.is_empty() { Expr::sym("None") } else { ticks_for(&labels, &centers) }, Expr::sym("Automatic")]),
        ),
    ];
    if let Some(l) = legend {
        let m = groups.iter().map(|g| g.len()).max().unwrap_or(1);
        defaults.push(("PlotLegends".to_string(), legend_items(&l, if multi { m } else { 1 })));
    }
    let _ = (ymin, ymax);
    Ok(Some(graphics(prims, defaults, opts)))
}

fn box_whisker(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let (pos, mut opts) = split_opts(e.args());
    let data = match pos.first() {
        Some(d) => d.clone(),
        None => return Ok(None),
    };
    let (sets, keys) = match datasets(k, &data)? {
        Some(s) if s.0.iter().all(|v| !v.is_empty()) => s,
        _ => return Ok(None),
    };
    let outliers = pos.get(1).and_then(|x| x.as_str()) == Some("Outliers");
    let mut labels = keys;
    if let Some(l) = take_opt(&mut opts, "ChartLabels") {
        if l.is_list() {
            labels = l.args().iter().map(label).collect();
        }
    }
    let mut prims = vec![edge(), rgb(BAR)];
    let mut lines = Vec::new();
    let mut dots = Vec::new();
    let mut centers = Vec::new();
    for (i, d) in sets.iter().enumerate() {
        let mut s = d.clone();
        s.sort_by(|a, b| a.total_cmp(b));
        let x = i as f64 + 1.0;
        centers.push(x);
        let (q1, q2, q3) = (quantile_lin(&s, 0.25), quantile_lin(&s, 0.5), quantile_lin(&s, 0.75));
        let (mut lo, mut hi) = (s[0], s[s.len() - 1]);
        if outliers {
            // whiskers to the most extreme points within 1.5 IQR of the box
            let iqr = q3 - q1;
            let (fl, fh) = (q1 - 1.5 * iqr, q3 + 1.5 * iqr);
            lo = s.iter().cloned().find(|v| *v >= fl).unwrap_or(q1);
            hi = s.iter().rev().cloned().find(|v| *v <= fh).unwrap_or(q3);
            for v in &s {
                if *v < fl || *v > fh {
                    dots.push(Expr::list(vec![Expr::Real(x), Expr::Real(*v)]));
                }
            }
        }
        prims.push(rect(x - 0.3, q1, x + 0.3, q3));
        lines.push(line(&[[x - 0.3, q2], [x + 0.3, q2]]));
        lines.push(line(&[[x, q3], [x, hi]]));
        lines.push(line(&[[x, q1], [x, lo]]));
        lines.push(line(&[[x - 0.12, hi], [x + 0.12, hi]]));
        lines.push(line(&[[x - 0.12, lo], [x + 0.12, lo]]));
    }
    prims.push(c("GrayLevel", vec![Expr::Real(0.3)]));
    prims.extend(lines);
    if !dots.is_empty() {
        prims.push(c("PointSize", vec![Expr::Real(0.012)]));
        prims.push(c("Point", vec![Expr::list(dots)]));
    }
    let n = centers.len() as f64;
    let defaults = vec![
        ("Axes".to_string(), Expr::list(vec![Expr::tru(), Expr::tru()])),
        ("AspectRatio".to_string(), Expr::Real(1.0 / 1.618)),
        ("PlotRange".to_string(), Expr::list(vec![Expr::list(vec![Expr::Real(0.4), Expr::Real(n + 0.6)]), Expr::sym("All")])),
        ("AxesOrigin".to_string(), Expr::list(vec![Expr::Real(0.4), Expr::sym("Automatic")])),
        (
            "Ticks".to_string(),
            Expr::list(vec![if labels.is_empty() { Expr::sym("None") } else { ticks_for(&labels, &centers) }, Expr::sym("Automatic")]),
        ),
    ];
    let mut defaults = defaults;
    // an Automatic origin is not a point: let the axes sit at the bottom
    defaults.retain(|(n, _)| n != "AxesOrigin");
    Ok(Some(graphics(prims, defaults, opts)))
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    Some(match name {
        "Histogram" => histogram(k, e, false),
        "HistogramList" => histogram(k, e, true),
        "BarChart" => bar_chart(k, e),
        "BoxWhiskerChart" => box_whisker(k, e),
        "MatrixPlot" => matrix_plot(k, e),
        _ => return None,
    })
}

/// MatrixPlot[m]: a grid of colored cells, row 1 at the top. As in
/// Mathematica, values shade from white to red when none is negative, and
/// from blue through white to red around zero otherwise; Missing[] and other
/// non-numbers are left blank. Options: ColorFunction (a gradient name or a
/// function of the scaled value), PlotRange -> {lo, hi} for the values,
/// FrameTicks -> {{left, right}, {bottom, top}} with {i, label} ticks, Mesh,
/// PlotLegends -> Automatic, and the usual Graphics options.
fn matrix_plot(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let (pos, mut opts) = split_opts(e.args());
    let m = match pos.first() {
        Some(m) if m.is_list() && !m.args().is_empty() && m.args().iter().all(|r| r.is_list()) => m.clone(),
        _ => return Ok(None),
    };
    let rows = m.args().len();
    let cols = m.args().iter().map(|r| r.args().len()).max().unwrap_or(0);
    if cols == 0 {
        return Ok(None);
    }
    let mut vals: Vec<Vec<Option<f64>>> = Vec::with_capacity(rows);
    for r in m.args() {
        let mut row = Vec::with_capacity(cols);
        for x in r.args() {
            row.push(crate::builtins::arith::nvalue(k, x)?.filter(|v| v.is_finite()));
        }
        vals.push(row);
    }
    let finite: Vec<f64> = vals.iter().flatten().flatten().cloned().collect();
    let (mut lo, mut hi) = finite.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
    if finite.is_empty() {
        lo = 0.0;
        hi = 1.0;
    }
    if let Some(r) = take_opt(&mut opts, "PlotRange") {
        if r.is_list() && r.args().len() == 2 {
            if let (Some(a), Some(b)) = (crate::builtins::arith::nvalue(k, &r.args()[0])?, crate::builtins::arith::nvalue(k, &r.args()[1])?) {
                lo = a;
                hi = b;
            }
        }
    }
    let diverging = lo < 0.0 && hi > 0.0;
    if diverging {
        let m = lo.abs().max(hi.abs());
        lo = -m;
        hi = m;
    } else if lo >= 0.0 {
        lo = 0.0_f64.min(lo);
    }
    let span = if hi > lo { hi - lo } else { 1.0 };
    let cf = take_opt(&mut opts, "ColorFunction");
    let white = [1.0f32, 1.0, 1.0, 1.0];
    let red = [0.80f32, 0.22, 0.13, 1.0];
    let blue = [0.17f32, 0.36, 0.72, 1.0];
    let color_of = |k: &mut Kernel, v: f64| -> R<Expr> {
        let t = ((v - lo) / span).clamp(0.0, 1.0);
        let c4 = match &cf {
            Some(Expr::Str(s)) if crate::graphics::color::has_gradient(s) => crate::graphics::color::gradient(s, t),
            Some(f) if !f.is_sym("Automatic") => {
                let r = k.eval_quiet(&Expr::new(f.clone(), vec![Expr::Real(t)]))?;
                crate::graphics::color::parse(&r).unwrap_or(white)
            }
            _ if diverging => {
                if t < 0.5 {
                    crate::graphics::color::mix(blue, white, (t * 2.0) as f32)
                } else {
                    crate::graphics::color::mix(white, red, ((t - 0.5) * 2.0) as f32)
                }
            }
            _ => crate::graphics::color::mix(white, red, t as f32),
        };
        Ok(crate::graphics::color::to_expr(c4))
    };
    let mesh = take_opt(&mut opts, "Mesh").is_some_and(|m| m.is_true() || m.is_sym("All"));
    let mut prims = vec![if mesh { c("EdgeForm", vec![c("GrayLevel", vec![Expr::Real(0.85)])]) } else { c("EdgeForm", vec![]) }];
    for (i, row) in vals.iter().enumerate() {
        let y0 = (rows - 1 - i) as f64;
        for (j, v) in row.iter().enumerate() {
            if let Some(v) = v {
                prims.push(color_of(k, *v)?);
                prims.push(rect(j as f64, y0, j as f64 + 1.0, y0 + 1.0));
            }
        }
    }
    // ticks: rows count down from the top; {i, label} pairs or plain indices
    let index_ticks = |n: usize, at: &dyn Fn(f64) -> f64| -> Expr {
        let step = crate::graphics::layout2d::nice_step(n as f64, 6.0).0.max(1.0) as usize;
        let mut idx: Vec<usize> = vec![1];
        idx.extend((1..=n).filter(|i| i % step == 0 && *i != 1));
        Expr::list(idx.into_iter().map(|i| Expr::list(vec![Expr::Real(at(i as f64)), Expr::string(&i.to_string())])).collect())
    };
    let row_at = |i: f64| rows as f64 - i + 0.5;
    let col_at = |j: f64| j - 0.5;
    let custom = |spec: &Expr, at: &dyn Fn(f64) -> f64, k: &mut Kernel| -> R<Option<Expr>> {
        if !spec.is_list() {
            return Ok(None);
        }
        let mut out = Vec::new();
        for t in spec.args() {
            let (p, lab) = if t.is_list() && !t.args().is_empty() { (&t.args()[0], t.args().get(1).cloned()) } else { (t, None) };
            if let Some(p) = crate::builtins::arith::nvalue(k, p)? {
                out.push(Expr::list(vec![Expr::Real(at(p)), lab.unwrap_or_else(|| p_label(p))]));
            }
        }
        Ok(Some(Expr::list(out)))
    };
    fn p_label(p: f64) -> Expr {
        Expr::string(&crate::format::standard(&if p.fract() == 0.0 { Expr::int(p as i64) } else { Expr::Real(p) }))
    }
    let (mut yt, mut xt) = (index_ticks(rows, &row_at), index_ticks(cols, &col_at));
    if let Some(ft) = take_opt(&mut opts, "FrameTicks") {
        // {{left, right}, {bottom, top}}
        if ft.is_list() && ft.args().len() == 2 && ft.args().iter().all(|s| s.is_list() && s.args().len() == 2) {
            if let Some(t) = custom(&ft.args()[0].args()[0], &row_at, k)? {
                yt = t;
            }
            let b = &ft.args()[1].args()[0];
            let top = &ft.args()[1].args()[1];
            if let Some(t) = custom(if b.is_list() { b } else { top }, &col_at, k)? {
                xt = t;
            }
        } else if ft.is_sym("None") {
            yt = Expr::sym("None");
            xt = Expr::sym("None");
        }
    }
    let mut defaults = vec![
        ("Frame".to_string(), Expr::tru()),
        ("Axes".to_string(), Expr::list(vec![Expr::fals(), Expr::fals()])),
        ("AspectRatio".to_string(), Expr::Real((rows as f64 / cols as f64).clamp(0.25, 2.0))),
        ("PlotRange".to_string(), Expr::list(vec![Expr::list(vec![Expr::Real(0.0), Expr::Real(cols as f64)]), Expr::list(vec![Expr::Real(0.0), Expr::Real(rows as f64)])])),
        ("Ticks".to_string(), Expr::list(vec![xt, yt])),
    ];
    if let Some(l) = take_opt(&mut opts, "PlotLegends") {
        if !l.is_sym("None") {
            // five swatches across the value range
            let mut items = Vec::new();
            for i in 0..5 {
                let v = lo + span * i as f64 / 4.0;
                let shown = crate::graphics::layout2d::tick_label(v, span / 4.0, lo.abs().max(hi.abs()));
                items.push(Expr::list(vec![Expr::string(&shown), color_of(k, v)?, Expr::string("Swatch")]));
            }
            defaults.push(("PlotLegends".to_string(), Expr::list(items)));
        }
    }
    Ok(Some(graphics(prims, defaults, opts)))
}
