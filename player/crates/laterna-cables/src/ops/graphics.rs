//! Main loop, clearing, transforms and materials.

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId, MAX_CELLS, MAX_TRIES};
use crate::gl;
use crate::glm::{self, DEG2RAD};

// Ops.Gl.MainLoop_v2 -----------------------------------------------------------------------------

struct MainLoopV2 {
    fps_limit: PortId,
    transparent: PortId,
    active: PortId,
    trigger: PortId,
    width: PortId,
    height: PortId,
    density: PortId,
}

pub fn main_loop_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_float("Max Pixel Density (DPR)", 2.0);
    let fps_limit = b.in_float("FPS Limit", 0.0);
    b.in_bool("Reduce FPS unfocussed", false);
    let op = MainLoopV2 {
        fps_limit,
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
        e.fps_limit = e.num(self.fps_limit); // op.patch.config.fpsLimit = getFpsLimit()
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

// Ops.Gl.Shader.BasicMaterial_v2 -----------------------------------------------------------------

struct BasicMaterialV2 {
    trigger: PortId,
    rgba: [PortId; 4],
    texture: PortId,
    colorize: PortId,
    opacity: PortId,
    mask_source: PortId,
    alpha_tc: PortId,
    discard: PortId,
    repeat_offset: [PortId; 4],
    billboard: PortId,
    shader: ShaderId,
}

pub fn basic_material_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let trigger = b.out_trigger("trigger");
    b.out_object("shader");
    let mut s = Shader::new("basicmaterialnew", include_str!("../../shaders/ops/Ops.Gl.Shader.BasicMaterial_v2/att_basicmaterial.vert"), include_str!("../../shaders/ops/Ops.Gl.Shader.BasicMaterial_v2/att_basicmaterial.frag"));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    // default colour: Math.random() for r, g, b in port order
    let (r, g, bl) = (b.random(), b.random(), b.random());
    let rgba = [b.in_float("r", r), b.in_float("g", g), b.in_float("b", bl), b.in_float("a", 1.0)];
    s.add_uniform(Stage::Undeclared, "color", UniformValue::F4([0.0; 4]));
    let texture = b.in_texture("texture");
    let colorize = b.in_bool("colorizeTexture", false);
    let opacity = b.in_texture("textureOpacity");
    let mask_source = b.in_string("Alpha Mask Source", "Luminance");
    let alpha_tc = b.in_bool("Opacity TexCoords Transform", false);
    let discard = b.in_bool("Discard Transparent Pixels", false);
    let repeat_offset = [b.in_float("diffuseRepeatX", 1.0), b.in_float("diffuseRepeatY", 1.0), b.in_float("Tex Offset X", 0.0), b.in_float("Tex Offset Y", 0.0)];
    for name in ["diffuseRepeatX", "diffuseRepeatY", "texOffsetX", "texOffsetY"] {
        s.add_uniform(Stage::Undeclared, name, UniformValue::F1(0.0));
    }
    let billboard = b.in_bool("billboard", false);
    let shader = b.e.cgl.add_shader(s);
    Box::new(BasicMaterialV2 { trigger, rgba, texture, colorize, opacity, mask_source, alpha_tc, discard, repeat_offset, billboard, shader })
}

impl Op for BasicMaterialV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let c = self.rgba.map(|p| e.num(p) as f32);
        let t = self.repeat_offset.map(|p| e.num(p) as f32);
        let (tex, opac) = (e.texture(self.texture), e.texture(self.opacity));
        let mask = e.get(self.mask_source).as_str();
        let defines = [
            ("HAS_TEXTURE_DIFFUSE", tex.is_some()),
            ("HAS_TEXTURE_OPACITY", opac.is_some()),
            ("ALPHA_MASK_ALPHA", mask == "A"),
            ("ALPHA_MASK_LUMI", mask == "Luminance"),
            ("ALPHA_MASK_R", mask == "R"),
            ("ALPHA_MASK_G", mask == "G"),
            ("ALPHA_MASK_B", mask == "B"),
            ("COLORIZE_TEXTURE", e.bool(self.colorize)),
            ("DISCARDTRANS", e.bool(self.discard)),
            ("TRANSFORMALPHATEXCOORDS", e.bool(self.alpha_tc)),
            ("BILLBOARD", e.bool(self.billboard)),
        ];
        let s = &mut e.cgl.shaders[self.shader];
        s.set_uniform("color", UniformValue::F4(c));
        for (name, v) in [("diffuseRepeatX", t[0]), ("diffuseRepeatY", t[1]), ("texOffsetX", t[2]), ("texOffsetY", t[3])] {
            s.set_uniform(name, UniformValue::F1(v));
        }
        for (d, on) in defines {
            s.toggle_define(d, on);
        }
        // texture uniforms exist while a texture is set (updateDiffuseTexture / updateOpacity)
        for (name, slot, on) in [("texDiffuse", 0, tex.is_some()), ("texOpacity", 1, opac.is_some())] {
            let has = s.uniforms.iter().any(|u| u.name == name);
            if on && !has {
                s.add_uniform(Stage::Undeclared, name, UniformValue::Tex(slot));
            } else if !on && has {
                s.remove_uniform(name);
            }
        }
        s.pop_textures();
        if let Some(t) = tex {
            s.push_texture("texDiffuse", t);
        }
        if let Some(t) = opac {
            s.push_texture("texOpacity", t);
        }
        e.cgl.push_shader(self.shader);
        e.trigger(self.trigger);
        e.cgl.pop_shader();
    }
}

// Ops.Gl.Shader.BasicMaterial_v3 -----------------------------------------------------------------

struct BasicMaterialV3 {
    trigger: PortId,
    rgba: [PortId; 4],
    repeat_offset: [PortId; 4],
    texture: PortId,
    colorize: PortId,
    vertex_colors: PortId,
    opacity: PortId,
    mask_source: PortId,
    alpha_tc: PortId,
    discard: PortId,
    crop: PortId,
    billboard: PortId,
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
    s.gltf_props = [Some("color"), None, None];
    // materialPropUniforms (diffuseTexture is texDiffuse while a texture is linked; only a pushed one is replaced)
    s.mat_props = Some(crate::cgl::MatPropUniforms { diffuse_color: Some("color"), tex_transform: Some("texTransform"), diffuse_texture: Some("texDiffuse"), ..Default::default() });
    let texture = b.in_texture("texture");
    let colorize = b.in_bool("colorizeTexture", false);
    let vertex_colors = b.in_bool("Vertex Colors", false);
    let opacity = b.in_texture("textureOpacity");
    let mask_source = b.in_string("Alpha Mask Source", "Luminance");
    let alpha_tc = b.in_bool("Opacity TexCoords Transform", false);
    let discard = b.in_bool("Discard Transparent Pixels", false);
    let repeat_offset = [b.in_float("diffuseRepeatX", 1.0), b.in_float("diffuseRepeatY", 1.0), b.in_float("Tex Offset X", 0.0), b.in_float("Tex Offset Y", 0.0)];
    let crop = b.in_bool("Crop TexCoords", false);
    s.add_uniform(Stage::Frag, "texTransform", UniformValue::F4([1.0, 1.0, 0.0, 0.0]));
    let billboard = b.in_bool("billboard", false);
    // updateDefines() with default port values: only the luminance alpha mask is on.
    s.toggle_define("ALPHA_MASK_LUMI", true);
    let shader = b.e.cgl.add_shader(s);
    Box::new(BasicMaterialV3 { trigger, rgba, repeat_offset, texture, colorize, vertex_colors, opacity, mask_source, alpha_tc, discard, crop, billboard, shader })
}

impl Op for BasicMaterialV3 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let c = self.rgba.map(|p| e.num(p) as f32);
        let t = self.repeat_offset.map(|p| e.num(p) as f32);
        let (tex, opac) = (e.texture(self.texture), e.texture(self.opacity));
        let mask = e.get(self.mask_source).as_str();
        // updateDiffuseTexture / updateOpacity / updateDefines
        let defines = [
            ("HAS_TEXTURE_DIFFUSE", tex.is_some()),
            ("HAS_TEXTURE_OPACITY", opac.is_some()),
            ("VERTEX_COLORS", e.bool(self.vertex_colors)),
            ("CROP_TEXCOORDS", e.bool(self.crop)),
            ("COLORIZE_TEXTURE", e.bool(self.colorize)),
            ("TRANSFORMALPHATEXCOORDS", e.bool(self.alpha_tc)),
            ("DISCARDTRANS", e.bool(self.discard)),
            ("BILLBOARD", e.bool(self.billboard)),
            ("ALPHA_MASK_ALPHA", mask == "A"),
            ("ALPHA_MASK_IALPHA", mask == "1-A"),
            ("ALPHA_MASK_IR", mask == "1-R"),
            ("ALPHA_MASK_LUMI", mask == "Luminance"),
            ("ALPHA_MASK_R", mask == "R"),
            ("ALPHA_MASK_G", mask == "G"),
            ("ALPHA_MASK_B", mask == "B"),
        ];
        let s = &mut e.cgl.shaders[self.shader];
        s.set_uniform("color", UniformValue::F4(c));
        s.set_uniform("texTransform", UniformValue::F4(t));
        for (d, on) in defines {
            s.toggle_define(d, on);
        }
        // texture uniforms exist while a texture is set
        for (name, on) in [("texDiffuse", tex.is_some()), ("texOpacity", opac.is_some())] {
            let has = s.uniforms.iter().any(|u| u.name == name);
            if on && !has {
                s.add_uniform(Stage::Undeclared, name, UniformValue::Tex(0));
            } else if !on && has {
                s.remove_uniform(name);
            }
        }
        s.pop_textures();
        if let Some(t) = tex {
            s.push_texture("texDiffuse", t);
        }
        if let Some(t) = opac {
            s.push_texture("texOpacity", t);
        }
        e.cgl.push_shader(self.shader);
        e.trigger(self.trigger);
        e.cgl.pop_shader();
    }
}

// Ops.Gl.MainLoop (v1) ---------------------------------------------------------------------------

struct MainLoopV1 {
    fps_limit: PortId,
    clear: PortId,
    clear_alpha: PortId,
    active: PortId,
    trigger: PortId,
    width: PortId,
    height: PortId,
}

pub fn main_loop_v1(b: &mut Builder) -> Box<dyn Op> {
    let fps_limit = b.in_float("FPS Limit", 0.0);
    let trigger = b.out_trigger("trigger");
    let width = b.out_number("width");
    let height = b.out_number("height");
    b.in_bool("Reduce FPS not focussed", false);
    b.in_bool("Reduce FPS loading", false);
    let op = MainLoopV1 {
        fps_limit,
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
        // getFpsLimit(): "Reduce FPS loading" does not apply (assets are loaded before frame 1)
        e.fps_limit = e.num(self.fps_limit);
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

// Ops.Gl.RandomCluster ---------------------------------------------------------------------------

struct RandomCluster {
    num: PortId,
    seed: PortId,
    round: PortId,
    size: PortId,
    scale: [PortId; 3],
    trigger: PortId,
    idx: PortId,
    rnd: PortId,
    rot: [PortId; 3],
    scroll_x: PortId,
    /// vec3.fromValues: Float32Array
    randoms: Vec<[f32; 3]>,
    orig: Vec<[f32; 3]>,
    rots: Vec<[f32; 3]>,
    floats: Vec<f64>,
}

pub fn random_cluster(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    let num = b.in_float("num", 0.0);
    let mut op = RandomCluster {
        num,
        seed: b.in_float("random seed", 1.5),
        round: b.in_bool("round", false),
        size: b.in_float("size", 10.0),
        scale: [b.in_float("scaleX", 1.0), b.in_float("scaleY", 1.0), b.in_float("scaleZ", 1.0)],
        trigger: b.out_trigger("trigger"),
        idx: b.out_number("index"),
        rnd: b.out_number("rnd"),
        rot: [b.in_float("Rotate X", 1.0), b.in_float("Rotate Y", 1.0), b.in_float("Rotate Z", 1.0)],
        scroll_x: b.in_float("Scroll X", 0.0),
        randoms: vec![],
        orig: vec![],
        rots: vec![],
        floats: vec![],
    };
    // num.set(100) after the onChange handlers are assigned: runs reset()
    b.e.set_num(num, 100.0);
    op.reset(b.e);
    Box::new(op)
}

impl RandomCluster {
    fn random_pos(&self, e: &mut Engine) -> [f32; 3] {
        let size = e.num(self.size);
        let mut v = [0f32; 3];
        for (i, s) in self.scale.iter().enumerate() {
            let s = e.num(*s);
            v[i] = (s * (e.seeded_random() - 0.5) * size) as f32;
        }
        v
    }
    fn reset(&mut self, e: &mut Engine) {
        self.randoms.clear();
        self.rots.clear();
        self.floats.clear();
        self.orig.clear();
        e.random_seed = e.num(self.seed);
        let make_round = e.bool(self.round);
        let size = e.num(self.size);
        let deg2rad = std::f64::consts::PI / 180.0;
        let mut i = 0.0;
        let num = e.limit("RandomCluster", e.num(self.num), MAX_CELLS);
        while i < num {
            let f = e.seeded_random();
            self.floats.push(f);
            let mut v = self.random_pos(e);
            let len = |v: &[f32; 3]| (v.iter().map(|x| (*x as f64) * (*x as f64)).sum::<f64>()).sqrt();
            if make_round && size > 0.0 {
                for _ in 0..MAX_TRIES {
                    if !(len(&v) > size / 2.0) {
                        break;
                    }
                    v = self.random_pos(e);
                }
            }
            self.orig.push(v);
            self.randoms.push(v);
            let mut r = [0f32; 3];
            for (k, p) in self.rot.iter().enumerate() {
                r[k] = (e.seeded_random() * 360.0 * deg2rad * e.num(*p)) as f32;
            }
            self.rots.push(r);
            i += 1.0;
        }
    }
}

impl Op for RandomCluster {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p != self.scroll_x {
            self.reset(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let scroll = e.num(self.scroll_x);
        if scroll != 0.0 {
            let size = e.num(self.size);
            for i in 0..self.orig.len() {
                let x = self.orig[i][0] as f64 + scroll;
                self.randoms[i][0] = ((x as f32 as f64) % size - size / 2.0) as f32;
            }
        }
        for i in 0..self.randoms.len() {
            e.cgl.push_model_matrix();
            e.cgl.m_matrix = glm::translate(&e.cgl.m_matrix, self.randoms[i]);
            let [rx, ry, rz] = self.rots[i];
            if rx != 0.0 {
                e.cgl.m_matrix = glm::rotate_x(&e.cgl.m_matrix, rx as f64);
            }
            if ry != 0.0 {
                e.cgl.m_matrix = glm::rotate_y(&e.cgl.m_matrix, ry as f64);
            }
            if rz != 0.0 {
                e.cgl.m_matrix = glm::rotate_z(&e.cgl.m_matrix, rz as f64);
            }
            e.set_num(self.idx, i as f64);
            e.set_num(self.rnd, self.floats[i]);
            e.trigger(self.trigger);
            e.cgl.pop_model_matrix();
        }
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
