//! Round four: graphics. Plot functions build Graphics expressions; these
//! tests check their structure, the scene and layout built from them, and
//! SVG export.

use lemma_kernel::{Kernel, Output};
use std::cell::RefCell;
use std::rc::Rc;

struct Session {
    k: Kernel,
    log: Rc<RefCell<Vec<Output>>>,
}

impl Session {
    fn new() -> Session {
        let log = Rc::new(RefCell::new(Vec::new()));
        let l2 = log.clone();
        Session { k: Kernel::new(Box::new(move |o| l2.borrow_mut().push(o))), log }
    }
    fn run(&mut self, src: &str) -> (Vec<String>, Vec<String>) {
        self.log.borrow_mut().clear();
        self.k.run_cell(src);
        let mut res = Vec::new();
        let mut other = Vec::new();
        for o in self.log.borrow().iter() {
            match o {
                Output::Result { text, .. } => res.push(text.clone()),
                Output::Print(t) | Output::Message(t) => other.push(t.clone()),
            }
        }
        (res, other)
    }
    fn check(&mut self, cases: &[(&str, &str)]) {
        for (input, want) in cases {
            let (res, other) = self.run(input);
            assert_eq!(res.join("\n"), *want, "\n  input: {}\n  messages: {:?}", input, other);
        }
    }
}

fn scene(src: &str) -> lemma_kernel::graphics::Scene {
    let log = Rc::new(RefCell::new(Vec::new()));
    let l2 = log.clone();
    let mut k = Kernel::new(Box::new(move |o| l2.borrow_mut().push(o)));
    k.run_cell(src);
    for o in log.borrow().iter() {
        if let Output::Result { graphics: Some(g), .. } = o {
            return (**g).clone();
        }
    }
    panic!("no graphics from {}", src);
}

#[test]
fn graphics_results() {
    let mut s = Session::new();
    s.check(&[
        ("Plot[Sin[x], {x, 0, 2 Pi}]", "-Graphics-"),
        ("Plot3D[x y, {x, 0, 1}, {y, 0, 1}]", "-Graphics3D-"),
        ("Graphics[{Red, Disk[]}]", "-Graphics-"),
        ("Head[ContourPlot[x y, {x, -1, 1}, {y, -1, 1}]]", "Graphics"),
        ("Head[ParametricPlot3D[{Cos[t], Sin[t], t}, {t, 0, 5}]]", "Graphics3D"),
        ("{Red, Blue, Gray}", "{RGBColor[1, 0, 0], RGBColor[0, 0, 1], GrayLevel[0.5]}"),
        ("Lighter[Blue, 1/2]", "RGBColor[0.5, 0.5, 1.]"),
        ("Blend[{Red, Blue}]", "RGBColor[0.5, 0., 0.5]"),
        ("Plot[Sin[x], x]", "Plot[Sin[x], x]"),
        ("Cases[{a, {f[1], {f[2]}}}, f[n_] :> n, Infinity]", "{1, 2}"),
        ("Count[{1, {2, {3}}}, _Integer, Infinity]", "3"),
        ("Cases[{{1, 2}, {3}}, _Integer, {2}]", "{1, 2, 3}"),
    ]);
}

#[test]
fn plot_sampling() {
    let mut s = Session::new();
    s.check(&[
        // Tan breaks at its two poles in (-3, 3)
        ("Length[Cases[Plot[Tan[x], {x, -3, 3}], _Line, Infinity]]", "3"),
        // a straight line needs no extra points
        ("Cases[Plot[2 x + 1, {x, 0, 1}], Line[p_] :> Length[p], Infinity]", "{50}"),
        // Floor jumps at each integer
        ("Length[Cases[Plot[Floor[x], {x, -2.5, 2.5}], _Line, Infinity]]", "6"),
        // no points where the function is not real
        ("Min[Cases[Plot[Sqrt[x], {x, -1, 1}], Line[p_] :> Min[p[[All, 1]]], Infinity]] >= 0", "True"),
        // functions the compiler does not know are evaluated by the kernel
        ("g[x_?NumericQ] := NIntegrate[Exp[-t^2], {t, 0, x}]; Abs[Last[Cases[Plot[g[x], {x, 0, 2}], Line[p_] :> Last[p], Infinity]][[2]] - 0.882081] < 10^-4", "True"),
        ("Length[Cases[Plot[{Sin[x], Cos[x], x}, {x, 0, 1}], _Line, Infinity]]", "3"),
        ("Length[Cases[Plot[Evaluate[Table[x^n, {n, 4}]], {x, 0, 1}], _Line, Infinity]]", "4"),
        // the y range leaves out the spikes of 1/x
        ("Module[{r = PlotRange /. Rest[List @@ Plot[1/x, {x, -1, 1}]]}, r[[2, 2]] < 100]", "True"),
        ("Length[Cases[ContourPlot[x^2 + y^2 == 1, {x, -2, 2}, {y, -2, 2}], _Line, Infinity]]", "1"),
        ("Length[Cases[ListPlot[{1, 4, 9}], Point[p_] :> p, Infinity][[1]]]", "3"),
    ]);
}

#[test]
fn scenes_and_layout() {
    use lemma_kernel::graphics::{draw, layout2d, svg, Cmd, Scene};
    // tick marks at nice numbers
    let t = layout2d::ticks(0.0, 6.3, 6.0);
    assert_eq!(t.labels, vec!["0", "1", "2", "3", "4", "5", "6"]);
    let t = layout2d::ticks(-1.0, 1.0, 5.0);
    assert_eq!(t.labels, vec!["-1.0", "-0.5", "0", "0.5", "1.0"]);
    let t = layout2d::ticks(0.0, 3e6, 4.0);
    assert_eq!(t.labels[1], "1×10⁶");

    let sc = scene("Plot[Sin[x], {x, 0, 2 Pi}, PlotLabel -> \"wave\"]");
    let g = match &sc {
        Scene::G2(g) => g,
        _ => panic!("2D expected"),
    };
    assert!(g.axes[0] && g.axes[1]);
    assert!((g.range[0][0] - (-0.02 * 2.0 * std::f64::consts::PI)).abs() < 1e-9);
    let d = draw(&sc, None);
    assert!(d.size[0] == 400.0 && d.size[1] > 200.0 && d.size[1] < 300.0);
    assert!(d.cmds.iter().any(|c| matches!(c, Cmd::Text { text, .. } if text == "wave")));
    assert!(d.cmds.iter().any(|c| matches!(c, Cmd::Line { pts, .. } if pts.len() > 40)));
    let s = svg::to_svg(&d);
    assert!(s.starts_with("<svg") && s.contains(">wave</text>"));

    // primitives keep their styles; disks become filled polygons
    let sc = scene("Graphics[{Red, Disk[{0, 0}, 1], Blue, Thick, Circle[{3, 0}, 1]}]");
    let d = draw(&sc, None);
    assert!(d.cmds.iter().any(|c| matches!(c, Cmd::Fill { color, .. } if *color == [1.0, 0.0, 0.0, 1.0])));
    assert!(d.cmds.iter().any(|c| matches!(c, Cmd::Line { color, width, .. } if *color == [0.0, 0.0, 1.0, 1.0] && *width == 2.0)));
    // true proportions: twice as wide as high
    if let Scene::G2(g) = &sc {
        assert!(g.aspect.is_none());
    }

    // 3D: triangles for the surface and lines for the mesh
    let sc = scene("Plot3D[Sin[x + y], {x, 0, 3}, {y, 0, 3}]");
    match &sc {
        Scene::G3(g) => {
            assert_eq!(g.tris.len(), 2 * 48 * 48);
            assert!(g.lines.len() >= 30);
            assert!(g.axes);
        }
        _ => panic!("3D expected"),
    }
    let d = draw(&sc, Some([2.0, 2.0, 1.0]));
    assert!(d.cmds.iter().any(|c| matches!(c, Cmd::Mesh { .. })));
    // a list of graphics is shown side by side
    assert!(matches!(scene("{Plot[x, {x, 0, 1}], Plot[x^2, {x, 0, 1}]}"), Scene::Row(v) if v.len() == 2));
}

#[test]
fn export_svg() {
    let mut s = Session::new();
    let path = std::env::temp_dir().join("lemma_test_export.svg");
    let p = path.to_string_lossy().replace('\\', "/");
    let (res, _) = s.run(&format!("Export[\"{}\", Plot[x^2, {{x, -1, 1}}]]", p));
    assert_eq!(res, vec![p.clone()]);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("<svg") && text.trim_end().ends_with("</svg>"));
    let _ = std::fs::remove_file(&path);
    let (res, msgs) = s.run("Export[\"x.png\", Plot[x, {x, 0, 1}]]");
    assert_eq!(res, vec!["$Failed".to_string()]);
    assert!(msgs[0].starts_with("Export::fmt"));
}
