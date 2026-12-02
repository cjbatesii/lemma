//! Lemma kernel: expressions, parser, evaluator and built-in functions.

pub mod algebra;
pub mod builtins;
pub mod eval;
pub mod expr;
pub mod format;
pub mod graphics;
pub mod linalg;
pub mod ode;
pub mod stats;
pub mod typeset;
pub mod num;
pub mod parse;
pub mod pattern;
pub mod vfs;

pub use eval::{Kernel, Output};
pub use expr::Expr;
