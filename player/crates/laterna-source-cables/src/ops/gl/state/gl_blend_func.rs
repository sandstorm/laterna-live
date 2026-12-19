use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use laterna_base_gl as gl;

/// gl[name] for GlBlendFunc's dropdowns (an unknown name is undefined, which WebGL takes as 0: ZERO)
fn blend_factor(name: &str) -> gl::GLenum {
    use laterna_base_gl::*;
    match name {
        "ONE" => ONE,
        "SRC_COLOR" => SRC_COLOR,
        "ONE_MINUS_SRC_COLOR" => ONE_MINUS_SRC_COLOR,
        "SRC_ALPHA" => SRC_ALPHA,
        "ONE_MINUS_SRC_ALPHA" => ONE_MINUS_SRC_ALPHA,
        "DST_ALPHA" => DST_ALPHA,
        "ONE_MINUS_DST_ALPHA" => ONE_MINUS_DST_ALPHA,
        "DST_COLOR" => DST_COLOR,
        "ONE_MINUS_DST_COLOR" => ONE_MINUS_DST_COLOR,
        "SRC_ALPHA_SATURATE" => SRC_ALPHA_SATURATE,
        "CONSTANT_COLOR" => CONSTANT_COLOR,
        "ONE_MINUS_CONSTANT_COLOR" => ONE_MINUS_CONSTANT_COLOR,
        "CONSTANT_ALPHA" => CONSTANT_ALPHA,
        "ONE_MINUS_CONSTANT_ALPHA" => ONE_MINUS_CONSTANT_ALPHA,
        _ => ZERO,
    }
}

pub fn gl_blend_func(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("Exec"), S("Src RGB", "SRC_COLOR"), S("Dst RGB", "ONE_MINUS_SRC_COLOR"), S("Src Alpha", "SRC_ALPHA"), S("Dst Alpha", "DST_ALPHA"), S("Blend Equation", ""), OT("Next")];
    func(b, &ports, false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        use laterna_base_gl::*;
        c.e.cgl.push_blend(true);
        c.e.cgl.push_blend_mode(crate::cgl::BLEND_NORMAL, false);
        let eq = match c.s(5).as_str() {
            "Add" => Some(FUNC_ADD),
            "Sub" => Some(FUNC_SUBTRACT),
            "Reverse Sub" => Some(FUNC_REVERSE_SUBTRACT),
            "Min" => Some(MIN),
            "Max" => Some(MAX),
            _ => None,
        };
        let f = [1, 2, 3, 4].map(|i| blend_factor(&c.s(i)));
        let gl = &c.e.cgl.gl;
        unsafe {
            if let Some(eq) = eq {
                (gl.BlendEquationSeparate)(eq, eq);
            }
            (gl.BlendFuncSeparate)(f[0], f[1], f[2], f[3]);
        }
        c.trig(6);
        c.e.cgl.pop_blend_mode();
        c.e.cgl.pop_blend();
    })
}
