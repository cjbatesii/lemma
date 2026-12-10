//! The evaluator: Mathematica's standard evaluation sequence.
//!
//! An expression is rewritten repeatedly until it stops changing:
//! the head is evaluated, then the arguments (unless held), Sequence and
//! Flat arguments are spliced, Listable functions thread over lists,
//! Orderless arguments are sorted, and finally user definitions and then
//! built-in rules are tried.

use crate::builtins;
use crate::expr::{order, Expr, Normal};
use crate::format;
use crate::parse;
use crate::pattern::{has_pattern, subst, subst_with};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub mod attr {
    pub const HOLD_FIRST: u32 = 1;
    pub const HOLD_REST: u32 = 2;
    pub const HOLD_ALL: u32 = 3;
    pub const HOLD_ALL_COMPLETE: u32 = 4;
    pub const FLAT: u32 = 8;
    pub const ORDERLESS: u32 = 16;
    pub const ONE_IDENTITY: u32 = 32;
    pub const LISTABLE: u32 = 64;
    pub const PROTECTED: u32 = 128;
    pub const NUMERIC_FUNCTION: u32 = 256;
    pub const SEQUENCE_HOLD: u32 = 512;
    pub const LOCKED: u32 = 1024;
    pub const TEMPORARY: u32 = 2048;

    pub const NAMES: &[(&str, u32)] = &[
        ("Flat", FLAT),
        ("HoldAll", HOLD_ALL),
        ("HoldAllComplete", HOLD_ALL_COMPLETE),
        ("HoldFirst", HOLD_FIRST),
        ("HoldRest", HOLD_REST),
        ("Listable", LISTABLE),
        ("Locked", LOCKED),
        ("NumericFunction", NUMERIC_FUNCTION),
        ("OneIdentity", ONE_IDENTITY),
        ("Orderless", ORDERLESS),
        ("Protected", PROTECTED),
        ("SequenceHold", SEQUENCE_HOLD),
        ("Temporary", TEMPORARY),
    ];
}

/// Non-local control flow travels as the error side of a Result.
#[derive(Debug, Clone)]
pub enum Flow {
    Abort,
    Return(Expr),
    Break,
    Continue,
    Throw(Expr, Option<Expr>),
}

pub type R<T> = Result<T, Flow>;

#[derive(Clone, Debug)]
pub struct Rule {
    pub lhs: Expr,
    pub rhs: Expr,
    pub delayed: bool,
}

#[derive(Clone, Default, Debug)]
pub struct Defs {
    pub own: Option<(Expr, bool)>,
    pub down: Vec<Rc<Rule>>,
    pub sub: Vec<Rc<Rule>>,
    pub attrs: u32,
}

/// What the kernel reports while evaluating a cell.
#[derive(Clone, Debug)]
pub enum Output {
    Print(String),
    Message(String),
    /// `graphics`: the picture, when the result is graphics
    /// `boxes`: the result typeset as two-dimensional math, when that differs from the text
    /// `manipulate`: the controls, when the result is a Manipulate (the rest shows its first state)
    Result {
        line: usize,
        text: String,
        graphics: Option<Box<crate::graphics::Scene>>,
        boxes: Option<Box<crate::typeset::B>>,
        manipulate: Option<Box<crate::builtins::program::Manip>>,
    },
}

enum Step {
    Done(Expr),
    Again(Expr),
}

pub struct Kernel {
    pub defs: crate::expr::FxHashMap<Rc<str>, Defs>,
    pub line: usize,
    pub outs: HashMap<usize, Expr>,
    pub abort: Arc<AtomicBool>,
    depth: usize,
    pub recursion_limit: usize,
    pub iteration_limit: usize,
    sink: Box<dyn FnMut(Output)>,
    pub module_n: u64,
    pub rng: u64,
    /// while positive, messages are not shown (trial evaluations)
    pub quiet: u32,
    /// directory that relative file names are read from and written to
    /// (the notebook's folder; None = the working directory)
    pub dir: Option<std::path::PathBuf>,
    /// Reap collectors, innermost last: (tag, value) pairs Sow has sent
    pub sown: Vec<Vec<(Expr, Expr)>>,
    /// Trace frames while a Trace is running, and how many steps it recorded
    pub trace: Option<Vec<Vec<Expr>>>,
    pub trace_steps: usize,
    /// the next evaluation continues the current Trace frame (a rule's body)
    trace_continue: bool,
    /// Big expressions already found to be plain data (see is_data), so a
    /// million-row table is scanned once, not every time it is used. Weak, so
    /// remembering a table never keeps it alive.
    known_data: std::cell::RefCell<Vec<std::rc::Weak<Normal>>>,
    /// Options[f] defaults, and messages such as f::usage
    pub opts: HashMap<Rc<str>, Vec<Expr>>,
    pub msgs: HashMap<(Rc<str>, Rc<str>), Expr>,
    /// packages loaded by Get or Needs, and the BeginPackage/Begin stack
    pub packages: Vec<String>,
    pub contexts: Vec<String>,
    /// set by Exit[] or Quit[]: the exit code a script should end with
    pub exit_code: Option<i32>,
    /// file and line being evaluated (Get and scripts), shown with messages
    pub location: Option<(String, usize)>,
    /// running a script (lemma-console file.wl): Exit[] ends it
    pub script: bool,
}

/// Smaller score = more specific rule = tried first.
fn rule_score(lhs: &Expr) -> u32 {
    fn walk(e: &Expr, s: &mut u32) {
        if let Expr::Fn(n) = e {
            match n.head.sym_name() {
                Some("Blank") => *s += if n.args.is_empty() { 10 } else { 1 },
                Some("BlankSequence") => *s += 100,
                Some("BlankNullSequence") => *s += 200,
                _ => {}
            }
            walk(&n.head, s);
            for a in &n.args {
                walk(a, s);
            }
        }
    }
    let mut s = 0;
    walk(lhs, &mut s);
    s
}

impl Kernel {
    pub fn new(sink: Box<dyn FnMut(Output)>) -> Kernel {
        let mut k = Kernel {
            defs: Default::default(),
            line: 0,
            outs: HashMap::new(),
            abort: Arc::new(AtomicBool::new(false)),
            depth: 0,
            recursion_limit: 1024,
            iteration_limit: 4096,
            sink,
            module_n: 1,
            rng: 0x2545_F491_4F6C_DD1D,
            quiet: 0,
            dir: None,
            sown: Vec::new(),
            trace: None,
            trace_steps: 0,
            trace_continue: false,
            known_data: Default::default(),
            opts: HashMap::new(),
            msgs: HashMap::new(),
            packages: Vec::new(),
            contexts: Vec::new(),
            exit_code: None,
            location: None,
            script: false,
        };
        builtins::program::init(&mut k);
        for (name, a) in builtins::ATTRIBUTES {
            k.defs.entry(crate::expr::intern(name)).or_default().attrs = *a | attr::PROTECTED;
        }
        for name in builtins::NAMES.iter().chain(builtins::program::NAMES).chain(crate::stats::NAMES).chain(crate::stats::dates::NAMES).chain(crate::stats::sql::NAMES).chain(crate::stats::rank::NAMES).chain(crate::stats::learn::NAMES).chain(crate::stats::ts::NAMES).chain(crate::builtins::strpat::NAMES).chain(crate::stats::dist::NAMES).chain(crate::stats::tests::NAMES) {
            k.defs.entry(crate::expr::intern(name)).or_default().attrs |= attr::PROTECTED;
        }
        let i = crate::num::complex(Expr::int(0), Expr::int(1));
        k.defs.entry(crate::expr::intern("I")).or_default().own = Some((i, false));
        for (name, _) in crate::graphics::color::NAMED {
            if let Some(v) = crate::graphics::color::named_value(name) {
                k.defs.entry(crate::expr::intern(name)).or_default().own = Some((v, false));
            }
        }
        k
    }

    pub fn attrs(&self, name: &str) -> u32 {
        self.defs.get(name).map(|d| d.attrs).unwrap_or(0)
    }

    pub fn message(&mut self, sym: &str, tag: &str, text: &str) {
        if self.quiet > 0 {
            return;
        }
        let at = match &self.location {
            Some((file, line)) => format!("{}:{}: ", file, line),
            None => String::new(),
        };
        (self.sink)(Output::Message(format!("{}{}::{}: {}", at, sym, tag, text)));
    }

    pub fn print(&mut self, text: String) {
        (self.sink)(Output::Print(text));
    }

    pub fn check_abort(&self) -> R<()> {
        if self.abort.load(Ordering::Relaxed) {
            Err(Flow::Abort)
        } else {
            Ok(())
        }
    }

    // -----------------------------------------------------------------
    // Top level
    // -----------------------------------------------------------------

    /// Evaluate the text of a notebook cell (one or more lines).
    pub fn run_cell(&mut self, src: &str) {
        self.abort.store(false, Ordering::Relaxed);
        self.quiet = 0;
        let exprs = match parse::parse_program(src) {
            Ok(v) => v,
            Err(e) => {
                let near: String = src.get(e.pos.min(src.len())..).unwrap_or("").chars().take(20).collect();
                let near = near.lines().next().unwrap_or("").to_string();
                let msg = if near.is_empty() {
                    format!("{} at end of input.", e.msg)
                } else {
                    format!("{} in or before \"{}\".", e.msg, near)
                };
                self.message("Syntax", "sntx", &msg);
                return;
            }
        };
        for e in exprs {
            self.line += 1;
            let line = self.line;
            let res = self.eval_top(&e);
            if self.exit_code.is_some() {
                break;
            }
            if res.is_null() {
                continue;
            }
            self.outs.insert(line, res.clone());
            let out = self.display(line, &res);
            (self.sink)(out);
            if res.is_sym("$Aborted") {
                break;
            }
        }
    }

    /// Evaluate one top-level expression, turning stray control flow into messages.
    pub fn eval_top(&mut self, e: &Expr) -> Expr {
        self.depth = 0;
        self.sown.clear();
        self.trace = None;
        match self.eval(e) {
                Ok(v) => v,
                Err(Flow::Abort) => Expr::sym("$Aborted"),
                Err(Flow::Return(v)) => v,
                Err(Flow::Break) => {
                    self.message("Break", "nofwd", "No enclosing For, While, or Do found for Break[].");
                    Expr::call("Hold", vec![Expr::call("Break", vec![])])
                }
                Err(Flow::Continue) => {
                    self.message("Continue", "nofwd", "No enclosing For, While, or Do found for Continue[].");
                    Expr::call("Hold", vec![Expr::call("Continue", vec![])])
                }
                Err(Flow::Throw(v, _)) => {
                    self.message("Throw", "nocatch", &format!("Uncaught Throw[{}] returned to top level.", format::input_form(&v)));
                    Expr::call("Hold", vec![Expr::call("Throw", vec![v])])
                }
        }
    }

    /// A result as the notebook shows it: text, and a picture or typeset math when there is one.
    pub fn display(&mut self, line: usize, res: &Expr) -> Output {
            if res.has_head("Manipulate") {
                if let Some(o) = builtins::program::manipulate_output(self, line, res) {
                    return o;
                }
            }
            let res = res.clone();
            let text = format::output(&res);
            let graphics = if crate::graphics::build::is_graphics(&res) || res.is_list() || res.has_head("GraphicsRow") {
                self.quiet += 1;
                let g = crate::graphics::scene_of(self, &res);
                self.quiet -= 1;
                g.ok().flatten().map(Box::new)
            } else {
                None
            };
            let boxes = if graphics.is_none() && text.len() <= 6000 { crate::typeset::boxes(&res).map(Box::new) } else { None };
            Output::Result { line, text, graphics, boxes, manipulate: None }
    }

    /// Evaluate text without giving it an In/Out number (Manipulate redraws).
    pub fn preview(&mut self, src: &str) -> Output {
        self.abort.store(false, Ordering::Relaxed);
        self.quiet = 0;
        let res = match parse::parse_one(src) {
            Ok(e) => self.eval_top(&e),
            Err(e) => {
                self.message("Syntax", "sntx", &e.msg);
                Expr::sym("$Failed")
            }
        };
        self.display(0, &res)
    }

    // -----------------------------------------------------------------
    // Evaluation
    // -----------------------------------------------------------------

    pub fn eval(&mut self, e: &Expr) -> R<Expr> {
        match e {
            Expr::Int(_) | Expr::Rat(_) | Expr::Real(_) | Expr::Str(_) => return Ok(e.clone()),
            _ => {}
        }
        self.depth += 1;
        if self.depth > self.recursion_limit {
            self.depth -= 1;
            self.message("$RecursionLimit", "reclim", &format!("Recursion depth of {} exceeded.", self.recursion_limit));
            return Err(Flow::Abort);
        }
        let r = self.eval_inner(e);
        self.depth -= 1;
        r
    }

    fn eval_inner(&mut self, e: &Expr) -> R<Expr> {
        if self.trace.is_none() {
            return self.eval_steps(e);
        }
        if self.trace_continue {
            // a rule's right side: its steps belong to the same chain
            self.trace_continue = false;
            self.trace_push(e);
            return self.eval_steps(e);
        }
        // Trace: this evaluation gets its own frame, kept if anything changed
        if let Some(t) = &mut self.trace {
            t.push(Vec::new());
        }
        self.trace_push(e);
        let r = self.eval_steps(e);
        if let Some(t) = &mut self.trace {
            let frame = t.pop().unwrap_or_default();
            if frame.len() > 1 {
                if let Some(parent) = t.last_mut() {
                    parent.push(Expr::list(frame));
                }
            }
        }
        r
    }

    /// Record a form an expression took, for Trace.
    fn trace_push(&mut self, e: &Expr) {
        const MAX_STEPS: usize = 20_000;
        if let Some(t) = &mut self.trace {
            if self.trace_steps >= MAX_STEPS {
                return;
            }
            if let Some(frame) = t.last_mut() {
                let held = Expr::call("HoldForm", vec![e.clone()]);
                if frame.last() != Some(&held) {
                    frame.push(held);
                    self.trace_steps += 1;
                }
            }
        }
    }

    fn eval_steps(&mut self, e: &Expr) -> R<Expr> {
        self.check_abort()?;
        let mut cur = e.clone();
        let mut count = 0usize;
        loop {
            let next = match &cur {
                Expr::Sym(s) => match self.defs.get(s).and_then(|d| d.own.clone()) {
                    Some((v, _)) => v,
                    // symbols whose value is the current time
                    None if &**s == "Now" || &**s == "Today" => match crate::stats::dates::call(self, s, &cur) {
                        Some(Ok(Some(v))) => return Ok(v),
                        _ => return Ok(cur),
                    },
                    None => return Ok(cur),
                },
                // data (a table, say) evaluates to itself: return it without
                // rebuilding it, so a big Dataset used in a formula is not copied
                Expr::Fn(_) if self.trace.is_none() && self.is_data(&cur) => return Ok(cur),
                Expr::Fn(n) => {
                    let n = n.clone();
                    match self.eval_normal(&n)? {
                        Step::Done(x) => {
                            self.trace_push(&x);
                            return Ok(x);
                        }
                        Step::Again(x) => x,
                    }
                }
                _ => return Ok(cur),
            };
            if next == cur {
                return Ok(next);
            }
            self.trace_push(&next);
            cur = next;
            count += 1;
            if count > self.iteration_limit {
                self.message("$IterationLimit", "itlim", &format!("Iteration limit of {} exceeded.", self.iteration_limit));
                return Ok(Expr::call("Hold", vec![cur]));
            }
            if cur.is_atom() && !matches!(cur, Expr::Sym(_)) {
                return Ok(cur);
            }
            self.check_abort()?;
        }
    }

    /// Is `e` plain data that evaluation would return unchanged: lists,
    /// associations with distinct keys, rules, Missing, Dataset and normalized
    /// dates, holding numbers, strings and symbols that have no value? The
    /// scan allocates nothing and stops at the first thing that is not data.
    fn is_data(&self, e: &Expr) -> bool {
        const HEADS: [&str; 6] = ["List", "Association", "Rule", "Missing", "Dataset", "DateObject"];
        // a definition for one of these heads could change what they do
        if HEADS.iter().any(|h| self.defs.get(*h).is_some_and(|d| !d.down.is_empty() || !d.sub.is_empty())) {
            return false;
        }
        // tables are shallow; deeply nested lists take the ordinary route, so
        // the scan is never repeated level after level of a deep nest
        const MAX_DEPTH: usize = 64;
        // symbols in the data could be given values later; the only ones a
        // remembered table may hold are True and False, checked here
        let constants_plain = ["True", "False"].iter().all(|s| self.defs.get(*s).is_none_or(|d| d.own.is_none()));
        if let Expr::Fn(top) = e {
            if constants_plain && self.known_data.borrow().iter().any(|w| std::ptr::eq(w.as_ptr(), Rc::as_ptr(top))) {
                return true;
            }
        }
        // the scan below, counting what it visits
        const REMEMBER: usize = 20_000;
        let mut visited = 0usize;
        let mut only_constants = true;
        let mut stack = vec![(e, 0usize)];
        while let Some((x, depth)) = stack.pop() {
            visited += 1;
            if depth > MAX_DEPTH {
                return false;
            }
            match x {
                Expr::Int(_) | Expr::Rat(_) | Expr::Real(_) | Expr::Complex(_) | Expr::Str(_) => {}
                Expr::Sym(s) => {
                    if self.defs.get(s).is_some_and(|d| d.own.is_some()) || &**s == "Now" || &**s == "Today" {
                        return false;
                    }
                    only_constants &= &**s == "True" || &**s == "False";
                }
                Expr::Fn(n) => {
                    let h = match n.head.sym_name() {
                        Some(h) => h,
                        None => return false,
                    };
                    match h {
                        "List" | "Missing" => {}
                        "Rule" if n.args.len() == 2 => {}
                        "Dataset" if n.args.len() == 1 => {}
                        "DateObject" => {
                            if !crate::stats::dates::is_normal(x) {
                                return false;
                            }
                            continue;
                        }
                        "Association" => {
                            if !n.args.iter().all(|r| r.has_head("Rule") && r.args().len() == 2) || !distinct_keys(&n.args) {
                                return false;
                            }
                        }
                        _ => return false,
                    }
                    stack.extend(n.args.iter().map(|a| (a, depth + 1)));
                }
            }
        }
        if let Expr::Fn(top) = e {
            if visited >= REMEMBER && only_constants && constants_plain {
                let mut known = self.known_data.borrow_mut();
                known.retain(|w| w.strong_count() > 0);
                if known.len() >= 16 {
                    known.remove(0);
                }
                known.push(Rc::downgrade(top));
            }
        }
        true
    }

    fn eval_normal(&mut self, n: &Normal) -> R<Step> {
        let head = self.eval(&n.head)?;
        let (attrs, hname) = match &head {
            Expr::Sym(s) => (self.attrs(s), Some(s.clone())),
            _ => (0, None),
        };
        let mut args = Vec::with_capacity(n.args.len());
        let mut unevaluated = false;
        let complete = attrs & attr::HOLD_ALL_COMPLETE != 0;
        for (i, a) in n.args.iter().enumerate() {
            let hold = complete || if i == 0 { attrs & attr::HOLD_FIRST != 0 } else { attrs & attr::HOLD_REST != 0 };
            if hold {
                if !complete && a.has_head("Evaluate") && a.args().len() == 1 {
                    args.push(self.eval(&a.args()[0])?);
                } else {
                    args.push(a.clone());
                }
            } else if a.has_head("Unevaluated") && a.args().len() == 1 {
                // passed as it is; the wrapper comes back if nothing applies
                args.push(a.args()[0].clone());
                unevaluated = true;
            } else {
                args.push(self.eval(a)?);
            }
        }
        let restore = if unevaluated {
            Some(Expr::new(head.clone(), args.iter().zip(&n.args).map(|(x, orig)| if orig.has_head("Unevaluated") { orig.clone() } else { x.clone() }).collect()))
        } else {
            None
        };
        if !complete && attrs & attr::SEQUENCE_HOLD == 0 && args.iter().any(|a| a.has_head("Sequence")) {
            let mut v = Vec::with_capacity(args.len());
            for a in args {
                if a.has_head("Sequence") {
                    v.extend(a.args().iter().cloned());
                } else {
                    v.push(a);
                }
            }
            args = v;
        }
        if attrs & attr::FLAT != 0 && args.iter().any(|a| matches!(a, Expr::Fn(x) if x.head == head)) {
            let mut v = Vec::with_capacity(args.len());
            for a in args {
                match &a {
                    Expr::Fn(x) if x.head == head => v.extend(x.args.iter().cloned()),
                    _ => v.push(a),
                }
            }
            args = v;
        }
        if attrs & attr::LISTABLE != 0 && args.iter().any(|a| a.is_list()) {
            if let Some(t) = self.thread_listable(&head, &args) {
                return Ok(Step::Again(t));
            }
        }
        // <|a -> 1|> + <|a -> 2|> is <|a -> 3|>: Listable functions thread over
        // the values of associations with the same keys, so Mean of a Dataset works
        if attrs & attr::LISTABLE != 0 && args.iter().any(|a| a.has_head("Association")) {
            if let Some(t) = thread_assoc(&head, &args) {
                return Ok(Step::Again(t));
            }
        }
        if attrs & attr::ORDERLESS != 0 {
            args.sort_by(order);
        }
        let new = Expr::new(head.clone(), args);
        if self.trace.is_some() {
            // the arguments' evaluations are recorded above the new form,
            // which replaces the original (as in Mathematica)
            let orig = Expr::call("HoldForm", vec![Expr::new(n.head.clone(), n.args.clone())]);
            let held = Expr::call("HoldForm", vec![new.clone()]);
            if held != orig {
                if let Some(frame) = self.trace.as_mut().and_then(|t| t.last_mut()) {
                    if frame.first() == Some(&orig) {
                        frame.remove(0);
                    }
                }
                self.trace_push(&new);
            }
        }
        if let Some(name) = hname {
            if let Some(v) = self.apply_defs(&name, &new, false)? {
                return Ok(Step::Done(v));
            }
            if let Some(r) = builtins::call(self, &name, &new)? {
                if r != new {
                    return Ok(Step::Again(r));
                }
            }
        } else if head.has_head("Derivative") {
            if let Some(r) = crate::algebra::calculus::derivative(self, &head, new.args())? {
                return Ok(Step::Again(r));
            }
        } else if head.has_head("Function") {
            let r = self.apply_function(&head, new.args())?;
            return Ok(Step::Again(r));
        } else if let Some(r) = crate::ode::interp::apply(self, &head, new.args())? {
            return Ok(Step::Done(r));
        } else if let Some(r) = crate::stats::assoc::apply(self, &head, new.args())? {
            return Ok(Step::Again(r));
        } else if let Some(sym) = innermost_symbol(&head) {
            if let Some(v) = self.apply_defs(&sym, &new, true)? {
                return Ok(Step::Done(v));
            }
        }
        Ok(Step::Done(restore.unwrap_or(new)))
    }

    fn thread_listable(&mut self, head: &Expr, args: &[Expr]) -> Option<Expr> {
        let mut len = None;
        for a in args {
            if a.is_list() {
                let l = a.args().len();
                match len {
                    None => len = Some(l),
                    Some(x) if x != l => {
                        self.message("Thread", "tdlen", "Objects of unequal length cannot be combined.");
                        return None;
                    }
                    _ => {}
                }
            }
        }
        let len = len?;
        let items = (0..len)
            .map(|i| {
                let v = args.iter().map(|a| if a.is_list() { a.args()[i].clone() } else { a.clone() }).collect();
                Expr::new(head.clone(), v)
            })
            .collect();
        Some(Expr::list(items))
    }

    /// Try user definitions for `name` (down values, or sub values for f[a][b]).
    fn apply_defs(&mut self, name: &Rc<str>, e: &Expr, sub: bool) -> R<Option<Expr>> {
        let rules: Vec<Rc<Rule>> = match self.defs.get(name) {
            Some(d) => {
                let r = if sub { &d.sub } else { &d.down };
                if r.is_empty() {
                    return Ok(None);
                }
                r.clone()
            }
            None => return Ok(None),
        };
        for rule in rules {
            let mut body = None;
            let rhs = &rule.rhs;
            let delayed = rule.delayed;
            let with_opts = rule.lhs.contains_sym("OptionsPattern");
            self.m(&rule.lhs, e, &mut Vec::new(), &mut |kk, bb| {
                // OptionValue[name] in the body reads the options this call matched
                let fill = |x: Expr| {
                    if with_opts {
                        let opts = crate::pattern::lookup(bb, crate::pattern::OPTS_BIND).cloned().unwrap_or_else(|| Expr::list(vec![]));
                        fill_option_values(&x, name, &opts)
                    } else {
                        x
                    }
                };
                if delayed && rhs.has_head("Condition") && rhs.args().len() == 2 {
                    let t = fill(subst(&rhs.args()[1], bb));
                    if !kk.eval(&t)?.is_true() {
                        return Ok(false);
                    }
                    body = Some(fill(subst(&rhs.args()[0], bb)));
                } else {
                    body = Some(fill(subst(rhs, bb)));
                }
                Ok(true)
            })?;
            if let Some(b) = body {
                if self.trace.is_some() && !b.is_atom() {
                    self.trace_continue = true;
                }
                return match self.eval(&b) {
                    Ok(v) => Ok(Some(v)),
                    Err(Flow::Return(v)) => Ok(Some(v)),
                    Err(f) => Err(f),
                };
            }
        }
        Ok(None)
    }

    /// Apply a pure function to arguments (returns the unevaluated body).
    pub fn apply_function(&mut self, f: &Expr, args: &[Expr]) -> R<Expr> {
        let fa = f.args();
        if fa.is_empty() {
            return Ok(Expr::new(f.clone(), args.to_vec()));
        }
        if fa.len() == 1 || fa[0].is_null() {
            let body = if fa.len() == 1 { &fa[0] } else { &fa[1] };
            let mut missing = false;
            let r = subst_slots(body, args, f, &mut missing);
            if missing {
                self.message("Function", "slotn", "Slot number exceeds the number of arguments.");
            }
            return Ok(r);
        }
        let params: Vec<Rc<str>> = if let Expr::Sym(s) = &fa[0] {
            vec![s.clone()]
        } else {
            fa[0]
                .args()
                .iter()
                .filter_map(|p| match p {
                    Expr::Sym(s) => Some(s.clone()),
                    _ => None,
                })
                .collect()
        };
        if args.len() < params.len() {
            self.message("Function", "fpct", "Too few arguments given to the function.");
            return Ok(Expr::new(f.clone(), args.to_vec()));
        }
        let b: crate::pattern::Binds = params.into_iter().zip(args.iter().cloned()).collect();
        Ok(subst(&fa[1], &b))
    }

    /// Evaluate `f[args...]` for an arbitrary head.
    /// A file name, relative to the notebook's folder when one is set.
    pub fn resolve_path(&self, name: &str) -> std::path::PathBuf {
        let p = std::path::PathBuf::from(name);
        match &self.dir {
            Some(d) if p.is_relative() => d.join(p),
            _ => p,
        }
    }

    pub fn apply(&mut self, f: &Expr, args: Vec<Expr>) -> R<Expr> {
        self.eval(&Expr::new(f.clone(), args))
    }

    // -----------------------------------------------------------------
    // Assignment
    // -----------------------------------------------------------------

    fn protected(&mut self, name: &str, who: &str) -> bool {
        if self.attrs(name) & attr::PROTECTED != 0 {
            self.message(who, "wrsym", &format!("Symbol {} is Protected.", name));
            true
        } else {
            false
        }
    }

    /// Set (`delayed` = false, rhs already evaluated) or SetDelayed.
    pub fn assign(&mut self, lhs: &Expr, rhs: Expr, delayed: bool) -> R<bool> {
        let who = if delayed { "SetDelayed" } else { "Set" };
        if builtins::program::assign_special(self, lhs, &rhs)? {
            return Ok(true);
        }
        match lhs {
            Expr::Sym(s) => {
                if self.protected(s, who) {
                    return Ok(false);
                }
                self.defs.entry(s.clone()).or_default().own = Some((rhs, delayed));
                Ok(true)
            }
            Expr::Fn(n) => {
                if lhs.is_list() && !delayed {
                    if rhs.is_list() && rhs.args().len() == n.args.len() {
                        for (l, r) in n.args.iter().zip(rhs.args()) {
                            self.assign(l, r.clone(), false)?;
                        }
                        return Ok(true);
                    }
                    self.message("Set", "shape", "Lists are not the same shape.");
                    return Ok(false);
                }
                if lhs.has_head("Part") && !n.args.is_empty() {
                    return self.assign_part(lhs, rhs);
                }
                // assoc[key] = value changes or adds the key of an association variable
                if let (Expr::Sym(s), 1, false) = (&n.head, n.args.len(), delayed) {
                    if let Some((cur, false)) = self.defs.get(s).and_then(|d| d.own.clone()) {
                        if cur.has_head("Association") && !self.protected(s, who) {
                            let key = self.eval(&n.args[0])?;
                            let key = if key.has_head("Key") && key.args().len() == 1 { key.args()[0].clone() } else { key };
                            let mut rules = cur.args().to_vec();
                            let new = Expr::call("Rule", vec![key.clone(), rhs]);
                            match rules.iter().position(|r| r.args().first() == Some(&key)) {
                                Some(i) => rules[i] = new,
                                None => rules.push(new),
                            }
                            self.defs.entry(s.clone()).or_default().own = Some((Expr::call("Association", rules), false));
                            return Ok(true);
                        }
                    }
                }
                let (lhs, hp) = if lhs.has_head("HoldPattern") && n.args.len() == 1 {
                    (n.args[0].clone(), true)
                } else {
                    (lhs.clone(), false)
                };
                let ln = match &lhs {
                    Expr::Fn(x) => x.clone(),
                    _ => return self.assign(&lhs, rhs, delayed),
                };
                let (sym, sub) = match &ln.head {
                    Expr::Sym(s) => (s.clone(), false),
                    h => match innermost_symbol(h) {
                        Some(s) => (s, true),
                        None => {
                            self.message(who, "setraw", "Cannot assign to raw object.");
                            return Ok(false);
                        }
                    },
                };
                if self.protected(&sym, who) {
                    return Ok(false);
                }
                // evaluate the arguments of the left side (not the head)
                let lhs = if hp || sub {
                    lhs.clone()
                } else {
                    let a = self.attrs(&sym);
                    let mut args = Vec::new();
                    for (i, x) in ln.args.iter().enumerate() {
                        let hold = a & attr::HOLD_ALL_COMPLETE != 0
                            || if i == 0 { a & attr::HOLD_FIRST != 0 } else { a & attr::HOLD_REST != 0 };
                        if hold || has_pattern(x) {
                            args.push(x.clone());
                        } else {
                            args.push(self.eval(x)?);
                        }
                    }
                    Expr::new(ln.head.clone(), args)
                };
                // f[x_] := a /; x > 0 and f[x_] := b /; x < 0 are different rules
                let cond = |r: &Expr, d: bool| if d && r.has_head("Condition") && r.args().len() == 2 { Some(r.args()[1].clone()) } else { None };
                let new_cond = cond(&rhs, delayed);
                let rule = Rc::new(Rule { lhs: lhs.clone(), rhs, delayed });
                let d = self.defs.entry(sym).or_default();
                let list = if sub { &mut d.sub } else { &mut d.down };
                if let Some(pos) = list.iter().position(|r| r.lhs == lhs && cond(&r.rhs, r.delayed) == new_cond) {
                    list[pos] = rule;
                } else {
                    let score = rule_score(&lhs);
                    let pos = list.iter().position(|r| rule_score(&r.lhs) > score).unwrap_or(list.len());
                    list.insert(pos, rule);
                }
                Ok(true)
            }
            _ => {
                self.message(who, "setraw", &format!("Cannot assign to raw object {}.", format::input_form(lhs)));
                Ok(false)
            }
        }
    }

    fn assign_part(&mut self, lhs: &Expr, rhs: Expr) -> R<bool> {
        let var = &lhs.args()[0];
        let name = match var {
            Expr::Sym(s) => s.clone(),
            _ => {
                self.message("Set", "setps", "Part assignment requires a symbol.");
                return Ok(false);
            }
        };
        let cur = match self.defs.get(&name).and_then(|d| d.own.clone()) {
            Some((v, _)) => self.eval(&v)?,
            None => {
                self.message("Set", "noval", &format!("Symbol {} in part assignment does not have an immediate value.", name));
                return Ok(false);
            }
        };
        let mut idx = Vec::new();
        for a in &lhs.args()[1..] {
            idx.push(self.eval(a)?);
        }
        match builtins::lists::set_part(&cur, &idx, &rhs) {
            Some(v) => {
                self.defs.entry(name).or_default().own = Some((v, false));
                Ok(true)
            }
            None => {
                self.message("Set", "partw", "Part specification is longer than depth of object.");
                Ok(false)
            }
        }
    }

    // -----------------------------------------------------------------
    // Scoping
    // -----------------------------------------------------------------

    fn local_specs(&mut self, spec: &Expr, who: &str) -> Option<Vec<(Rc<str>, Option<Expr>)>> {
        if !spec.is_list() {
            self.message(who, "lvlist", "Local variable specification is not a List.");
            return None;
        }
        let mut v = Vec::new();
        for s in spec.args() {
            match s {
                Expr::Sym(n) => v.push((n.clone(), None)),
                _ if (s.has_head("Set") || s.has_head("SetDelayed")) && s.args().len() == 2 => match &s.args()[0] {
                    Expr::Sym(n) => v.push((n.clone(), Some(s.args()[1].clone()))),
                    _ => {
                        self.message(who, "lvsym", "Local variable is not a symbol.");
                        return None;
                    }
                },
                _ => {
                    self.message(who, "lvset", "Local variable specification is not valid.");
                    return None;
                }
            }
        }
        Some(v)
    }

    pub fn module(&mut self, spec: &Expr, body: &Expr) -> R<Option<Expr>> {
        let vars = match self.local_specs(spec, "Module") {
            Some(v) => v,
            None => return Ok(None),
        };
        let n = self.module_n;
        self.module_n += 1;
        let mut map: HashMap<Rc<str>, Expr> = HashMap::new();
        let mut inits = Vec::new();
        for (name, init) in &vars {
            let local = crate::expr::intern(&format!("{}${}", name, n));
            map.insert(name.clone(), Expr::Sym(local.clone()));
            if let Some(i) = init {
                inits.push((local, self.eval(i)?));
            }
        }
        for (l, v) in inits {
            let d = self.defs.entry(l).or_default();
            d.own = Some((v, false));
            d.attrs |= attr::TEMPORARY;
        }
        let body = subst_with(body, &|s| map.get(s).cloned());
        let r = self.eval(&body);
        // locals that escape in the result survive; the rest are removed
        for v in map.values() {
            let name = v.sym_name().unwrap().to_string();
            let still_used = match &r {
                Ok(x) | Err(Flow::Return(x)) | Err(Flow::Throw(x, _)) => x.contains_sym(&name),
                _ => false,
            };
            if !still_used {
                self.defs.remove(name.as_str());
            }
        }
        r.map(Some)
    }

    pub fn with(&mut self, spec: &Expr, body: &Expr) -> R<Option<Expr>> {
        let vars = match self.local_specs(spec, "With") {
            Some(v) => v,
            None => return Ok(None),
        };
        let mut b = Vec::new();
        for (name, init) in vars {
            let v = match init {
                Some(i) => self.eval(&i)?,
                None => {
                    self.message("With", "lvset", "With requires initial values.");
                    return Ok(None);
                }
            };
            b.push((name, v));
        }
        Ok(Some(subst(body, &b)))
    }

    pub fn block(&mut self, spec: &Expr, body: &Expr) -> R<Option<Expr>> {
        let vars = match self.local_specs(spec, "Block") {
            Some(v) => v,
            None => return Ok(None),
        };
        let mut saved = Vec::new();
        let mut inits = Vec::new();
        for (name, init) in &vars {
            if let Some(i) = init {
                inits.push((name.clone(), self.eval(i)?));
            }
        }
        for (name, _) in &vars {
            let old = self.defs.get(name).cloned();
            let attrs = old.as_ref().map(|d| d.attrs).unwrap_or(0);
            self.defs.insert(name.clone(), Defs { attrs, ..Default::default() });
            saved.push((name.clone(), old));
        }
        for (name, v) in inits {
            self.defs.get_mut(&name).unwrap().own = Some((v, false));
        }
        let r = self.eval(body);
        for (name, old) in saved {
            match old {
                Some(d) => {
                    self.defs.insert(name, d);
                }
                None => {
                    self.defs.remove(&name);
                }
            }
        }
        r.map(Some)
    }

    /// Temporarily give `var` the value `v` while running `f` (Block-style).
    pub fn with_var<T>(&mut self, var: &Rc<str>, v: Expr, f: &mut dyn FnMut(&mut Kernel) -> R<T>) -> R<T> {
        let old = self.defs.get(var).and_then(|d| d.own.clone());
        self.defs.entry(var.clone()).or_default().own = Some((v, false));
        let r = f(self);
        if let Some(d) = self.defs.get_mut(var) {
            d.own = old;
        }
        r
    }

    /// Run `f` once for each value of an iterator specification.
    /// Returns Ok(false) if the specification is invalid.
    /// Run `f` once per step of an iterator spec. `max` is the most steps allowed
    /// (Table passes how many elements it may still build); past it `who::toolong`.
    pub fn iterate(&mut self, who: &str, spec: &Expr, max: i64, f: &mut dyn FnMut(&mut Kernel) -> R<bool>) -> R<bool> {
        let over = |k: &mut Kernel, n: i64| {
            if n > max {
                k.message(who, "toolong", "That is too many elements.");
                true
            } else {
                false
            }
        };
        // {n} or n: repeat n times
        let simple = if spec.is_list() && spec.args().len() == 1 {
            Some(&spec.args()[0])
        } else if !spec.is_list() {
            Some(spec)
        } else {
            None
        };
        if let Some(n) = simple {
            let n = self.eval(n)?;
            let count = match crate::num::floor(&n) {
                Some(c) if n.is_number() => c,
                _ => {
                    self.message(who, "iterb", "Iterator does not have appropriate bounds.");
                    return Ok(false);
                }
            };
            let count = crate::num::ib_to_i64(&count).unwrap_or(if count > crate::num::ib(0) { i64::MAX } else { 0 });
            if over(self, count) {
                return Ok(false);
            }
            for _ in 0..count.max(0) {
                self.check_abort()?;
                if !f(self)? {
                    break;
                }
            }
            return Ok(true);
        }
        let a = spec.args();
        if a.is_empty() {
            self.message(who, "iterb", "Iterator does not have appropriate bounds.");
            return Ok(false);
        }
        let var = match &a[0] {
            Expr::Sym(s) => s.clone(),
            _ => {
                self.message(who, "itraw", "Raw object cannot be used as an iterator.");
                return Ok(false);
            }
        };
        if a.len() == 2 {
            let r = self.eval(&a[1])?;
            if r.is_list() {
                if over(self, r.args().len() as i64) {
                    return Ok(false);
                }
                for v in r.args().to_vec() {
                    self.check_abort()?;
                    if !self.with_var(&var, v, &mut |k| f(k))? {
                        break;
                    }
                }
                return Ok(true);
            }
        }
        let (min, max, step) = match a.len() {
            2 => (Expr::int(1), self.eval(&a[1])?, Expr::int(1)),
            3 => (self.eval(&a[1])?, self.eval(&a[2])?, Expr::int(1)),
            4 => (self.eval(&a[1])?, self.eval(&a[2])?, self.eval(&a[3])?),
            _ => {
                self.message(who, "iterb", "Iterator does not have appropriate bounds.");
                return Ok(false);
            }
        };
        // number of steps: Floor[(max - min)/step] + 1
        let span = self.eval(&Expr::call(
            "Times",
            vec![
                Expr::call("Plus", vec![max.clone(), Expr::call("Times", vec![Expr::int(-1), min.clone()])]),
                Expr::call("Power", vec![step.clone(), Expr::int(-1)]),
            ],
        ))?;
        let span = if span.is_number() { span } else { builtins::arith::to_numeric(self, &span)? };
        let count = match crate::num::floor(&span) {
            Some(c) if span.is_number() => crate::num::ib_to_i64(&c).map_or(if c > crate::num::ib(0) { i64::MAX } else { -1 }, |c| c.saturating_add(1)),
            _ => {
                self.message(who, "iterb", "Iterator does not have appropriate bounds.");
                return Ok(false);
            }
        };
        if over(self, count) {
            return Ok(false);
        }
        let numeric = min.is_number() && step.is_number();
        let mut v = min.clone();
        for i in 0..count.max(0) {
            self.check_abort()?;
            if i > 0 {
                v = if numeric { crate::num::add(&v, &step) } else { self.eval(&Expr::call("Plus", vec![v.clone(), step.clone()]))? };
            }
            if !self.with_var(&var, v.clone(), &mut |k| f(k))? {
                break;
            }
        }
        Ok(true)
    }

    /// Evaluate without showing messages.
    pub fn eval_quiet(&mut self, e: &Expr) -> R<Expr> {
        self.quiet += 1;
        let r = self.eval(e);
        self.quiet -= 1;
        r
    }

    pub fn random_u64(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

/// OptionValue[name] -> OptionValue[f, {options given}, name], inside the body of a
/// definition of f whose left side has OptionsPattern[].
fn fill_option_values(e: &Expr, f: &Rc<str>, opts: &Expr) -> Expr {
    match e {
        Expr::Fn(n) => {
            if e.has_head("OptionValue") && n.args.len() == 1 {
                return Expr::call("OptionValue", vec![Expr::Sym(f.clone()), opts.clone(), n.args[0].clone()]);
            }
            let h = fill_option_values(&n.head, f, opts);
            Expr::new(h, n.args.iter().map(|a| fill_option_values(a, f, opts)).collect())
        }
        _ => e.clone(),
    }
}

/// head[<|k1 -> a1, ...|>, x, <|k1 -> b1, ...|>] -> <|k1 -> head[a1, x, b1], ...|>
/// when every association has the same keys (in any order); None otherwise.
/// Are the keys of these rules all different?
fn distinct_keys(rules: &[Expr]) -> bool {
    if rules.len() < 2 {
        return true;
    }
    let mut seen: std::collections::HashSet<&Expr, crate::expr::FxBuild> = Default::default();
    rules.iter().all(|r| seen.insert(&r.args()[0]))
}

fn thread_assoc(head: &Expr, args: &[Expr]) -> Option<Expr> {
    let pairs = |e: &Expr| -> Option<Vec<(Expr, Expr)>> {
        e.args().iter().map(|r| if r.args().len() == 2 { Some((r.args()[0].clone(), r.args()[1].clone())) } else { None }).collect()
    };
    let first = args.iter().find(|a| a.has_head("Association"))?;
    let keys: Vec<Expr> = pairs(first)?.into_iter().map(|(k, _)| k).collect();
    let mut tables = Vec::new();
    for a in args {
        if a.has_head("Association") {
            let p = pairs(a)?;
            if p.len() != keys.len() || !keys.iter().all(|k| p.iter().any(|(q, _)| q == k)) {
                return None;
            }
            tables.push(Some(p));
        } else {
            tables.push(None);
        }
    }
    let rules = keys
        .iter()
        .map(|k| {
            let vals = args
                .iter()
                .zip(&tables)
                .map(|(a, t)| match t {
                    Some(p) => p.iter().find(|(q, _)| q == k).map(|(_, v)| v.clone()).unwrap(),
                    None => a.clone(),
                })
                .collect();
            Expr::new(Expr::sym("Rule"), vec![k.clone(), Expr::new(head.clone(), vals)])
        })
        .collect();
    Some(Expr::new(Expr::sym("Association"), rules))
}

fn innermost_symbol(e: &Expr) -> Option<Rc<str>> {
    match e {
        Expr::Sym(s) => Some(s.clone()),
        Expr::Fn(n) => innermost_symbol(&n.head),
        _ => None,
    }
}

/// Replace #n / ## in a pure-function body, not entering nested functions.
fn subst_slots(e: &Expr, args: &[Expr], f: &Expr, missing: &mut bool) -> Expr {
    match e {
        Expr::Fn(n) => {
            match n.head.sym_name() {
                Some("Slot") if n.args.len() == 1 => {
                    if let Expr::Str(_) = &n.args[0] {
                        // #name = #1["name"]
                        return match args.first() {
                            Some(v) => Expr::new(v.clone(), vec![n.args[0].clone()]),
                            None => {
                                *missing = true;
                                e.clone()
                            }
                        };
                    }
                    if let Some(i) = n.args[0].as_i64() {
                        if i == 0 {
                            return f.clone();
                        }
                        return match args.get(i as usize - 1) {
                            Some(v) => v.clone(),
                            None => {
                                *missing = true;
                                e.clone()
                            }
                        };
                    }
                }
                Some("SlotSequence") if n.args.len() == 1 => {
                    if let Some(i) = n.args[0].as_i64() {
                        let from = (i as usize).saturating_sub(1).min(args.len());
                        return Expr::call("Sequence", args[from..].to_vec());
                    }
                }
                Some("Function") => return e.clone(),
                _ => {}
            }
            let h = subst_slots(&n.head, args, f, missing);
            let a = n.args.iter().map(|x| subst_slots(x, args, f, missing)).collect();
            Expr::new(h, a)
        }
        _ => e.clone(),
    }
}
