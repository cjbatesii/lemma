//! DSolve: exact solutions of ordinary differential equations.

use crate::eval::{Kernel, R};
use crate::expr::Expr;

pub fn dsolve(_k: &mut Kernel, _e: &Expr, _value: bool) -> R<Option<Expr>> {
    Ok(None)
}
