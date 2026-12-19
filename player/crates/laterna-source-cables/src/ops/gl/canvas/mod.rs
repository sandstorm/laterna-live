//! Ops.Gl.*: canvas and viewport size, aspect ratio, performance meter, screenshots. Canvas size is
//! cgl.width/height with a pixel density of 1 (the reference page runs at devicePixelRatio 1).

mod aspect_ratio;
mod canvas_info;
mod force_canvas_size;
mod overwrite_viewport_size;
mod performance;
mod save_screenshot;
mod trigger_on_canvas_resize;
mod viewport_size;

use crate::ops::Registry;
use aspect_ratio::aspect_ratio;
use canvas_info::{canvas_info, canvas_info_v3};
use force_canvas_size::force_canvas_size;
use overwrite_viewport_size::overwrite_viewport_size;
use performance::performance;
use save_screenshot::save_screenshot_v3;
use trigger_on_canvas_resize::trigger_on_canvas_resize;
use viewport_size::viewport_size;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.AspectRatio", aspect_ratio);
    r.insert("Ops.Gl.CanvasInfo_v3", canvas_info_v3);
    r.insert("Ops.Gl.CanvasInfo", canvas_info);
    r.insert("Ops.Gl.ForceCanvasSize", force_canvas_size);
    r.insert("Ops.Gl.OverwriteViewportSize", overwrite_viewport_size);
    r.insert("Ops.Gl.Performance", performance);
    r.insert("Ops.Gl.SaveScreenShot_v3", save_screenshot_v3);
    r.insert("Ops.Gl.TriggerOnCanvasResize", trigger_on_canvas_resize);
    r.insert("Ops.Gl.ViewPortSize", viewport_size);
}
