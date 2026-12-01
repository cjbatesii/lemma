//! Round six: typeset output. The boxes are checked through TeXForm (which
//! writes the same boxes as LaTeX), and the layout with approximate widths.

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

#[test]
fn tex_form() {
    let mut s = Session::new();
    s.check(&[
        ("TeXForm[Inverse[{{a, b}, {c, d}}]]", "\\left\\{\\left\\{\\frac{d}{-b\\,c+a\\,d}, -\\frac{b}{-b\\,c+a\\,d}\\right\\}, \\left\\{-\\frac{c}{-b\\,c+a\\,d}, \\frac{a}{-b\\,c+a\\,d}\\right\\}\\right\\}"),
        ("TeXForm[MatrixForm[{{1, 2}, {3, 4}}]]", "\\begin{pmatrix}1 & 2 \\\\ 3 & 4\\end{pmatrix}"),
        ("TeXForm[x^2/2 + Sqrt[x] - 1/(1 + x^2)]", "\\sqrt{x}+\\frac{x^{2}}{2}-\\frac{1}{1+x^{2}}"),
        ("TeXForm[Series[Sin[x], {x, 0, 5}]]", "x-\\frac{x^{3}}{6}+\\frac{x^{5}}{120}+{O\\left(x\\right)}^{6}"),
        ("TeXForm[Solve[x^2 + x + 1 == 0, x]]", "\\left\\{\\left\\{x\\to -\\frac{1}{2}-\\frac{i\\,\\sqrt{3}}{2}\\right\\}, \\left\\{x\\to -\\frac{1}{2}+\\frac{i\\,\\sqrt{3}}{2}\\right\\}\\right\\}"),
        ("TeXForm[E^(I Pi x) + 2^(1/3) + x^(2/3)]", "\\sqrt[3]{2}+e^{i\\,\\pi \\,x}+x^{2/3}"),
        ("TeXForm[Sin[x]^2 + Abs[y] + ArcTan[x]]", "\\left|y\\right|+{\\tan }^{-1}\\left(x\\right)+{\\sin }^{2}\\left(x\\right)"),
        ("TeXForm[Hold[Integrate[f[x], {x, 0, Infinity}]]]", "\\text{Hold}\\left(\\int_{0}^{\\infty } f\\left(x\\right)\\,dx\\right)"),
        ("TeXForm[Hold[Sum[1/n^2, {n, 1, Infinity}]]]", "\\text{Hold}\\left(\\sum_{n=1}^{\\infty } \\frac{1}{n^{2}}\\right)"),
        ("TeXForm[Hold[Limit[Sin[x]/x, x -> 0]]]", "\\text{Hold}\\left(\\lim_{x\\to 0} \\,\\frac{\\sin \\left(x\\right)}{x}\\right)"),
        ("TeXForm[x <= y]", "x\\leq y"),
        ("TeXForm[1.5*^-7]", "1.5\\times {10}^{-7}"),
        ("TeXForm[-3 x/4]", "-\\frac{3\\,x}{4}"),
        ("TeXForm[2 (1 + x)]", "2\\,\\left(1+x\\right)"),
        ("TeXForm[f'[x]]", "f'\\left(x\\right)"),
        ("TeXForm[Conjugate[z]]", "\\overline{z}"),
        ("TeXForm[\"hello world\"]", "\\text{hello world}"),
        ("TraditionalForm[Sin[x]]", "Sin[x]"),
    ]);
}

fn boxes_of(src: &str) -> Option<lemma_kernel::typeset::B> {
    let log = Rc::new(RefCell::new(Vec::new()));
    let l2 = log.clone();
    let mut k = Kernel::new(Box::new(move |o| l2.borrow_mut().push(o)));
    k.run_cell(src);
    let r = log.borrow().iter().find_map(|o| match o {
        Output::Result { boxes, .. } => Some(boxes.clone()),
        _ => None,
    });
    r.flatten().map(|b| *b)
}

#[test]
fn which_results_are_typeset() {
    // strings are shown as text; numbers and names in the math fonts
    assert!(boxes_of("12345").is_some());
    assert!(boxes_of("\"abc\"").is_none());
    assert!(boxes_of("x").is_some());
    assert!(boxes_of("InputForm[x^2]").is_none());
    assert!(boxes_of("Plot[x, {x, 0, 1}]").is_none());
    assert!(boxes_of("Pi").is_some());
    assert!(boxes_of("1/2").is_some());
    assert!(boxes_of("x^2").is_some());
}

#[test]
fn layout() {
    use lemma_kernel::typeset::layout::{layout, Approx, Item};
    let b = boxes_of("x/2").unwrap();
    let frac = layout(&b, 18.0, &mut Approx, 1000.0).unwrap();
    let b = boxes_of("x^2 + 1").unwrap();
    let flat = layout(&b, 18.0, &mut Approx, 1000.0).unwrap();
    // a fraction stands taller than a line of text, and has a bar
    assert!(frac.h > 1.5 * 18.0 && frac.h > flat.h);
    assert!(frac.items.iter().any(|i| matches!(i, Item::Line { .. })));
    // a square root draws its sign
    let b = boxes_of("Sqrt[x + 1]").unwrap();
    let r = layout(&b, 18.0, &mut Approx, 1000.0).unwrap();
    assert!(r.items.iter().any(|i| matches!(i, Item::Path { pts, .. } if pts.len() == 5)));
    // long sums break into lines that fit
    let b = boxes_of("Expand[(1 + x + y)^8]").unwrap();
    let one = layout(&b, 18.0, &mut Approx, 100000.0).unwrap();
    let wrapped = layout(&b, 18.0, &mut Approx, 500.0).unwrap();
    assert!(one.w > 500.0 && wrapped.w <= 500.0 * 1.02 && wrapped.h > 3.0 * one.h);
    // a long unbreakable number does not fit: shown as text instead
    let b = boxes_of("1/(100!)").unwrap();
    assert!(layout(&b, 18.0, &mut Approx, 300.0).is_none());
    // matrices: drawn parentheses around a grid as tall as its rows
    let b = boxes_of("MatrixForm[{{1, 2}, {3, 4}, {5, 6}}]").unwrap();
    let m = layout(&b, 18.0, &mut Approx, 1000.0).unwrap();
    assert!(m.h > 3.0 * 18.0 && m.items.iter().filter(|i| matches!(i, Item::Path { .. })).count() == 2);
}
