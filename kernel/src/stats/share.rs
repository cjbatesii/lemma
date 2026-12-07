//! Sharing repeated cells when a table is imported. In a million-row file the
//! same country, product or date turns up thousands of times; each column
//! remembers the `key -> value` rules it has built, so a repeated cell is one
//! shared rule rather than a fresh copy per row.

use crate::builtins::c;
use crate::expr::Expr;
use std::collections::HashMap;
use std::hash::Hash;

/// Distinct values remembered per column. A column with more (an id, say)
/// still shares its first ones and builds the rest as before.
const CAP: usize = 100_000;

pub struct Rows<K> {
    keys: Vec<Expr>,
    cache: Vec<HashMap<K, Expr>>,
    distinct: bool,
}

impl<K: Hash + Eq> Rows<K> {
    pub fn new(keys: Vec<Expr>) -> Rows<K> {
        let distinct = keys.iter().enumerate().all(|(i, k)| !keys[..i].contains(k));
        let cache = keys.iter().map(|_| HashMap::new()).collect();
        Rows { keys, cache, distinct }
    }

    /// The rule `key -> value` for column `col`, shared with earlier rows that
    /// had the same cell. `id` identifies the cell's contents; None means do
    /// not share it.
    pub fn rule(&mut self, col: usize, id: Option<K>, value: impl FnOnce() -> Expr) -> Expr {
        let key = &self.keys[col];
        let id = match id {
            Some(id) => id,
            None => return c("Rule", vec![key.clone(), value()]),
        };
        let cache = &mut self.cache[col];
        if let Some(r) = cache.get(&id) {
            return r.clone();
        }
        let r = c("Rule", vec![key.clone(), value()]);
        if cache.len() < CAP {
            cache.insert(id, r.clone());
        }
        r
    }

    /// A row from its rules, one per column.
    pub fn row(&self, rules: Vec<Expr>) -> Expr {
        if self.distinct {
            c("Association", rules)
        } else {
            // repeated column names: the last one wins, as for any association
            crate::stats::assoc::make(rules.into_iter().map(|r| (r.args()[0].clone(), r.args()[1].clone())).collect())
        }
    }

    pub fn width(&self) -> usize {
        self.keys.len()
    }
}
