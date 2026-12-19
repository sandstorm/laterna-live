//! Ops.Gl.MainLoop and MainLoop_v2: the frame trigger every patch starts from.

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use laterna_base_gl as gl;

// Ops.Gl.MainLoop_v2 -----------------------------------------------------------------------------

struct MainLoopV2 {
    fps_limit: PortId,
    transparent: PortId,
    active: PortId,
    trigger: PortId,
    width: PortId,
    height: PortId,
    density: PortId,
}

pub fn main_loop_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_float("Max Pixel Density (DPR)", 2.0);
    let fps_limit = b.in_float("FPS Limit", 0.0);
    b.in_bool("Reduce FPS unfocussed", false);
    let op = MainLoopV2 {
        fps_limit,
        transparent: b.in_bool("Transparent", false),
        active: b.in_bool("Active", true),
        trigger: {
            b.in_bool("Focus canvas", true);
            b.out_trigger("trigger")
        },
        width: b.out_number("width"),
        height: b.out_number("height"),
        density: b.out_number("Pixel Density"),
    };
    b.anim_frame();
    Box::new(op)
}

impl Op for MainLoopV2 {
    fn anim_frame(&mut self, e: &mut Engine, _t: f64) {
        if !e.bool(self.active) {
            return;
        }
        e.fps_limit = e.num(self.fps_limit); // op.patch.config.fpsLimit = getFpsLimit()
        let (w, h) = (e.cgl.width as f64, e.cgl.height as f64);
        e.set_num(self.width, w);
        e.set_num(self.height, h);
        e.cgl.render_start();
        e.exec_frame_once(); // --- materials: next-frame callbacks (renderStart)
        let transparent = e.bool(self.transparent);
        e.cgl.clear(0.0, 0.0, 0.0, if transparent { 0.0 } else { 1.0 }, true);
        e.trigger(self.trigger);
        e.cgl.render_end();
        if !transparent {
            // force alpha to 1 everywhere
            let g = &e.cgl.gl;
            unsafe {
                (g.ClearColor)(1.0, 1.0, 1.0, 1.0);
                (g.ColorMask)(0, 0, 0, 1);
                (g.Clear)(gl::COLOR_BUFFER_BIT);
                (g.ColorMask)(1, 1, 1, 1);
            }
        }
        e.set_num(self.density, 1.0);
    }
}

// Ops.Gl.MainLoop (v1) ---------------------------------------------------------------------------

struct MainLoopV1 {
    fps_limit: PortId,
    clear: PortId,
    clear_alpha: PortId,
    active: PortId,
    trigger: PortId,
    width: PortId,
    height: PortId,
}

pub fn main_loop_v1(b: &mut Builder) -> Box<dyn Op> {
    let fps_limit = b.in_float("FPS Limit", 0.0);
    let trigger = b.out_trigger("trigger");
    let width = b.out_number("width");
    let height = b.out_number("height");
    b.in_bool("Reduce FPS not focussed", false);
    b.in_bool("Reduce FPS loading", false);
    let op = MainLoopV1 {
        fps_limit,
        clear: b.in_bool("Clear", true),
        clear_alpha: b.in_bool("ClearAlpha", true),
        active: {
            b.in_bool("Fullscreen Button", false);
            b.in_bool("Active", true)
        },
        trigger,
        width,
        height,
    };
    b.in_bool("Hires Displays", false);
    b.anim_frame();
    Box::new(op)
}

impl Op for MainLoopV1 {
    fn anim_frame(&mut self, e: &mut Engine, _t: f64) {
        if !e.bool(self.active) {
            return;
        }
        // getFpsLimit(): "Reduce FPS loading" does not apply (assets are loaded before frame 1)
        e.fps_limit = e.num(self.fps_limit);
        let (w, h) = (e.cgl.width as f64, e.cgl.height as f64);
        e.set_num(self.width, w);
        e.set_num(self.height, h);
        e.cgl.render_start();
        e.exec_frame_once(); // --- materials: next-frame callbacks (renderStart)
        if e.bool(self.clear) {
            e.cgl.clear(0.0, 0.0, 0.0, 1.0, true);
        }
        e.trigger(self.trigger);
        e.cgl.render_end();
        if e.bool(self.clear_alpha) {
            let g = &e.cgl.gl;
            unsafe {
                (g.ClearColor)(1.0, 1.0, 1.0, 1.0);
                (g.ColorMask)(0, 0, 0, 1);
                (g.Clear)(gl::COLOR_BUFFER_BIT);
                (g.ColorMask)(1, 1, 1, 1);
            }
        }
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.MainLoop_v2", main_loop_v2);
    r.insert("Ops.Gl.MainLoop", main_loop_v1);
}
