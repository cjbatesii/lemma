//! Colors: RGBColor, Hue, GrayLevel, the named colors, the default plot
//! palette and the gradients used by ColorFunction.

use super::Rgba;
use crate::expr::Expr;
use crate::num;

fn f(e: &Expr) -> Option<f32> {
    num::num_f64(e).map(|v| v as f32).or_else(|| crate::builtins::arith::constant_value(e).map(|v| v as f32))
}

fn clamp01(v: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

pub fn hsb(h: f32, s: f32, b: f32) -> [f32; 3] {
    let h = (h - h.floor()) * 6.0;
    let i = h.floor() as i32;
    let fr = h - i as f32;
    let (p, q, t) = (b * (1.0 - s), b * (1.0 - s * fr), b * (1.0 - s * (1.0 - fr)));
    match i {
        0 => [b, t, p],
        1 => [q, b, p],
        2 => [p, b, t],
        3 => [p, q, b],
        4 => [t, p, b],
        _ => [b, p, q],
    }
}

/// The color a directive expression stands for, if it is a color.
pub fn parse(e: &Expr) -> Option<Rgba> {
    let a = e.args();
    let all: Option<Vec<f32>> = a.iter().map(f).collect();
    match e.head_name()? {
        "RGBColor" => {
            if a.len() == 1 && a[0].is_list() {
                return parse(&Expr::call("RGBColor", a[0].args().to_vec()));
            }
            let v = all?;
            match v.len() {
                3 => Some([clamp01(v[0]), clamp01(v[1]), clamp01(v[2]), 1.0]),
                4 => Some([clamp01(v[0]), clamp01(v[1]), clamp01(v[2]), clamp01(v[3])]),
                _ => None,
            }
        }
        "Hue" => {
            let v = all?;
            let (h, s, b, al) = match v.len() {
                1 => (v[0], 1.0, 1.0, 1.0),
                3 => (v[0], v[1], v[2], 1.0),
                4 => (v[0], v[1], v[2], v[3]),
                _ => return None,
            };
            let c = hsb(h, clamp01(s), clamp01(b));
            Some([c[0], c[1], c[2], clamp01(al)])
        }
        "GrayLevel" => {
            let v = all?;
            match v.len() {
                1 => Some([clamp01(v[0]), clamp01(v[0]), clamp01(v[0]), 1.0]),
                2 => Some([clamp01(v[0]), clamp01(v[0]), clamp01(v[0]), clamp01(v[1])]),
                _ => None,
            }
        }
        _ => None,
    }
}

pub fn to_expr(c: Rgba) -> Expr {
    let r = |v: f32| Expr::Real(((v as f64) * 1e4).round() / 1e4);
    if c[3] < 1.0 {
        Expr::call("RGBColor", vec![r(c[0]), r(c[1]), r(c[2]), r(c[3])])
    } else {
        Expr::call("RGBColor", vec![r(c[0]), r(c[1]), r(c[2])])
    }
}

/// Named colors, defined as values of their symbols.
pub const NAMED: &[(&str, [f32; 3])] = &[
    ("Red", [1.0, 0.0, 0.0]),
    ("Green", [0.0, 1.0, 0.0]),
    ("Blue", [0.0, 0.0, 1.0]),
    ("Black", [0.0, 0.0, 0.0]),
    ("White", [1.0, 1.0, 1.0]),
    ("Gray", [0.5, 0.5, 0.5]),
    ("LightGray", [0.85, 0.85, 0.85]),
    ("DarkGray", [0.3, 0.3, 0.3]),
    ("Cyan", [0.0, 1.0, 1.0]),
    ("Magenta", [1.0, 0.0, 1.0]),
    ("Yellow", [1.0, 1.0, 0.0]),
    ("Brown", [0.6, 0.4, 0.2]),
    ("Orange", [1.0, 0.5, 0.0]),
    ("Pink", [1.0, 0.5, 0.5]),
    ("Purple", [0.5, 0.0, 0.5]),
    ("LightBlue", [0.87, 0.94, 1.0]),
    ("LightRed", [1.0, 0.85, 0.85]),
    ("LightGreen", [0.88, 1.0, 0.88]),
    ("LightYellow", [1.0, 1.0, 0.85]),
    ("LightOrange", [1.0, 0.9, 0.8]),
    ("LightPurple", [0.94, 0.88, 0.94]),
];

pub fn named_value(name: &str) -> Option<Expr> {
    NAMED.iter().find(|(n, _)| *n == name).map(|(_, c)| {
        let r = |v: f32| if v == 0.0 { Expr::int(0) } else if v == 1.0 { Expr::int(1) } else { Expr::Real(v as f64) };
        if c[0] == c[1] && c[1] == c[2] {
            Expr::call("GrayLevel", vec![r(c[0])])
        } else {
            Expr::call("RGBColor", vec![r(c[0]), r(c[1]), r(c[2])])
        }
    })
}

/// Default colors for successive curves and surfaces.
pub const PALETTE: &[[f32; 3]] = &[
    [0.27, 0.47, 0.78],
    [0.91, 0.52, 0.15],
    [0.33, 0.66, 0.31],
    [0.84, 0.26, 0.29],
    [0.55, 0.42, 0.75],
    [0.16, 0.63, 0.68],
    [0.82, 0.40, 0.62],
    [0.62, 0.58, 0.19],
];

pub fn palette(i: usize) -> Rgba {
    let c = PALETTE[i % PALETTE.len()];
    [c[0], c[1], c[2], 1.0]
}

pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t]
}

pub fn pack(c: Rgba) -> u32 {
    let b = |v: f32| (clamp01(v) * 255.0).round() as u32;
    (b(c[0]) << 24) | (b(c[1]) << 16) | (b(c[2]) << 8) | b(c[3])
}

pub fn unpack(u: u32) -> Rgba {
    let g = |s: u32| ((u >> s) & 255) as f32 / 255.0;
    [g(24), g(16), g(8), g(0)]
}

/// Color gradients for ColorFunction -> "Name".
const GRADIENTS: &[(&str, &[[f32; 3]])] = &[
    ("Lemma", &[[0.16, 0.13, 0.42], [0.18, 0.38, 0.62], [0.20, 0.60, 0.62], [0.50, 0.78, 0.45], [0.98, 0.90, 0.45]]),
    ("Rainbow", &[[0.47, 0.11, 0.53], [0.25, 0.30, 0.85], [0.20, 0.65, 0.80], [0.35, 0.75, 0.35], [0.95, 0.80, 0.20], [0.90, 0.25, 0.15]]),
    ("TemperatureMap", &[[0.18, 0.25, 0.70], [0.45, 0.65, 0.95], [0.95, 0.95, 0.95], [0.97, 0.65, 0.40], [0.75, 0.12, 0.15]]),
    ("SunsetColors", &[[0.0, 0.0, 0.0], [0.35, 0.10, 0.55], [0.85, 0.25, 0.30], [0.98, 0.65, 0.20], [1.0, 1.0, 0.90]]),
    ("GrayTones", &[[0.1, 0.1, 0.1], [0.95, 0.95, 0.95]]),
    ("BlueGreenYellow", &[[0.12, 0.10, 0.45], [0.10, 0.55, 0.55], [0.55, 0.80, 0.30], [0.98, 0.95, 0.30]]),
    ("AlpineColors", &[[0.25, 0.35, 0.45], [0.35, 0.55, 0.45], [0.60, 0.70, 0.50], [0.80, 0.80, 0.75], [1.0, 1.0, 1.0]]),
    ("DeepSeaColors", &[[0.10, 0.05, 0.30], [0.10, 0.30, 0.65], [0.20, 0.60, 0.85], [0.70, 0.90, 0.95]]),
    ("FallColors", &[[0.30, 0.40, 0.25], [0.65, 0.55, 0.20], [0.85, 0.45, 0.15], [0.70, 0.20, 0.10]]),
];

pub fn gradient_names() -> Vec<&'static str> {
    GRADIENTS.iter().map(|g| g.0).collect()
}

pub fn has_gradient(name: &str) -> bool {
    GRADIENTS.iter().any(|g| g.0 == name)
}

pub fn gradient(name: &str, t: f64) -> Rgba {
    let stops = GRADIENTS.iter().find(|g| g.0 == name).map(|g| g.1).unwrap_or(GRADIENTS[0].1);
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) } as f32;
    let n = stops.len() - 1;
    let x = t * n as f32;
    let i = (x.floor() as usize).min(n - 1);
    let fr = x - i as f32;
    let (a, b) = (stops[i], stops[i + 1]);
    [a[0] + (b[0] - a[0]) * fr, a[1] + (b[1] - a[1]) * fr, a[2] + (b[2] - a[2]) * fr, 1.0]
}

/// Lighter[c, f], Darker[c, f], Blend[{c1, c2, ...}, t]
pub fn call(name: &str, e: &Expr) -> Option<Option<Expr>> {
    let a = e.args();
    match name {
        "Lighter" | "Darker" => {
            if a.is_empty() || a.len() > 2 {
                return Some(None);
            }
            let c = match parse(&a[0]) {
                Some(c) => c,
                None => return Some(None),
            };
            let t = if a.len() == 2 {
                match f(&a[1]) {
                    Some(t) => t,
                    None => return Some(None),
                }
            } else {
                1.0 / 3.0
            };
            let target = if name == "Lighter" { [1.0, 1.0, 1.0, c[3]] } else { [0.0, 0.0, 0.0, c[3]] };
            Some(Some(to_expr(mix(c, target, t))))
        }
        "Blend" => {
            if a.is_empty() || !a[0].is_list() {
                return Some(None);
            }
            let cs: Option<Vec<Rgba>> = a[0].args().iter().map(parse).collect();
            let cs = match cs {
                Some(v) if !v.is_empty() => v,
                _ => return Some(None),
            };
            let t = if a.len() == 2 {
                match f(&a[1]) {
                    Some(t) => clamp01(t),
                    None => return Some(None),
                }
            } else {
                0.5
            };
            let n = cs.len() - 1;
            if n == 0 {
                return Some(Some(to_expr(cs[0])));
            }
            let x = t * n as f32;
            let i = (x.floor() as usize).min(n - 1);
            Some(Some(to_expr(mix(cs[i], cs[i + 1], x - i as f32))))
        }
        _ => None,
    }
}
