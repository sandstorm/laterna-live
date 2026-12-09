//! Main loop, clearing, transforms and materials.

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::gl;
use crate::glm::{self, DEG2RAD};

// Ops.Gl.MainLoop_v2 -----------------------------------------------------------------------------

struct MainLoopV2 {
    transparent: PortId,
    active: PortId,
    trigger: PortId,
    width: PortId,
    height: PortId,
    density: PortId,
}

pub fn main_loop_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_float("Max Pixel Density (DPR)", 2.0);
    b.in_float("FPS Limit", 0.0);
    b.in_bool("Reduce FPS unfocussed", false);
    let op = MainLoopV2 {
        transparent: b.in_bool("Transparent", false),
        active: b.in_bool("Active", true),
        trigger: {
            b.in_bool("Focus canvas", true);
            b.out_trigger("trigger")
        },
        width: b.out_number("width"),
        height: b.out_number("height"),
        density: b.out_number("Pixel Density"),
    };
    b.anim_frame();
    Box::new(op)
}

impl Op for MainLoopV2 {
    fn anim_frame(&mut self, e: &mut Engine, _t: f64) {
        if !e.bool(self.active) {
            return;
        }
        let (w, h) = (e.cgl.width as f64, e.cgl.height as f64);
        e.set_num(self.width, w);
        e.set_num(self.height, h);
        e.cgl.render_start();
        e.exec_frame_once(); // --- materials: next-frame callbacks (renderStart)
        let transparent = e.bool(self.transparent);
        e.cgl.clear(0.0, 0.0, 0.0, if transparent { 0.0 } else { 1.0 }, true);
        e.trigger(self.trigger);
        e.cgl.render_end();
        if !transparent {
            // force alpha to 1 everywhere
            let g = &e.cgl.gl;
            unsafe {
                (g.ClearColor)(1.0, 1.0, 1.0, 1.0);
                (g.ColorMask)(0, 0, 0, 1);
                (g.Clear)(gl::COLOR_BUFFER_BIT);
                (g.ColorMask)(1, 1, 1, 1);
            }
        }
        e.set_num(self.density, 1.0);
    }
}

// Ops.Gl.ClearColor ------------------------------------------------------------------------------

struct ClearColor {
    trigger: PortId,
    depth: PortId,
    rgba: [PortId; 4],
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

// Ops.Graphics.Transform -------------------------------------------------------------------------

struct Transform {
    pos: [PortId; 3],
    scale: PortId,
    rot: [PortId; 3],
    trigger: PortId,
    matrix: glm::Mat4,
    dirty: bool,
}

pub fn transform(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(Transform {
        pos: [b.in_float("posX", 0.0), b.in_float("posY", 0.0), b.in_float("posZ", 0.0)],
        scale: b.in_float("scale", 1.0),
        rot: [b.in_float("rotX", 0.0), b.in_float("rotY", 0.0), b.in_float("rotZ", 0.0)],
        trigger: b.out_trigger("trigger"),
        matrix: glm::identity(),
        dirty: true,
    })
}

impl Op for Transform {
    fn changed(&mut self, _e: &mut Engine, _p: PortId) {
        self.dirty = true;
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.dirty {
            let pos = self.pos.map(|p| e.num(p) as f32);
            let mut m = glm::identity();
            if pos != [0.0; 3] {
                m = glm::translate(&m, pos);
            }
            let r = self.rot.map(|p| e.num(p));
            if r[0] != 0.0 { m = glm::rotate_x(&m, r[0] * DEG2RAD); }
            if r[1] != 0.0 { m = glm::rotate_y(&m, r[1] * DEG2RAD); }
            if r[2] != 0.0 { m = glm::rotate_z(&m, r[2] * DEG2RAD); }
            let s = e.num(self.scale) as f32;
            m = glm::scale(&m, [s, s, s]);
            self.matrix = m;
            self.dirty = false;
        }
        e.cgl.push_model_matrix();
        e.cgl.transform_model(&self.matrix);
        e.trigger(self.trigger);
        e.cgl.pop_model_matrix();
    }
}

// Ops.Gl.Matrix.Scale ----------------------------------------------------------------------------

struct Scale {
    s: [PortId; 4],
    trigger: PortId,
}

pub fn scale(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(Scale {
        s: [b.in_float("scale", 1.0), b.in_float("x", 1.0), b.in_float("y", 1.0), b.in_float("z", 1.0)],
        trigger: b.out_trigger("trigger"),
    })
}

impl Op for Scale {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let [s, x, y, z] = self.s.map(|p| e.num(p));
        e.cgl.push_model_matrix();
        e.cgl.scale_model([(s * x) as f32, (s * y) as f32, (s * z) as f32]);
        e.trigger(self.trigger);
        e.cgl.pop_model_matrix();
    }
}

// Ops.Gl.Matrix.Translate ------------------------------------------------------------------------

struct Translate {
    trigger: PortId,
    xyz: [PortId; 3],
}

pub fn translate(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(Translate {
        trigger: b.out_trigger("trigger"),
        xyz: [b.in_float("x", 0.0), b.in_float("y", 0.0), b.in_float("z", 0.0)],
    })
}

impl Op for Translate {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let v = self.xyz.map(|p| e.num(p) as f32);
        e.cgl.push_model_matrix();
        e.cgl.m_matrix = glm::translate(&e.cgl.m_matrix, v);
        e.trigger(self.trigger);
        e.cgl.pop_model_matrix();
    }
}

// Ops.Gl.Shader.BasicMaterial_v3 -----------------------------------------------------------------

struct BasicMaterialV3 {
    trigger: PortId,
    rgba: [PortId; 4],
    repeat_offset: [PortId; 4],
    shader: ShaderId,
}

pub fn basic_material_v3(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let trigger = b.out_trigger("trigger");
    b.out_object("shader");
    let mut s = Shader::new("basicmaterial", include_str!("../../shaders/ops/Ops.Gl.Shader.BasicMaterial_v3/att_basicmaterial.vert"), include_str!("../../shaders/ops/Ops.Gl.Shader.BasicMaterial_v3/att_basicmaterial.frag"));
    s.add_attribute("vec3", "vPosition", None);
    s.add_attribute("vec2", "attrTexCoord", None);
    s.add_attribute("vec3", "attrVertNormal", Some("norm"));
    s.add_attribute("float", "attrVertIndex", None);
    // The default colour is Math.random(), drawn in port order like the JavaScript op.
    let (r, g, bl) = (b.random(), b.random(), b.random());
    let rgba = [b.in_float("r", r), b.in_float("g", g), b.in_float("b", bl), b.in_float("a", 1.0)];
    s.add_uniform(Stage::Frag, "color", UniformValue::F4([0.0; 4]));
    b.in_object("texture");
    b.in_bool("colorizeTexture", false);
    b.in_bool("Vertex Colors", false);
    b.in_object("textureOpacity");
    b.in_string("Alpha Mask Source", "Luminance");
    b.in_bool("Opacity TexCoords Transform", false);
    b.in_bool("Discard Transparent Pixels", false);
    let repeat_offset = [b.in_float("diffuseRepeatX", 1.0), b.in_float("diffuseRepeatY", 1.0), b.in_float("Tex Offset X", 0.0), b.in_float("Tex Offset Y", 0.0)];
    b.in_bool("Crop TexCoords", false);
    s.add_uniform(Stage::Frag, "texTransform", UniformValue::F4([1.0, 1.0, 0.0, 0.0]));
    b.in_bool("billboard", false);
    // updateDefines() with default port values: only the luminance alpha mask is on.
    s.toggle_define("ALPHA_MASK_LUMI", true);
    let shader = b.e.cgl.add_shader(s);
    Box::new(BasicMaterialV3 { trigger, rgba, repeat_offset, shader })
}

impl Op for BasicMaterialV3 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let c = self.rgba.map(|p| e.num(p) as f32);
        let t = self.repeat_offset.map(|p| e.num(p) as f32);
        let s = &mut e.cgl.shaders[self.shader];
        s.set_uniform("color", UniformValue::F4(c));
        s.set_uniform("texTransform", UniformValue::F4(t));
        e.cgl.push_shader(self.shader);
        e.trigger(self.trigger);
        e.cgl.pop_shader();
    }
}

// Ops.Gl.MainLoop (v1) ---------------------------------------------------------------------------

struct MainLoopV1 {
    clear: PortId,
    clear_alpha: PortId,
    active: PortId,
    trigger: PortId,
    width: PortId,
    height: PortId,
}

pub fn main_loop_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_float("FPS Limit", 0.0);
    let trigger = b.out_trigger("trigger");
    let width = b.out_number("width");
    let height = b.out_number("height");
    b.in_bool("Reduce FPS not focussed", false);
    b.in_bool("Reduce FPS loading", false);
    let op = MainLoopV1 {
        clear: b.in_bool("Clear", true),
        clear_alpha: b.in_bool("ClearAlpha", true),
        active: {
            b.in_bool("Fullscreen Button", false);
            b.in_bool("Active", true)
        },
        trigger,
        width,
        height,
    };
    b.in_bool("Hires Displays", false);
    b.anim_frame();
    Box::new(op)
}

impl Op for MainLoopV1 {
    fn anim_frame(&mut self, e: &mut Engine, _t: f64) {
        if !e.bool(self.active) {
            return;
        }
        let (w, h) = (e.cgl.width as f64, e.cgl.height as f64);
        e.set_num(self.width, w);
        e.set_num(self.height, h);
        e.cgl.render_start();
        e.exec_frame_once(); // --- materials: next-frame callbacks (renderStart)
        if e.bool(self.clear) {
            e.cgl.clear(0.0, 0.0, 0.0, 1.0, true);
        }
        e.trigger(self.trigger);
        e.cgl.render_end();
        if e.bool(self.clear_alpha) {
            let g = &e.cgl.gl;
            unsafe {
                (g.ClearColor)(1.0, 1.0, 1.0, 1.0);
                (g.ColorMask)(0, 0, 0, 1);
                (g.Clear)(gl::COLOR_BUFFER_BIT);
                (g.ColorMask)(1, 1, 1, 1);
            }
        }
    }
}
