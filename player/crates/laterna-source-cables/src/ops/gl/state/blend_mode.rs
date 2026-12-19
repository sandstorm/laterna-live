use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use laterna_base_gl as gl;

pub fn blend_mode(b: &mut Builder) -> Box<dyn Op> {
    use crate::cgl::*;
    func(b, &[T("Render"), S("Blendmode", "Normal"), B("Premultiplied", false), OT("Next")], false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let mode = match c.s(1).as_str() {
            "Normal" => BLEND_NORMAL,
            "Add" => BLEND_ADD,
            "Subtract" => BLEND_SUB,
            "Multiply" => BLEND_MUL,
            _ => BLEND_NONE,
        };
        let pm = c.b(2);
        c.e.cgl.push_blend_mode(mode, pm);
        c.e.cgl.push_blend(mode != BLEND_NONE);
        c.trig(3);
        c.e.cgl.pop_blend();
        c.e.cgl.pop_blend_mode();
        let gl = &c.e.cgl.gl;
        unsafe {
            (gl.BlendEquationSeparate)(gl::FUNC_ADD, gl::FUNC_ADD);
            (gl.BlendFuncSeparate)(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA, gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
        }
    })
}
