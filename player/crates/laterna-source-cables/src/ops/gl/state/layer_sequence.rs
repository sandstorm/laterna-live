//! Ops.Gl.LayerSequence
//! Triggers each linked output in order, clearing the depth buffer before each one.

use crate::engine::{Builder, Engine, Op, PortId};
use laterna_base_gl as gl;

struct LayerSequence {
    triggers: Vec<PortId>,
}

pub fn layer_sequence(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    b.in_trigger("Clean up connections");
    let triggers = (0..16).map(|i| b.out_trigger(&format!("trigger {}", i))).collect();
    Box::new(LayerSequence { triggers })
}

impl Op for LayerSequence {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if e.ports[p].name != "exe" {
            return;
        }
        for &t in &self.triggers {
            if e.is_linked(t) {
                unsafe { (e.cgl.gl.Clear)(gl::DEPTH_BUFFER_BIT) };
                e.trigger(t);
            }
        }
    }
}
