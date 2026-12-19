//! Ops.Graphics.DepthTest / Ops.Gl.DepthTest

use crate::engine::{Builder, Engine, Op, PortId};
use laterna_base_gl as gl;

struct DepthTest {
    enable: PortId,
    method: PortId,
    write: PortId,
    trigger: PortId,
    func: gl::GLenum,
}

pub fn depth_test(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    Box::new(DepthTest {
        enable: b.in_bool("Enable depth testing", true),
        method: b.in_string("Depth Test Method", "less or equal"),
        write: b.in_bool("Write to depth buffer", true),
        trigger: b.out_trigger("Next"),
        func: gl::LEQUAL,
    })
}

impl Op for DepthTest {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.method {
            // updateFunc: unknown names keep the previous function
            self.func = match e.get(self.method).as_str().as_str() {
                "never" => gl::NEVER,
                "always" => gl::ALWAYS,
                "less" => gl::LESS,
                "less or equal" => gl::LEQUAL,
                "greater" => gl::GREATER,
                "greater or equal" => gl::GEQUAL,
                "equal" => gl::EQUAL,
                "not equal" => gl::NOTEQUAL,
                _ => self.func,
            };
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        e.cgl.push_depth_test(e.bool(self.enable));
        e.cgl.push_depth_write(e.bool(self.write));
        e.cgl.push_depth_func(self.func);
        e.trigger(self.trigger);
        e.cgl.pop_depth_test();
        e.cgl.pop_depth_write();
        e.cgl.pop_depth_func();
    }
}
