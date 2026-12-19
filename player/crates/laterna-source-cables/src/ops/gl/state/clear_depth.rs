//! Ops.Gl.ClearDepth

use crate::engine::{Builder, Engine, Op, PortId};
use laterna_base_gl as gl;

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
