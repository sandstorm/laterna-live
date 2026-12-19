//! Ops.Gl.Meshes.Line, LinesArray and SimpleSpline_v2.

mod line;
mod lines_array;
mod simple_spline;

use crate::ops::Registry;
use line::line;
use lines_array::lines_array;
use simple_spline::simple_spline_v2;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Meshes.Line", line);
    r.insert("Ops.Gl.Meshes.LinesArray", lines_array);
    r.insert("Ops.Gl.Meshes.SimpleSpline_v2", simple_spline_v2);
}
