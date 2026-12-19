use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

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

// Ops.Gl.CanvasInfo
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
