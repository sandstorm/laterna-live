//! Ops.Gl.*: canvas and viewport size, aspect ratio, performance meter, screenshots. Canvas size is
//! cgl.width/height with a pixel density of 1 (the reference page runs at devicePixelRatio 1).

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::ops::func::P::*;
use crate::ops::func::{Cx, Ev, func};
use crate::glm;

/// Ops.Gl.ForceCanvasSize. The player renders at the output size (conformance: the reference's captured size, which
/// already is the forced one), so the op does not resize anything: it passes the trigger on and computes its
/// outputs like cables, with the output as the canvas' parent rect. Width/Height are set when the computed size
/// changes (cables: when it differs from the canvas, i.e. on the first trigger).
pub fn force_canvas_size(b: &mut Builder) -> Box<dyn Op> {
    let ports = [
        T("Trigger"), B("Active", true), S("Force", "Resolution"), B("Center In Parent", true), B("Scale to fit Parent", true),
        F("Set Width", 300.0), F("Set Height", 200.0), S("Aspect Ratio", "16:9"), F("Ratio", 0.0), S("Fill Parent", "Auto"),
        OT("Next"), ON("Width", 0.0), ON("Height", 0.0), ON("Margin Left", 0.0), ON("Margin Top", 0.0),
    ];
    fn preset(c: &mut Cx) {
        let r = match c.s(7).as_str() {
            "16:9" => 16.0 / 9.0,
            "4:3" => 4.0 / 3.0,
            "16:10" => 16.0 / 10.0,
            "21:9" => 21.0 / 9.0,
            "2:1" => 2.0,
            "1:1" => 1.0,
            "9:16" => 9.0 / 16.0,
            "1:2" => 0.5,
            "iPhoneXr Vert" => 9.0 / 19.5,
            _ => return,
        };
        c.set(8, r);
    }
    let mut last: Option<(f64, f64)> = None;
    func(b, &ports, false, move |c, ev| match ev {
        Ev::Change(2) => {
            if c.s(2) == "Aspect Ratio" {
                c.set(8, 100.0);
                preset(c);
            }
        }
        Ev::Change(7) => preset(c),
        Ev::Change(1 | 3 | 8) => {
            // removeStyles(): margins 0, size back to the parent's
            if ev != Ev::Change(1) || !c.b(1) {
                c.set(13, 0.0);
                c.set(14, 0.0);
            }
        }
        Ev::Trigger(0) => {
            if !c.b(1) {
                return c.trig(10);
            }
            let (pw, ph) = (c.e.cgl.width as f64, c.e.cgl.height as f64);
            let (mut w, mut h) = (c.n(5), c.n(6));
            let ratio = c.n(8);
            if c.s(2) != "Resolution" {
                match c.s(9).as_str() {
                    "Width" => {
                        w = pw;
                        h = w / ratio;
                    }
                    "Height" => {
                        h = ph;
                        w = h * ratio;
                    }
                    "Auto" => {
                        h = ph;
                        w = h * ratio;
                        if w > pw {
                            w = pw;
                            h = w / ratio;
                        }
                    }
                    "Both" => {
                        h = ph;
                        w = h * ratio;
                        if w < pw {
                            w = pw;
                            h = w / ratio;
                        }
                    }
                    _ => {}
                }
            }
            let (w, h) = (w.ceil(), h.ceil());
            if c.b(3) {
                c.set(13, (pw - w) / 2.0);
                c.set(14, (ph - h) / 2.0);
            } else {
                c.set(13, 0.0);
                c.set(14, 0.0);
            }
            if last != Some((w, h)) {
                last = Some((w, h));
                c.set(11, w);
                c.set(12, h);
            }
            c.trig(10);
        }
        _ => {}
    })
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.AspectRatio (old op, in exports only): letterboxes the viewport to an aspect ratio and
// sets a 45° (radians, as cables passes it) perspective for the children.

const ASPECT_RATIOS: [(&str, f64); 10] = [
    ("1:2", 1.0 / 2.0), ("1", 1.0), ("5:4", 5.0 / 4.0), ("4:3", 4.0 / 3.0), ("3:2", 3.0 / 2.0), ("11:8", 11.0 / 8.0),
    ("16:9", 16.0 / 9.0), ("2:1", 2.0), ("21:9", 21.0 / 9.0), ("custom", 0.0),
];

struct AspectRatio {
    trigger: PortId,
    out_w: PortId,
    out_h: PortId,
    ratio: PortId,
    custom: PortId,
    use_vp: PortId,
    tex_w: PortId,
    tex_h: PortId,
    aspect: f64,
}

pub fn aspect_ratio(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let mut op = AspectRatio {
        trigger: b.out_trigger("trigger"),
        out_w: b.out_number("Width"),
        out_h: b.out_number("Height"),
        ratio: b.in_string("Aspect Ratio", "1:2"),
        custom: b.in_float("Custom", 1.777777),
        use_vp: b.in_bool("use viewport size", true),
        tex_w: b.in_float("texture width", 512.0),
        tex_h: b.in_float("texture height", 512.0),
        aspect: 1.0,
    };
    op.update_ratio(b.e);
    Box::new(op)
}

impl AspectRatio {
    fn update_ratio(&mut self, e: &Engine) {
        let sel = e.get(self.ratio).as_str();
        if sel == "custom" {
            self.aspect = e.num(self.custom).abs();
        } else if let Some((_, v)) = ASPECT_RATIOS.iter().find(|(t, _)| *t == sel) {
            self.aspect = *v;
        }
    }
}

impl Op for AspectRatio {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.ratio || p == self.custom {
            self.update_ratio(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let (mut cw, mut ch) = (e.cgl.width as f64, e.cgl.height as f64);
        if !e.bool(self.use_vp) {
            cw = e.num(self.tex_w);
            ch = e.num(self.tex_h);
        }
        let h = self.aspect;
        let (mut w, mut vh) = (ch * h, ch);
        let (mut x, mut y) = (0.0, 0.0);
        if w > cw {
            w = cw;
            vh = cw / h;
        }
        if w < cw {
            x = (cw - w) / 2.0;
        }
        if vh < ch {
            y = (ch - vh) / 2.0;
        }
        let (w, vh, x, y) = (w.ceil(), vh.ceil(), x.ceil(), y.ceil());
        e.set_num(self.out_w, w);
        e.set_num(self.out_h, vh);
        e.cgl.push_viewport(x as i32, y as i32, w as i32, vh as i32);
        e.cgl.set_projection(glm::perspective(45.0, h, 0.1, 1100.0));
        e.trigger(self.trigger);
        e.cgl.pop_viewport();
    }
}

// Ops.Gl.Performance -------------------------------------------------------------------------------

struct Performance {
    active: PortId,
    next: PortId,
    fps: PortId,
    frame_count: f64,
    /// Date.now() of the start of the current one-second window (0: not started)
    fps_start: f64,
}

pub fn performance(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    let active = b.in_bool("Active", true);
    b.in_bool("Visible", true);
    b.in_bool("Measure GPU", true);
    let next = b.out_trigger("childs");
    b.in_string("Position", "top");
    b.in_bool("Open", false);
    b.in_bool("Smooth Graph", true);
    b.in_float("Scale", 3.0);
    b.in_float("Size", 128.0);
    b.out_object("Canvas"); // the graph canvas of the overlay, which is not drawn here
    b.out_object("Count Per Second Data");
    let fps = b.out_number("FPS");
    Box::new(Performance { active, next, fps, frame_count: 0.0, fps_start: 0.0 })
}

impl Op for Performance {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.bool(self.active) {
            self.frame_count += 1.0;
            // Date.now() on the patch clock (the frame protocol's virtual Date.now)
            let now = 1_700_000_000_000.0 + e.now * 1000.0;
            if self.fps_start == 0.0 {
                self.fps_start = now;
            }
            if now - self.fps_start >= 1000.0 {
                e.set_num(self.fps, self.frame_count);
                self.frame_count = 0.0;
                self.fps_start = now;
            }
        }
        e.trigger(self.next);
    }
}

// Ops.Gl.SaveScreenShot_v3 -------------------------------------------------------------------------

struct SaveScreenShotV3 {
    finished: PortId,
}

pub fn save_screenshot_v3(b: &mut Builder) -> Box<dyn Op> {
    b.in_string("Filename", "cables");
    b.in_trigger("Screenshot");
    Box::new(SaveScreenShotV3 { finished: b.out_trigger("Finished") })
}

impl Op for SaveScreenShotV3 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // No file is written. The browser fires "Finished" once the download was started
        // (asynchronously, >= 100 ms later); here it follows the request directly.
        e.trigger(self.finished);
    }
}

pub fn viewport_size(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Exec"), OT("Next"), ON("X", 0.0), ON("Y", 0.0), ON("Width", 0.0), ON("Height", 0.0)], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let vp = c.e.cgl.viewport;
            for k in 0..4 {
                c.set(2 + k, vp[k] as f64);
            }
            c.trig(1);
        }
    })
}

pub fn overwrite_viewport_size(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Exec"), OT("next"), F("Width", 1920.0), F("Height", 1080.0)], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let old = c.e.cgl.viewport;
            let (w, h) = (c.n(2) as i32, c.n(3) as i32);
            c.e.cgl.set_viewport([0, 0, w, h]);
            c.trig(1);
            c.e.cgl.set_viewport([0, 0, old[2], old[3]]);
        }
    })
}

/// The canvas is the render size; pixel density 1 (the reference renders at deviceScaleFactor 1).
pub fn canvas_info_v3(b: &mut Builder) -> Box<dyn Op> {
    let ports = [ON("CSS Width", 0.0), ON("CSS Height", 0.0), ON("Pixel Ratio", 0.0), ON("Pixel Width", 0.0), ON("Pixel Height", 0.0), ON("Aspect Ratio", 0.0), ON("Landscape", 0.0), OO("Canvas"), OO("Canvas Parent"), OT("Resized")];
    func(b, &ports, true, |c, ev| {
        if ev == Ev::Init {
            let (w, h) = (c.e.cgl.width as f64, c.e.cgl.height as f64);
            c.set(1, h);
            c.set(0, w);
            c.set(3, w);
            c.set(4, h);
            c.set(2, 1.0);
            c.set(5, w / h);
            c.set(6, if w > h { 1.0 } else { 0.0 });
        }
    })
}

// Ops.Gl.CanvasInfo ------------------------------------------------------------------------------
// The native canvas has pixel density 1 (as MainLoop_v2), so Display and CSS units agree. Canvas
// element outputs stay empty.

struct CanvasInfo {
    width: PortId,
    height: PortId,
    pixel_ratio: PortId,
    aspect: PortId,
    landscape: PortId,
}

pub fn canvas_info(b: &mut Builder) -> Box<dyn Op> {
    let width = b.out_number("width");
    let height = b.out_number("height");
    b.in_string("Pixel Unit", "Display");
    let mut op = CanvasInfo {
        width,
        height,
        pixel_ratio: b.out_number("Pixel Ratio"),
        aspect: b.out_number("Aspect Ratio"),
        landscape: b.out_number("Landscape"),
    };
    b.out_object("Canvas");
    b.out_object("Canvas Parent");
    op.update(b.e);
    Box::new(op)
}

impl CanvasInfo {
    fn update(&mut self, e: &mut Engine) {
        let (w, h) = (e.cgl.width as f64, e.cgl.height as f64);
        e.set_num(self.height, h);
        e.set_num(self.width, w);
        e.set_num(self.pixel_ratio, 1.0);
        e.set_num(self.aspect, w / h);
        e.set_num(self.landscape, if w > h { 1.0 } else { 0.0 });
    }
}

impl Op for CanvasInfo {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e);
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        self.update(e); // cgl "resize": the canvas size is final once the patch is loaded
    }
}

// Ops.Gl.TriggerOnCanvasResize -------------------------------------------------------------------
// The reference canvas gets its size once after the patch loaded (cgl "resize" before frame 1);
// the native canvas keeps its size after that, so the op triggers once, before the first frame.

struct TriggerOnCanvasResize {
    resized: PortId,
    fired: bool,
}

pub fn trigger_on_canvas_resize(b: &mut Builder) -> Box<dyn Op> {
    let resized = b.out_trigger("Resized");
    b.before_frame();
    Box::new(TriggerOnCanvasResize { resized, fired: false })
}

impl Op for TriggerOnCanvasResize {
    fn before_frame(&mut self, e: &mut Engine, _now: f64) {
        if !self.fired {
            self.fired = true;
            e.trigger(self.resized);
        }
    }
}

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
