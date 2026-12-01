//! Differential equations: NDSolve (numerical) and DSolve (exact), and the
//! InterpolatingFunction objects that hold numerical solutions.

pub mod dsolve;
pub mod interp;
pub mod ndsolve;
pub mod rk;
pub mod system;

use crate::eval::{Kernel, R};
use crate::expr::Expr;

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    Some(match name {
        "NDSolve" => ndsolve::ndsolve(k, e),
        "NDSolveValue" => ndsolve::ndsolve_value(k, e),
        "DSolve" => dsolve::dsolve(k, e, false),
        "DSolveValue" => dsolve::dsolve(k, e, true),
        "Interpolation" => interp::interpolation(k, e),
        _ => return None,
    })
}
