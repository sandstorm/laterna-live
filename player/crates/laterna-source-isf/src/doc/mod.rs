//! The ISF document: the JSON header in the shader's first comment (inputs, passes, imported images) and the
//! GLSL after it (header.rs), and the passes' size expressions (size_expr.rs).

mod header;
mod size_expr;

pub use header::{parse, Doc, Input, Kind, Pass};
pub use size_expr::eval;
