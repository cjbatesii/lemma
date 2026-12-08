//! Wolfram-style input syntax: tokenizer and precedence-climbing parser.

use crate::expr::Expr;
use crate::num::IBig;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Int(String),
    Real(f64),
    Str(String),
    Ident(String),
    /// name, number of underscores, head, trailing dot (x_.)
    Blank(Option<String>, u8, Option<String>, bool),
    Slot(usize),
    SlotSeq(usize),
    Out(i64), // 0 = %, -k = %%..., k = %k
    Op(&'static str),
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    LPart,
    RPart,
    /// <| and |>
    LAssoc,
    RAssoc,
    /// #name
    SlotName(String),
    /// f' and f'': number of primes
    Primes(usize),
    Comma,
    Newline,
    Eof,
}

#[derive(Debug)]
pub struct SyntaxError {
    pub msg: String,
    pub pos: usize,
}

const OPS: &[&str] = &[
    "...", "===", "=!=", "//.", "@@@", "::", "<<", "..", ":=", ":>", "->", "/.", "//", "/@", "@@", "==", "!=", "<=", ">=", "&&",
    "||", "~~", "++", "--", "+=", "-=", "*=", "/=", "<>", "=.", "/;", ";;", "+", "-", "*", "/", "^", "=", "<",
    ">", "!", "&", ";", ".", "@", "?", "|", ":",
];

struct Lexer<'a> {
    src: &'a [u8],
    text: &'a str,
    pos: usize,
    stack: Vec<u8>, // b'(' b'{' b'[' b'P' (part)
}

fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'$' || c >= 0x80
}
fn is_ident_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'$' || c == b'`' || c >= 0x80
}

impl<'a> Lexer<'a> {
    fn peek(&self, k: usize) -> u8 {
        *self.src.get(self.pos + k).unwrap_or(&0)
    }

    fn err(&self, msg: &str) -> SyntaxError {
        SyntaxError { msg: msg.to_string(), pos: self.pos }
    }

    /// Skip blanks and comments; true if a newline was crossed at depth 0.
    fn skip_ws(&mut self) -> Result<bool, SyntaxError> {
        let mut nl = false;
        loop {
            let c = self.peek(0);
            if c == b'\n' {
                if self.stack.is_empty() {
                    nl = true;
                }
                self.pos += 1;
            } else if c == b' ' || c == b'\t' || c == b'\r' {
                self.pos += 1;
            } else if c == b'(' && self.peek(1) == b'*' {
                let mut depth = 0;
                loop {
                    if self.pos >= self.src.len() {
                        return Err(self.err("unterminated comment"));
                    }
                    if self.peek(0) == b'(' && self.peek(1) == b'*' {
                        depth += 1;
                        self.pos += 2;
                    } else if self.peek(0) == b'*' && self.peek(1) == b')' {
                        depth -= 1;
                        self.pos += 2;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        self.pos += 1;
                    }
                }
            } else {
                return Ok(nl);
            }
        }
    }

    fn ident(&mut self) -> String {
        let s = self.pos;
        while is_ident_char(self.peek(0)) {
            self.pos += 1;
        }
        self.text[s..self.pos].to_string()
    }

    fn blank_after(&mut self, name: Option<String>) -> Tok {
        let mut n = 0u8;
        while self.peek(0) == b'_' && n < 3 {
            n += 1;
            self.pos += 1;
        }
        let mut head = None;
        let mut dot = false;
        if is_ident_start(self.peek(0)) {
            head = Some(self.ident());
        } else if n == 1 && self.peek(0) == b'.' && !self.peek(1).is_ascii_digit() && self.peek(1) != b'.' {
            dot = true;
            self.pos += 1;
        }
        Tok::Blank(name, n, head, dot)
    }

    fn number(&mut self) -> Result<Tok, SyntaxError> {
        let s = self.pos;
        while self.peek(0).is_ascii_digit() {
            self.pos += 1;
        }
        let mut real = false;
        if self.peek(0) == b'.' && self.peek(1) != b'.' {
            real = true;
            self.pos += 1;
            while self.peek(0).is_ascii_digit() {
                self.pos += 1;
            }
        }
        let mant = &self.text[s..self.pos];
        let mut exp: Option<i64> = None;
        if self.peek(0) == b'*' && self.peek(1) == b'^' {
            let save = self.pos;
            self.pos += 2;
            let es = self.pos;
            if self.peek(0) == b'-' || self.peek(0) == b'+' {
                self.pos += 1;
            }
            while self.peek(0).is_ascii_digit() {
                self.pos += 1;
            }
            match self.text[es..self.pos].parse::<i64>() {
                Ok(v) => exp = Some(v),
                Err(_) => self.pos = save,
            }
        }
        if real {
            let m: f64 = mant.parse().map_err(|_| self.err("bad number"))?;
            return Ok(Tok::Real(m * 10f64.powi(exp.unwrap_or(0) as i32)));
        }
        if let Some(e) = exp {
            // integer with *^ exponent: exact when the exponent is non-negative
            if e >= 0 {
                let mut digits = mant.to_string();
                digits.push_str(&"0".repeat(e as usize));
                return Ok(Tok::Int(digits));
            }
            let m: f64 = mant.parse().unwrap_or(0.0);
            return Ok(Tok::Real(m * 10f64.powi(e as i32)));
        }
        Ok(Tok::Int(mant.to_string()))
    }

    fn string(&mut self) -> Result<Tok, SyntaxError> {
        self.pos += 1;
        let mut out = String::new();
        loop {
            if self.pos >= self.src.len() {
                return Err(self.err("unterminated string"));
            }
            let c = self.peek(0);
            if c == b'"' {
                self.pos += 1;
                break;
            }
            if c == b'\\' {
                let d = self.peek(1);
                self.pos += 2;
                match d {
                    // a backslash at the end of a line continues the string
                    b'\n' => {}
                    b'\r' if self.peek(0) == b'\n' => self.pos += 1,
                    b'n' => out.push('\n'),
                    b't' => out.push('\t'),
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    _ => {
                        out.push('\\');
                        out.push(d as char);
                    }
                }
                continue;
            }
            let ch = self.text[self.pos..].chars().next().unwrap();
            out.push(ch);
            self.pos += ch.len_utf8();
        }
        Ok(Tok::Str(out))
    }

    fn digits(&mut self) -> Option<usize> {
        let s = self.pos;
        while self.peek(0).is_ascii_digit() {
            self.pos += 1;
        }
        if s == self.pos {
            None
        } else {
            self.text[s..self.pos].parse().ok()
        }
    }

    fn next(&mut self) -> Result<(Tok, usize), SyntaxError> {
        if self.skip_ws()? {
            return Ok((Tok::Newline, self.pos));
        }
        let start = self.pos;
        let c = self.peek(0);
        if c == 0 {
            return Ok((Tok::Eof, start));
        }
        let t = if c.is_ascii_digit() || (c == b'.' && self.peek(1).is_ascii_digit()) {
            self.number()?
        } else if is_ident_start(c) {
            let name = self.ident();
            if self.peek(0) == b'_' {
                self.blank_after(Some(name))
            } else {
                Tok::Ident(name)
            }
        } else if c == b'_' {
            self.blank_after(None)
        } else if c == b'"' {
            self.string()?
        } else if c == b'#' {
            self.pos += 1;
            if self.peek(0) == b'#' {
                self.pos += 1;
                Tok::SlotSeq(self.digits().unwrap_or(1))
            } else if self.peek(0).is_ascii_alphabetic() {
                // #name: the value of key "name" in an association argument
                let start = self.pos;
                while self.peek(0).is_ascii_alphanumeric() {
                    self.pos += 1;
                }
                Tok::SlotName(self.text[start..self.pos].to_string())
            } else {
                Tok::Slot(self.digits().unwrap_or(1))
            }
        } else if c == b'%' {
            self.pos += 1;
            if let Some(n) = self.digits() {
                Tok::Out(n as i64)
            } else {
                let mut k = 0;
                while self.peek(0) == b'%' {
                    k += 1;
                    self.pos += 1;
                }
                Tok::Out(if k == 0 { 0 } else { -(k as i64 + 1) })
            }
        } else {
            match c {
                b'<' if self.peek(1) == b'|' => {
                    self.pos += 2;
                    self.stack.push(b'A');
                    Tok::LAssoc
                }
                b'|' if self.peek(1) == b'>' && self.stack.last() == Some(&b'A') => {
                    self.pos += 2;
                    self.stack.pop();
                    Tok::RAssoc
                }
                b'(' => {
                    self.pos += 1;
                    self.stack.push(b'(');
                    Tok::LParen
                }
                b')' => {
                    self.pos += 1;
                    self.stack.pop();
                    Tok::RParen
                }
                b'{' => {
                    self.pos += 1;
                    self.stack.push(b'{');
                    Tok::LBrace
                }
                b'}' => {
                    self.pos += 1;
                    self.stack.pop();
                    Tok::RBrace
                }
                b'[' => {
                    if self.peek(1) == b'[' {
                        self.pos += 2;
                        self.stack.push(b'P');
                        Tok::LPart
                    } else {
                        self.pos += 1;
                        self.stack.push(b'[');
                        Tok::LBracket
                    }
                }
                b']' => {
                    if self.stack.last() == Some(&b'P') && self.peek(1) == b']' {
                        self.pos += 2;
                        self.stack.pop();
                        Tok::RPart
                    } else {
                        self.pos += 1;
                        self.stack.pop();
                        Tok::RBracket
                    }
                }
                b',' => {
                    self.pos += 1;
                    Tok::Comma
                }
                b'\'' => {
                    let mut n = 0;
                    while self.peek(0) == b'\'' {
                        n += 1;
                        self.pos += 1;
                    }
                    Tok::Primes(n)
                }
                _ => {
                    let rest = &self.text[self.pos..];
                    match OPS.iter().find(|o| rest.starts_with(**o)) {
                        Some(o) => {
                            self.pos += o.len();
                            Tok::Op(o)
                        }
                        None => {
                            let ch = rest.chars().next().unwrap();
                            return Err(self.err(&format!("unexpected character '{}'", ch)));
                        }
                    }
                }
            }
        };
        Ok((t, start))
    }
}

struct Parser {
    toks: Vec<(Tok, usize)>,
    i: usize,
}

fn c(h: &str, args: Vec<Expr>) -> Expr {
    Expr::call(h, args)
}

fn negate(e: Expr) -> Expr {
    match e {
        Expr::Int(i) => Expr::Int(-i),
        Expr::Rat(r) => Expr::Rat(std::rc::Rc::new(-crate::num::RBig::clone(&r))),
        Expr::Real(f) => Expr::Real(-f),
        other => c("Times", vec![Expr::int(-1), other]),
    }
}

/// Binding power and right-associativity of infix/postfix operators.
fn infix_bp(op: &str) -> Option<(u16, bool)> {
    Some(match op {
        ";" => (10, false),
        "=" | ":=" | "+=" | "-=" | "*=" | "/=" => (40, true),
        "=." => (40, false),
        "//" => (70, false),
        "&" => (90, false),
        "/." | "//." => (110, false),
        "->" | ":>" => (120, true),
        "/;" => (130, false),
        "~~" => (135, false),
        ":" => (140, false),
        "|" => (160, false),
        ".." | "..." => (170, false),
        "||" => (214, false),
        "&&" => (215, false),
        "===" | "=!=" => (290, false),
        "==" | "!=" | "<" | ">" | "<=" | ">=" => (290, false),
        ";;" => (305, false),
        "+" | "-" => (310, false),
        "*" => (400, false),
        "/" => (470, false),
        "." => (490, false),
        "^" => (590, true),
        "<>" => (600, false),
        "!" => (610, false),
        "/@" | "@@" | "@@@" => (620, true),
        "@" => (640, true),
        "++" | "--" => (660, false),
        "?" => (680, false),
        "::" => (780, false),
        _ => return None,
    })
}

const TIMES_BP: u16 = 400;

fn ends_operand(t: &Tok) -> bool {
    matches!(t, Tok::Newline | Tok::Eof | Tok::RParen | Tok::RBrace | Tok::RBracket | Tok::RPart | Tok::Comma)
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.i].0
    }
    fn pos(&self) -> usize {
        self.toks[self.i].1
    }
    fn bump(&mut self) -> Tok {
        let t = self.toks[self.i].0.clone();
        if self.i < self.toks.len() - 1 {
            self.i += 1;
        }
        t
    }
    fn err<T>(&self, msg: &str) -> Result<T, SyntaxError> {
        Err(SyntaxError { msg: msg.to_string(), pos: self.pos() })
    }
    fn skip_nl(&mut self) {
        while *self.peek() == Tok::Newline {
            self.bump();
        }
    }
    fn expect(&mut self, t: Tok, what: &str) -> Result<(), SyntaxError> {
        self.skip_nl();
        if *self.peek() == t {
            self.bump();
            Ok(())
        } else {
            self.err(&format!("expected {}", what))
        }
    }

    fn starts_operand(&self) -> bool {
        matches!(
            self.peek(),
            Tok::Int(_)
                | Tok::Real(_)
                | Tok::Str(_)
                | Tok::Ident(_)
                | Tok::Blank(..)
                | Tok::Slot(_)
                | Tok::SlotName(_)
                | Tok::SlotSeq(_)
                | Tok::Out(_)
                | Tok::LParen
                | Tok::LBrace
                | Tok::LAssoc
        )
    }

    fn seq(&mut self, close: Tok, what: &str) -> Result<Vec<Expr>, SyntaxError> {
        let mut v = Vec::new();
        self.skip_nl();
        if *self.peek() == close {
            self.bump();
            return Ok(v);
        }
        loop {
            self.skip_nl();
            if matches!(self.peek(), Tok::Comma) || *self.peek() == close {
                v.push(Expr::null());
            } else {
                v.push(self.expr(0)?);
            }
            self.skip_nl();
            match self.peek() {
                Tok::Comma => {
                    self.bump();
                }
                t if *t == close => {
                    self.bump();
                    return Ok(v);
                }
                _ => return self.err(&format!("expected , or {}", what)),
            }
        }
    }

    fn prefix(&mut self) -> Result<Expr, SyntaxError> {
        self.skip_nl();
        let p = self.pos();
        let t = self.bump();
        Ok(match t {
            Tok::Int(s) => Expr::Int(s.parse::<IBig>().map_err(|_| SyntaxError { msg: "bad integer".into(), pos: p })?),
            Tok::Real(f) => Expr::Real(f),
            Tok::Str(s) => Expr::Str(Rc::from(s.as_str())),
            Tok::Ident(s) => Expr::sym(&s),
            Tok::Blank(name, n, head, dot) => {
                let bh = match n {
                    1 => "Blank",
                    2 => "BlankSequence",
                    _ => "BlankNullSequence",
                };
                let b = c(bh, head.map(|h| vec![Expr::sym(&h)]).unwrap_or_default());
                let p = match name {
                    Some(nm) => c("Pattern", vec![Expr::sym(&nm), b]),
                    None => b,
                };
                if dot {
                    c("Optional", vec![p])
                } else {
                    p
                }
            }
            Tok::Slot(n) => c("Slot", vec![Expr::int(n as i64)]),
            Tok::SlotSeq(n) => c("SlotSequence", vec![Expr::int(n as i64)]),
            Tok::Out(k) => {
                if k == 0 {
                    c("Out", vec![])
                } else {
                    c("Out", vec![Expr::int(k)])
                }
            }
            Tok::LParen => {
                let e = self.expr(0)?;
                self.expect(Tok::RParen, ")")?;
                e
            }
            Tok::LBrace => Expr::list(self.seq(Tok::RBrace, "}")?),
            Tok::LAssoc => c("Association", self.seq(Tok::RAssoc, "|>")?),
            Tok::SlotName(name) => c("Slot", vec![Expr::Str(name.as_str().into())]),
            Tok::Op("-") => negate(self.expr(480)?),
            Tok::Op("+") => self.expr(480)?,
            Tok::Op("!") => c("Not", vec![self.expr(230)?]),
            Tok::Op("++") => c("PreIncrement", vec![self.expr(660)?]),
            Tok::Op("--") => c("PreDecrement", vec![self.expr(660)?]),
            // ?name shows what is known about a symbol
            Tok::Op("?") => match self.bump() {
                Tok::Ident(name) => c("Information", vec![Expr::sym(&name)]),
                _ => {
                    self.i -= 1;
                    return self.err("expected a symbol after ?");
                }
            },
            // << file reads and evaluates a file of code
            Tok::Op("<<") => match self.bump() {
                Tok::Str(f) | Tok::Ident(f) => c("Get", vec![Expr::Str(Rc::from(f.as_str()))]),
                _ => {
                    self.i -= 1;
                    return self.err("expected a file name after <<");
                }
            },
            Tok::Op(";;") => {
                // ;;n or ;; alone (also ;; ;; step)
                if ends_operand(self.peek()) || matches!(self.peek(), Tok::Op(o) if *o == ";;") {
                    c("Span", vec![Expr::int(1), Expr::sym("All")])
                } else {
                    c("Span", vec![Expr::int(1), self.expr(305)?])
                }
            }
            Tok::Eof => return self.err("incomplete expression"),
            _ => {
                self.i -= 1;
                return self.err("unexpected token");
            }
        })
    }

    fn expr(&mut self, min: u16) -> Result<Expr, SyntaxError> {
        let mut lhs = self.prefix()?;
        loop {
            // call and part brackets bind tightest
            match self.peek() {
                Tok::LBracket => {
                    self.bump();
                    let args = self.seq(Tok::RBracket, "]")?;
                    lhs = Expr::new(lhs, args);
                    continue;
                }
                Tok::LPart => {
                    self.bump();
                    let mut args = vec![lhs];
                    args.extend(self.seq(Tok::RPart, "]]")?);
                    lhs = c("Part", args);
                    continue;
                }
                Tok::Primes(n) => {
                    let n = *n;
                    self.bump();
                    lhs = Expr::new(c("Derivative", vec![Expr::int(n as i64)]), vec![lhs]);
                    continue;
                }
                _ => {}
            }
            let op = match self.peek() {
                Tok::Op(o) => *o,
                t if ends_operand(t) => break,
                _ => {
                    // implicit multiplication: 2 x y
                    if self.starts_operand() && TIMES_BP > min {
                        let rhs = self.expr(TIMES_BP)?;
                        lhs = flat("Times", lhs, rhs);
                        continue;
                    }
                    break;
                }
            };
            let (bp, right) = match infix_bp(op) {
                Some(x) => x,
                None => break,
            };
            if bp <= min {
                break;
            }
            self.bump();
            let next_min = if right { bp - 1 } else { bp };
            lhs = match op {
                ";" => {
                    let mut items = if lhs.has_head("CompoundExpression") { lhs.args().to_vec() } else { vec![lhs] };
                    if ends_operand(self.peek()) {
                        // trailing ; suppresses output
                        items.push(Expr::null());
                    } else {
                        items.push(self.expr(10)?);
                    }
                    c("CompoundExpression", items)
                }
                "&" => c("Function", vec![lhs]),
                ".." => c("Repeated", vec![lhs]),
                "..." => c("RepeatedNull", vec![lhs]),
                "::" => match self.bump() {
                    Tok::Ident(tag) => c("MessageName", vec![lhs, Expr::Str(Rc::from(tag.as_str()))]),
                    Tok::Str(tag) => c("MessageName", vec![lhs, Expr::Str(Rc::from(tag.as_str()))]),
                    _ => {
                        self.i -= 1;
                        return self.err("expected a message name after ::");
                    }
                },
                "!" => c("Factorial", vec![lhs]),
                "++" => c("Increment", vec![lhs]),
                "--" => c("Decrement", vec![lhs]),
                "=." => c("Unset", vec![lhs]),
                ";;" => {
                    let end = if ends_operand(self.peek()) || matches!(self.peek(), Tok::Op(o) if *o == ";;") {
                        Expr::sym("All")
                    } else {
                        self.expr(next_min)?
                    };
                    // a ;; b ;; c is one span with a step, Span[a, b, c]
                    if lhs.has_head("Span") && lhs.args().len() == 2 {
                        c("Span", vec![lhs.args()[0].clone(), lhs.args()[1].clone(), end])
                    } else {
                        c("Span", vec![lhs, end])
                    }
                }
                "//" => {
                    let f = self.expr(next_min)?;
                    Expr::new(f, vec![lhs])
                }
                "@" => {
                    let r = self.expr(next_min)?;
                    Expr::new(lhs, vec![r])
                }
                _ => {
                    let rhs = self.expr(next_min)?;
                    match op {
                        "+" => flat("Plus", lhs, rhs),
                        "-" => flat("Plus", lhs, negate(rhs)),
                        "*" => flat("Times", lhs, rhs),
                        "/" => flat("Times", lhs, c("Power", vec![rhs, Expr::int(-1)])),
                        "^" => c("Power", vec![lhs, rhs]),
                        "." => flat("Dot", lhs, rhs),
                        "<>" => flat("StringJoin", lhs, rhs),
                        "~~" => flat("StringExpression", lhs, rhs),
                        "|" => flat("Alternatives", lhs, rhs),
                        "&&" => flat("And", lhs, rhs),
                        "||" => flat("Or", lhs, rhs),
                        "=" => c("Set", vec![lhs, rhs]),
                        ":=" => c("SetDelayed", vec![lhs, rhs]),
                        "+=" => c("AddTo", vec![lhs, rhs]),
                        "-=" => c("SubtractFrom", vec![lhs, rhs]),
                        "*=" => c("TimesBy", vec![lhs, rhs]),
                        "/=" => c("DivideBy", vec![lhs, rhs]),
                        "->" => c("Rule", vec![lhs, rhs]),
                        ":>" => c("RuleDelayed", vec![lhs, rhs]),
                        "/." => c("ReplaceAll", vec![lhs, rhs]),
                        "//." => c("ReplaceRepeated", vec![lhs, rhs]),
                        "/;" => c("Condition", vec![lhs, rhs]),
                        // x : patt names a pattern; patt : default is an optional argument
                        ":" if matches!(lhs, Expr::Sym(_)) => c("Pattern", vec![lhs, rhs]),
                        ":" => c("Optional", vec![lhs, rhs]),
                        "/@" => c("Map", vec![lhs, rhs]),
                        "@@" => c("Apply", vec![lhs, rhs]),
                        "@@@" => c("Apply", vec![lhs, rhs, Expr::list(vec![Expr::int(1)])]),
                        "?" => c("PatternTest", vec![lhs, rhs]),
                        "===" => flat("SameQ", lhs, rhs),
                        "=!=" => flat("UnsameQ", lhs, rhs),
                        "==" | "!=" | "<" | ">" | "<=" | ">=" => compare(op, lhs, rhs),
                        _ => unreachable!(),
                    }
                }
            };
        }
        Ok(lhs)
    }
}

fn cmp_head(op: &str) -> &'static str {
    match op {
        "==" => "Equal",
        "!=" => "Unequal",
        "<" => "Less",
        ">" => "Greater",
        "<=" => "LessEqual",
        _ => "GreaterEqual",
    }
}

const CMPS: [&str; 6] = ["Equal", "Unequal", "Less", "Greater", "LessEqual", "GreaterEqual"];

fn compare(op: &str, lhs: Expr, rhs: Expr) -> Expr {
    let h = cmp_head(op);
    if lhs.has_head(h) && lhs.args().len() >= 2 {
        let mut a = lhs.args().to_vec();
        a.push(rhs);
        return c(h, a);
    }
    // mixed chain a < b <= c  ->  a < b && b <= c
    if let Some(hn) = lhs.head_name() {
        if CMPS.contains(&hn) && lhs.args().len() >= 2 {
            let last = lhs.args().last().unwrap().clone();
            return c("And", vec![lhs, c(h, vec![last, rhs])]);
        }
    }
    c(h, vec![lhs, rhs])
}

fn flat(h: &str, lhs: Expr, rhs: Expr) -> Expr {
    if lhs.has_head(h) {
        let mut a = lhs.args().to_vec();
        a.push(rhs);
        c(h, a)
    } else {
        c(h, vec![lhs, rhs])
    }
}

fn tokenize(src: &str) -> Result<Vec<(Tok, usize)>, SyntaxError> {
    let mut lx = Lexer { src: src.as_bytes(), text: src, pos: 0, stack: Vec::new() };
    let mut out = Vec::new();
    loop {
        let (t, p) = lx.next()?;
        let end = t == Tok::Eof;
        out.push((t, p));
        if end {
            break;
        }
    }
    Ok(out)
}

/// Parse a whole cell: one expression per top-level line.
pub fn parse_program(src: &str) -> Result<Vec<Expr>, SyntaxError> {
    let toks = tokenize(src)?;
    let mut p = Parser { toks, i: 0 };
    let mut out = Vec::new();
    loop {
        p.skip_nl();
        if *p.peek() == Tok::Eof {
            break;
        }
        let e = p.expr(0)?;
        match p.peek() {
            Tok::Newline | Tok::Eof => {}
            _ => return p.err("unexpected input"),
        }
        out.push(e);
    }
    Ok(out)
}

/// Parse a single expression (ToExpression).
pub fn parse_one(src: &str) -> Result<Expr, SyntaxError> {
    let v = parse_program(src)?;
    match v.len() {
        0 => Ok(Expr::null()),
        1 => Ok(v.into_iter().next().unwrap()),
        _ => Ok(Expr::call("CompoundExpression", v)),
    }
}

/// True while brackets or a comment are open, or the text ends with an
/// operator: the statement continues on the next line.
pub fn incomplete(s: &str) -> bool {
    let b = s.as_bytes();
    let mut depth = 0i32;
    let mut comment = 0i32;
    let mut in_str = false;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if comment > 0 {
            if c == b'(' && b.get(i + 1) == Some(&b'*') {
                comment += 1;
                i += 1;
            } else if c == b'*' && b.get(i + 1) == Some(&b')') {
                comment -= 1;
                i += 1;
            }
        } else if in_str {
            if c == b'\\' {
                i += 1;
            } else if c == b'"' {
                in_str = false;
            }
        } else {
            match c {
                b'"' => in_str = true,
                b'(' if b.get(i + 1) == Some(&b'*') => {
                    comment += 1;
                    i += 1;
                }
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth -= 1,
                _ => {}
            }
        }
        i += 1;
    }
    let t = s.trim_end();
    depth > 0
        || comment > 0
        || in_str
        || (t.ends_with(['+', '-', '*', '/', '^', '=', ',', '&', '|', '@', '<', '>', ':', '~'])
            && !t.ends_with("|>")
            && !t.ends_with("++")
            && !t.ends_with("--")
            && !(t.ends_with('&') && !t.ends_with("&&")))
}

/// Split a file of code into statements: (line number of the first line, text).
/// A statement continues onto the next line while it is incomplete.
pub fn statements(src: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut first = 1;
    for (i, line) in src.lines().enumerate() {
        if buf.is_empty() {
            first = i + 1;
        }
        buf.push_str(line);
        buf.push('\n');
        if !incomplete(&buf) {
            if !buf.trim().is_empty() {
                out.push((first, std::mem::take(&mut buf)));
            }
            buf.clear();
        }
    }
    if !buf.trim().is_empty() {
        out.push((first, buf));
    }
    out
}
