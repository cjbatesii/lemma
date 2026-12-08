//! Lemma kernel: expressions, parser, evaluator and built-in functions.

// Matrix and numeric code (elimination, eigenvalues, Householder steps, Hessians)
// indexes several arrays with the same i and j, the way the formulas are written;
// iterator chains would hide that and make the arithmetic harder to check.
#![allow(clippy::needless_range_loop)]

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
