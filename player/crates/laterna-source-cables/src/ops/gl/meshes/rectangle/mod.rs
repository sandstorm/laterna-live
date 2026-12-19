//! Ops.Gl.Meshes.Rectangle*, FullscreenRectangle*, RectangleFrame_v2, Ops.Gl.InteractiveRectangle_v2 and Ops.Graphics.Meshes.Rectangle_v4.

mod fullscreen_rectangle;
mod interactive_rectangle;
mod rectangle;
mod rectangle_frame;
mod rectangle_v2;

use crate::ops::Registry;
use fullscreen_rectangle::{fullscreen_rectangle_v1, fullscreen_rectangle_v2};
use interactive_rectangle::interactive_rectangle_v2;
use rectangle::rectangle_v4;
use rectangle_frame::rectangle_frame_v2;
use rectangle_v2::{rectangle_v1, rectangle_v2};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.InteractiveRectangle_v2", interactive_rectangle_v2);
    r.insert("Ops.Gl.Meshes.FullscreenRectangle_v2", fullscreen_rectangle_v2);
    r.insert("Ops.Gl.Meshes.FullscreenRectangle", fullscreen_rectangle_v1);
    r.insert("Ops.Gl.Meshes.Rectangle_v2", rectangle_v2);
    r.insert("Ops.Gl.Meshes.Rectangle_v4", rectangle_v4);
    r.insert("Ops.Gl.Meshes.Rectangle", rectangle_v1);
    r.insert("Ops.Gl.Meshes.RectangleFrame_v2", rectangle_frame_v2);
    r.insert("Ops.Graphics.Meshes.Rectangle_v4", rectangle_v4);
}
