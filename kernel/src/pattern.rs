//! Pattern matching, substitution and rule application.
//!
//! The matcher is written in continuation-passing style: every match
//! function takes a continuation `k` that is called once for each way the
//! pattern can match. Returning `Ok(true)` from `k` stops the search, so
//! backtracking through sequence patterns, Flat and Orderless functions,
//! and conditions falls out naturally.

use crate::eval::{attr, Kernel, R};
use crate::expr::Expr;
use std::rc::Rc;

pub type Binds = Vec<(Rc<str>, Expr)>;
type K<'a> = &'a mut dyn FnMut(&mut Kernel, &mut Binds) -> R<bool>;

pub fn lookup<'a>(b: &'a Binds, name: &str) -> Option<&'a Expr> {
    b.iter().rev().find(|(n, _)| &**n == name).map(|(_, v)| v)
}

const PATTERN_HEADS: &[&str] = &[
    "Blank", "BlankSequence", "BlankNullSequence", "Pattern", "Condition", "PatternTest", "Alternatives",
    "Optional", "HoldPattern", "Verbatim",
];

pub fn has_pattern(e: &Expr) -> bool {
    match e {
        Expr::Fn(n) => {
            if let Some(h) = n.head.sym_name() {
                if PATTERN_HEADS.contains(&h) {
                    return true;
                }
            }
            has_pattern(&n.head) || n.args.iter().any(has_pattern)
        }
        _ => false,
    }
}

/// Replace symbols bound in `b` throughout `e`.
pub fn subst(e: &Expr, b: &Binds) -> Expr {
    if b.is_empty() {
        return e.clone();
    }
    subst_with(e, &|name| lookup(b, name).cloned())
}

pub fn subst_with(e: &Expr, f: &dyn Fn(&str) -> Option<Expr>) -> Expr {
    match e {
        Expr::Sym(s) => f(s).unwrap_or_else(|| e.clone()),
        Expr::Fn(n) => {
            let h = subst_with(&n.head, f);
            let args: Vec<Expr> = n.args.iter().map(|a| subst_with(a, f)).collect();
            Expr::new(h, args)
        }
        _ => e.clone(),
    }
}

fn blank_ok(blank: &Expr, e: &Expr) -> bool {
    match blank.args().first() {
        None => true,
        Some(h) => e.head() == *h,
    }
}

/// If `p` is (possibly wrapped) BlankSequence/BlankNullSequence, its minimum length.
fn seq_min(p: &Expr) -> Option<usize> {
    match p.head_name() {
        Some("BlankSequence") => Some(1),
        Some("BlankNullSequence") => Some(0),
        Some("Pattern") if p.args().len() == 2 => seq_min(&p.args()[1]),
        Some("Condition") | Some("PatternTest") if !p.args().is_empty() => seq_min(&p.args()[0]),
        _ => None,
    }
}

fn is_optional(p: &Expr) -> bool {
    p.has_head("Optional") && !p.args().is_empty()
}

fn min_len(pats: &[Expr]) -> usize {
    pats.iter().map(|p| if is_optional(p) { 0 } else { seq_min(p).unwrap_or(1) }).sum()
}

fn default_for(head: &Expr) -> Option<Expr> {
    match head.sym_name() {
        Some("Plus") => Some(Expr::int(0)),
        Some("Times") | Some("Power") => Some(Expr::int(1)),
        _ => None,
    }
}

/// The pattern inside an Optional, with its default value.
fn optional_parts(p: &Expr, head: &Expr) -> (Expr, Option<Expr>) {
    let inner = p.args()[0].clone();
    let def = if p.args().len() > 1 { Some(p.args()[1].clone()) } else { default_for(head) };
    (inner, def)
}

impl Kernel {
    /// Find the first way `pat` matches `e`; returns the bindings.
    pub fn match_pattern(&mut self, pat: &Expr, e: &Expr) -> R<Option<Binds>> {
        let mut b = Vec::new();
        let mut found = None;
        self.m(pat, e, &mut b, &mut |_, bb| {
            found = Some(bb.clone());
            Ok(true)
        })?;
        Ok(found)
    }

    pub fn matches(&mut self, pat: &Expr, e: &Expr) -> R<bool> {
        Ok(self.match_pattern(pat, e)?.is_some())
    }

    fn bind(&mut self, name: Rc<str>, v: Expr, b: &mut Binds, k: K) -> R<bool> {
        if let Some(old) = lookup(b, &name) {
            if *old != v {
                return Ok(false);
            }
            return k(self, b);
        }
        b.push((name, v));
        let r = k(self, b);
        b.pop();
        r
    }

    pub(crate) fn m(&mut self, pat: &Expr, e: &Expr, b: &mut Binds, k: K) -> R<bool> {
        let n = match pat {
            Expr::Fn(n) => n,
            _ => return if pat == e { k(self, b) } else { Ok(false) },
        };
        match n.head.sym_name() {
            Some("Blank") | Some("BlankSequence") | Some("BlankNullSequence") => {
                if blank_ok(pat, e) {
                    k(self, b)
                } else {
                    Ok(false)
                }
            }
            Some("Pattern") if n.args.len() == 2 => {
                let name = match &n.args[0] {
                    Expr::Sym(s) => s.clone(),
                    _ => return Ok(false),
                };
                if let Some(old) = lookup(b, &name) {
                    if old != e {
                        return Ok(false);
                    }
                    return self.m(&n.args[1], e, b, k);
                }
                let ev = e.clone();
                self.m(&n.args[1], e, b, &mut |kk, bb| kk.bind(name.clone(), ev.clone(), bb, &mut *k))
            }
            Some("Condition") if n.args.len() == 2 => {
                let test = &n.args[1];
                self.m(&n.args[0], e, b, &mut |kk, bb| {
                    let t = subst(test, bb);
                    if kk.eval(&t)?.is_true() {
                        k(kk, bb)
                    } else {
                        Ok(false)
                    }
                })
            }
            Some("PatternTest") if n.args.len() == 2 => {
                let f = &n.args[1];
                self.m(&n.args[0], e, b, &mut |kk, bb| {
                    let r = kk.eval(&Expr::new(f.clone(), vec![e.clone()]))?;
                    if r.is_true() {
                        k(kk, bb)
                    } else {
                        Ok(false)
                    }
                })
            }
            Some("Alternatives") => {
                for a in &n.args {
                    if self.m(a, e, b, k)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Some("HoldPattern") | Some("Optional") if !n.args.is_empty() => self.m(&n.args[0], e, b, k),
            Some("Verbatim") if n.args.len() == 1 => {
                if n.args[0] == *e {
                    k(self, b)
                } else {
                    Ok(false)
                }
            }
            _ => {
                if !has_pattern(pat) {
                    return if pat == e { k(self, b) } else { Ok(false) };
                }
                let attrs = match &n.head {
                    Expr::Sym(s) => self.attrs(s),
                    _ => 0,
                };
                if let Expr::Fn(en) = e {
                    let ph = &n.head;
                    let pats = &n.args;
                    let eargs = &en.args;
                    let matched = self.m(ph, &en.head, b, &mut |kk, bb| kk.m_seq(pats, eargs, attrs, ph, bb, &mut *k))?;
                    if matched {
                        return Ok(true);
                    }
                }
                // x matched by a_. x or x^n_. via defaults
                if let Some(h) = n.head.sym_name() {
                    if matches!(h, "Plus" | "Times" | "Power") && n.args.iter().any(is_optional) && e.head() != n.head {
                        let single = [e.clone()];
                        return self.m_seq(&n.args, &single, attrs & !attr::ORDERLESS & !attr::FLAT, &n.head, b, k);
                    }
                }
                Ok(false)
            }
        }
    }

    /// Match a sequence-pattern element against a run of arguments.
    fn m_chunk(&mut self, p: &Expr, chunk: &[Expr], b: &mut Binds, k: K) -> R<bool> {
        match p.head_name() {
            Some("BlankSequence") | Some("BlankNullSequence") => {
                if chunk.iter().all(|x| blank_ok(p, x)) {
                    k(self, b)
                } else {
                    Ok(false)
                }
            }
            Some("Pattern") => {
                let name = match &p.args()[0] {
                    Expr::Sym(s) => s.clone(),
                    _ => return Ok(false),
                };
                let v = Expr::call("Sequence", chunk.to_vec());
                let inner = &p.args()[1];
                self.m_chunk(inner, chunk, b, &mut |kk, bb| kk.bind(name.clone(), v.clone(), bb, &mut *k))
            }
            Some("Condition") => {
                let test = &p.args()[1];
                self.m_chunk(&p.args()[0], chunk, b, &mut |kk, bb| {
                    let t = subst(test, bb);
                    if kk.eval(&t)?.is_true() {
                        k(kk, bb)
                    } else {
                        Ok(false)
                    }
                })
            }
            Some("PatternTest") => {
                let f = &p.args()[1];
                self.m_chunk(&p.args()[0], chunk, b, &mut |kk, bb| {
                    for x in chunk {
                        if !kk.eval(&Expr::new(f.clone(), vec![x.clone()]))?.is_true() {
                            return Ok(false);
                        }
                    }
                    k(kk, bb)
                })
            }
            _ => Ok(false),
        }
    }

    pub(crate) fn m_seq(&mut self, pats: &[Expr], es: &[Expr], attrs: u32, head: &Expr, b: &mut Binds, k: K) -> R<bool> {
        if attrs & attr::ORDERLESS != 0 {
            let mut order: Vec<Expr> = pats.to_vec();
            // literals first, then single patterns, then sequences, then optionals
            order.sort_by_key(|p| {
                if !has_pattern(p) {
                    0
                } else if is_optional(p) {
                    3
                } else if seq_min(p).is_some() {
                    2
                } else {
                    1
                }
            });
            let mut used = vec![false; es.len()];
            return self.m_orderless(&order, es, &mut used, attrs, head, b, k);
        }
        if pats.is_empty() {
            return if es.is_empty() { k(self, b) } else { Ok(false) };
        }
        if es.len() < min_len(pats) {
            return Ok(false);
        }
        let p = &pats[0];
        let rest = &pats[1..];
        if let Some(min) = seq_min(p) {
            let max = es.len() - min_len(rest);
            for len in min..=max {
                let (chunk, tail) = es.split_at(len);
                if self.m_chunk(p, chunk, b, &mut |kk, bb| kk.m_seq(rest, tail, attrs, head, bb, &mut *k))? {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        if is_optional(p) {
            let (inner, def) = optional_parts(p, head);
            if !es.is_empty() && self.m(&inner, &es[0], b, &mut |kk, bb| kk.m_seq(rest, &es[1..], attrs, head, bb, &mut *k))? {
                return Ok(true);
            }
            let def = match def {
                Some(d) => d,
                None => return Ok(false),
            };
            return self.m(&inner, &def, b, &mut |kk, bb| kk.m_seq(rest, es, attrs, head, bb, &mut *k));
        }
        if es.is_empty() {
            return Ok(false);
        }
        if attrs & attr::FLAT != 0 && has_pattern(p) {
            let max = es.len() - min_len(rest);
            for len in 1..=max {
                let (chunk, tail) = es.split_at(len);
                let item = if len == 1 { chunk[0].clone() } else { Expr::new(head.clone(), chunk.to_vec()) };
                if self.m(p, &item, b, &mut |kk, bb| kk.m_seq(rest, tail, attrs, head, bb, &mut *k))? {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        self.m(p, &es[0], b, &mut |kk, bb| kk.m_seq(rest, &es[1..], attrs, head, bb, &mut *k))
    }

    #[allow(clippy::too_many_arguments)]
    fn m_orderless(&mut self, pats: &[Expr], es: &[Expr], used: &mut Vec<bool>, attrs: u32, head: &Expr, b: &mut Binds, k: K) -> R<bool> {
        let free: Vec<usize> = (0..es.len()).filter(|&i| !used[i]).collect();
        if pats.is_empty() {
            return if free.is_empty() { k(self, b) } else { Ok(false) };
        }
        if free.len() < min_len(pats) {
            return Ok(false);
        }
        let p = &pats[0];
        let rest = &pats[1..];
        if is_optional(p) {
            let (inner, def) = optional_parts(p, head);
            if self.m_orderless_single(&inner, rest, es, used, &free, attrs, head, b, k)? {
                return Ok(true);
            }
            if let Some(d) = def {
                return self.m(&inner, &d, b, &mut |kk, bb| kk.m_orderless(rest, es, used, attrs, head, bb, &mut *k));
            }
            return Ok(false);
        }
        let seq = seq_min(p);
        let flat_single = seq.is_none() && attrs & attr::FLAT != 0 && has_pattern(p);
        if seq.is_none() && !flat_single {
            return self.m_orderless_single(p, rest, es, used, &free, attrs, head, b, k);
        }
        let min = seq.unwrap_or(1);
        // subsets of the free arguments, smallest first; the last pattern takes everything left
        let subsets: Vec<Vec<usize>> = if rest.is_empty() {
            vec![free.clone()]
        } else if free.len() > 16 || (flat_single && free.len() > 8) {
            // 2^n subsets is too many: a single pattern in a long Flat sum or
            // product (c_?NumberQ in a 12-term Plus) tries each argument and the
            // whole rest, rather than every sub-sum
            let mut v: Vec<Vec<usize>> = free.iter().map(|&i| vec![i]).collect();
            v.push(free.clone());
            v
        } else {
            let n = free.len();
            let mut v: Vec<Vec<usize>> =
                (0u32..(1 << n)).map(|mask| (0..n).filter(|j| mask & (1 << j) != 0).map(|j| free[j]).collect()).collect();
            v.sort_by_key(|s: &Vec<usize>| s.len());
            v
        };
        for s in subsets {
            if s.len() < min {
                continue;
            }
            let chunk: Vec<Expr> = s.iter().map(|&i| es[i].clone()).collect();
            for &i in &s {
                used[i] = true;
            }
            let ok = if seq.is_some() {
                self.m_chunk(p, &chunk, b, &mut |kk, bb| kk.m_orderless(rest, es, used, attrs, head, bb, &mut *k))?
            } else {
                let item = if chunk.len() == 1 { chunk[0].clone() } else { Expr::new(head.clone(), chunk) };
                self.m(p, &item, b, &mut |kk, bb| kk.m_orderless(rest, es, used, attrs, head, bb, &mut *k))?
            };
            for &i in &s {
                used[i] = false;
            }
            if ok {
                return Ok(true);
            }
        }
        Ok(false)
    }

    #[allow(clippy::too_many_arguments)]
    fn m_orderless_single(
        &mut self,
        p: &Expr,
        rest: &[Expr],
        es: &[Expr],
        used: &mut Vec<bool>,
        free: &[usize],
        attrs: u32,
        head: &Expr,
        b: &mut Binds,
        k: K,
    ) -> R<bool> {
        for &i in free {
            used[i] = true;
            let ok = self.m(p, &es[i], b, &mut |kk, bb| kk.m_orderless(rest, es, used, attrs, head, bb, &mut *k))?;
            used[i] = false;
            if ok {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Try one rule (Rule or RuleDelayed) at the top of `e`.
    pub fn apply_rule(&mut self, rule: &Expr, e: &Expr) -> R<Option<Expr>> {
        let (lhs, rhs) = (&rule.args()[0], &rule.args()[1]);
        let delayed = rule.has_head("RuleDelayed");
        let mut out = None;
        self.m(lhs, e, &mut Vec::new(), &mut |kk, bb| {
            if delayed && rhs.has_head("Condition") && rhs.args().len() == 2 {
                let t = subst(&rhs.args()[1], bb);
                if !kk.eval(&t)?.is_true() {
                    return Ok(false);
                }
                out = Some(subst(&rhs.args()[0], bb));
                return Ok(true);
            }
            out = Some(subst(rhs, bb));
            Ok(true)
        })?;
        Ok(out)
    }

    /// ReplaceAll: try the rules at each subexpression, outermost first.
    pub fn replace_all(&mut self, e: &Expr, rules: &[Expr]) -> R<(Expr, bool)> {
        for r in rules {
            if let Some(v) = self.apply_rule(r, e)? {
                return Ok((v, true));
            }
        }
        match e {
            Expr::Fn(n) => {
                let (h, mut changed) = self.replace_all(&n.head, rules)?;
                let mut args = Vec::with_capacity(n.args.len());
                for a in &n.args {
                    let (v, c) = self.replace_all(a, rules)?;
                    changed |= c;
                    args.push(v);
                }
                if changed {
                    Ok((Expr::new(h, args), true))
                } else {
                    Ok((e.clone(), false))
                }
            }
            _ => Ok((e.clone(), false)),
        }
    }
}
