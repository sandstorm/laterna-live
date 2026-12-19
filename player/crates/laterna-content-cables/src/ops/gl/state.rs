//! Ops.Gl.* / Ops.Graphics.*: GL state around the children (clear, depth test, blending, colour mask, culling, layers).

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use laterna_base_gl as gl;

// --- GL state -------------------------------------------------------------------------------------

pub fn face_culling_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), OT("trigger"), S("Discard", "Back Sides"), B("Active", true)], false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let face = match c.s(2).as_str() {
            "Front Sides" => laterna_base_gl::FRONT,
            "All" => laterna_base_gl::FRONT_AND_BACK,
            _ => laterna_base_gl::BACK,
        };
        let on = c.b(3);
        c.e.cgl.push_cull_face(on);
        c.e.cgl.push_cull_face_facing(face);
        c.trig(1);
        c.e.cgl.pop_cull_face();
        c.e.cgl.pop_cull_face_facing();
    })
}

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
            (gl.BlendEquationSeparate)(laterna_base_gl::FUNC_ADD, laterna_base_gl::FUNC_ADD);
            (gl.BlendFuncSeparate)(laterna_base_gl::SRC_ALPHA, laterna_base_gl::ONE_MINUS_SRC_ALPHA, laterna_base_gl::ONE, laterna_base_gl::ONE_MINUS_SRC_ALPHA);
        }
    })
}

/// gl[name] for GlBlendFunc's dropdowns (an unknown name is undefined, which WebGL takes as 0: ZERO)
fn blend_factor(name: &str) -> laterna_base_gl::GLenum {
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

pub fn color_mask(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Execute"), B("Red", true), B("Green", true), B("Blue", true), B("Alpha", true), OT("Next")], false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let m = [1, 2, 3, 4].map(|i| c.b(i) as u8);
        unsafe { (c.e.cgl.gl.ColorMask)(m[0], m[1], m[2], m[3]) };
        c.trig(5);
        unsafe { (c.e.cgl.gl.ColorMask)(1, 1, 1, 1) };
    })
}

// Ops.Gl.ClearColor ------------------------------------------------------------------------------

pub(crate) struct ClearColor {
    pub(crate) trigger: PortId,
    pub(crate) depth: PortId,
    pub(crate) rgba: [PortId; 4],
}

pub fn clear_color(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(ClearColor {
        trigger: b.out_trigger("trigger"),
        depth: b.in_bool("Clear Depth", true),
        rgba: [b.in_float("r", 0.1), b.in_float("g", 0.1), b.in_float("b", 0.1), b.in_float("a", 1.0)],
    })
}

impl Op for ClearColor {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let c = self.rgba.map(|p| e.num(p) as f32);
        e.cgl.clear(c[0], c[1], c[2], c[3], e.bool(self.depth));
        e.trigger(self.trigger);
    }
}

// Ops.Graphics.DepthTest / Ops.Gl.DepthTest ------------------------------------------------------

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

// Ops.Gl.LayerSequence ---------------------------------------------------------------------------
// Triggers each linked output in order, clearing the depth buffer before each one.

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

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.BlendMode", blend_mode);
    r.insert("Ops.Gl.ClearColor", clear_color);
    r.insert("Ops.Gl.ClearDepth", clear_depth);
    r.insert("Ops.Gl.ColorMask", color_mask);
    r.insert("Ops.Gl.DepthTest", depth_test);
    r.insert("Ops.Gl.FaceCulling_v2", face_culling_v2);
    r.insert("Ops.Gl.GlBlendFunc", gl_blend_func);
    r.insert("Ops.Gl.LayerSequence", layer_sequence);
    r.insert("Ops.Graphics.DepthTest", depth_test);
}
