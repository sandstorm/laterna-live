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
