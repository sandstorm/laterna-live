//! Ops.Gl.Meshes.Circle and Ops.Graphics.Meshes.Circle_*.

mod circle;
mod circle_v4;

use crate::ops::Registry;
use circle::circle_v1;
use circle_v4::{circle_v3, circle_v4};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Meshes.Circle", circle_v1);
    r.insert("Ops.Graphics.Meshes.Circle_v3", circle_v3);
    r.insert("Ops.Graphics.Meshes.Circle_v4", circle_v4);
}
