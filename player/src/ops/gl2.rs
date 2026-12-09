//! gl2 group: small Gl ops (depth clear, texture switch).

use crate::engine::{Builder, Engine, Op, PortId};
use crate::gl;

// Ops.Gl.ClearDepth ------------------------------------------------------------------------------

struct ClearDepth {
    trigger: PortId,
}

pub fn clear_depth(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(ClearDepth { trigger: b.out_trigger("trigger") })
}

impl Op for ClearDepth {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        unsafe { (e.cgl.gl.Clear)(gl::DEPTH_BUFFER_BIT) };
        e.trigger(self.trigger);
    }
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

// Ops.Gl.Textures.SwitchTextures_v2 --------------------------------------------------------------
// The default texture is the empty (transparent) texture; the opaque temp texture used when
// "Default Texture Transparent" is off is not ported and falls back to the empty texture too.

struct SwitchTexturesV2 {
    num: PortId,
    next: PortId,
    out: PortId,
    textures: Vec<PortId>,
    last_index: i64,
}

pub fn switch_textures_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exec");
    let num = b.in_float("num", 0.0);
    b.in_bool("Default Texture Transparent", true);
    let next = b.out_trigger("Next");
    let out = b.out_texture("texture");
    let textures = (0..16).map(|i| b.in_texture(&format!("texture{i}"))).collect();
    Box::new(SwitchTexturesV2 { num, next, out, textures, last_index: -1 })
}

impl SwitchTexturesV2 {
    fn update(&mut self, e: &mut Engine, force: bool) {
        let n = e.num(self.num);
        let mut index = if n.is_finite() { n.trunc() as i64 } else { 0 };
        if !force && index == self.last_index {
            return;
        }
        if index < 0 || index > self.textures.len() as i64 - 1 {
            index = 0;
        }
        let tex = e.texture(self.textures[index as usize]).unwrap_or_else(|| e.cgl.empty_texture());
        e.set_texture(self.out, Some(tex));
        self.last_index = index;
    }
}

impl Op for SwitchTexturesV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        // texture ports and "Default Texture Transparent" force an update; num only acts on exec
        if p != self.num {
            self.update(e, true);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e, false);
        e.trigger(self.next);
    }
}
