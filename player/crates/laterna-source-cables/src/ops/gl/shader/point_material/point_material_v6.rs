//! Ops.Gl.Shader.PointMaterial_v6

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use laterna_base_gl as gl;
use super::shader_state::push_textures;

struct PointMaterialV6 {
    point_size: PortId,
    pixel_size: PortId,
    random_size: PortId,
    round: PortId,
    round_aa: PortId,
    scale_dist: PortId,
    rgba: [PortId; 4],
    vert_cols: PortId,
    texture: PortId,
    tex_mul_color: PortId,
    tex_mask: PortId,
    mask_chan: PortId,
    tex_colorize: PortId,
    colorize_random: PortId,
    tex_opacity: PortId,
    tex_point_size: PortId,
    ps_chan: PortId,
    ps_mul: PortId,
    ps_map: PortId,
    flip: PortId,
    atlas_xfade: PortId,
    atlas_repeat: PortId,
    atlas_lookup: PortId,
    tex_rot: PortId,
    min_point_size: PortId,
    trigger: PortId,
    shader: ShaderId,
}

pub fn point_material_v6(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let point_size = b.in_float("PointSize", 3.0);
    let pixel_size = b.in_bool("Size in Pixels", false);
    let random_size = b.in_float("Random Size", 0.0);
    let round = b.in_bool("Round", true);
    let round_aa = b.in_bool("Round Antialias", false);
    let scale_dist = b.in_bool("Scale by Distance", false);
    let (r, g, bl) = (b.random(), b.random(), b.random());
    let rgba = [b.in_float("r", r), b.in_float("g", g), b.in_float("b", bl), b.in_float("a", 1.0)];
    let mut op = PointMaterialV6 {
        point_size,
        pixel_size,
        random_size,
        round,
        round_aa,
        scale_dist,
        rgba,
        vert_cols: b.in_bool("Vertex Colors", false),
        texture: b.in_texture("texture"),
        tex_mul_color: b.in_bool("Colorize Texture", false),
        tex_mask: b.in_texture("Texture Mask"),
        mask_chan: b.in_string("Mask Channel", "R"),
        tex_colorize: b.in_texture("Texture Colorize"),
        colorize_random: b.in_bool("Colorize Randomize", false),
        tex_opacity: b.in_texture("Texture Opacity"),
        tex_point_size: b.in_texture("Texture Point Size"),
        ps_chan: b.in_string("Point Size Channel", "R"),
        ps_mul: b.in_float("Texture Point Size Mul", 1.0),
        ps_map: b.in_string("Map Size 0", "Black"),
        flip: b.in_bool("Flip Texture", false),
        atlas_xfade: b.in_bool("Atlas Cross Fade", false),
        atlas_repeat: b.in_float("Atlas Repeat X ", 1.0),
        atlas_lookup: b.in_texture("Atlas Lookup"),
        tex_rot: b.in_texture("Rotate Texture"),
        min_point_size: b.in_float("Min Point Size", 0.0),
        trigger: b.out_trigger("trigger"),
        shader: 0,
    };
    b.out_object("shader");
    let mut s = Shader::new("PointMaterial", shader!("ops/Ops.Gl.Shader.PointMaterial_v6/att_pointmat.vert"), shader!("ops/Ops.Gl.Shader.PointMaterial_v6/att_pointmat.frag"));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.define("MAKE_ROUND", "");
    for n in ["pointSize", "texPointSizeMul", "randomSize", "minPointSize"] {
        s.add_uniform(Stage::Undeclared, n, UniformValue::F1(0.0));
    }
    s.add_uniform(Stage::Undeclared, "color", UniformValue::F4([0.0; 4]));
    s.add_uniform(Stage::Undeclared, "atlasNumX", UniformValue::F1(1.0));
    s.add_uniform(Stage::Undeclared, "pixelRatio", UniformValue::F1(1.0));
    s.add_uniform(Stage::Undeclared, "canvasWidth", UniformValue::F1(0.0));
    s.add_uniform(Stage::Undeclared, "canvasHeight", UniformValue::F1(0.0));
    for n in ["diffTex", "texColorize", "texOpacity", "texPointSize", "texMask", "texAtlasLookup", "texRot"] {
        s.add_uniform(Stage::Undeclared, n, UniformValue::Tex(0));
    }
    // CGL.Shader defines HAS_TEXTURES when the shader has sampler uniforms
    s.define("HAS_TEXTURES", "");
    s.prim = Some(gl::POINTS);
    op.shader = b.e.cgl.add_shader(s);
    Box::new(op)
}

impl PointMaterialV6 {
    fn update_defines(&self, e: &mut Engine) {
        let use_atlas = e.num(self.atlas_repeat) > 1.0 || e.is_linked(self.atlas_lookup);
        let str_is = |e: &Engine, p: PortId, v: &str| e.get(p).as_str() == v;
        let defs = [
            ("USE_ATLAS", use_atlas),
            ("SCALE_BY_DISTANCE", e.bool(self.scale_dist)),
            ("MAKE_ROUND", e.bool(self.round)),
            ("MAKE_ROUNDAA", e.bool(self.round_aa)),
            ("ATLAS_XFADE", e.bool(self.atlas_xfade)),
            ("VERTEX_COLORS", e.bool(self.vert_cols)),
            ("RANDOM_COLORIZE", e.bool(self.colorize_random)),
            ("HAS_TEXTURE_DIFFUSE", e.texture(self.texture).is_some()),
            ("HAS_TEXTURE_MASK", e.is_linked(self.tex_mask)),
            ("HAS_TEXTURE_COLORIZE", e.is_linked(self.tex_colorize)),
            ("HAS_TEXTURE_OPACITY", e.is_linked(self.tex_opacity)),
            ("HAS_TEXTURE_POINTSIZE", e.is_linked(self.tex_point_size)),
            ("HAS_TEXTURE_ATLASLOOKUP", e.is_linked(self.atlas_lookup)),
            ("HAS_TEXTURE_ROT", e.is_linked(self.tex_rot)),
            ("TEXTURE_COLORIZE_MUL", e.bool(self.tex_mul_color)),
            ("FLIP_TEX", e.bool(self.flip)),
            ("TEXTURE_MASK_R", str_is(e, self.mask_chan, "R")),
            ("TEXTURE_MASK_A", str_is(e, self.mask_chan, "A")),
            ("TEXTURE_MASK_LUMI", str_is(e, self.mask_chan, "Luminance")),
            ("PIXELSIZE", e.bool(self.pixel_size)),
            ("POINTSIZE_CHAN_R", str_is(e, self.ps_chan, "R")),
            ("POINTSIZE_CHAN_G", str_is(e, self.ps_chan, "G")),
            ("POINTSIZE_CHAN_B", str_is(e, self.ps_chan, "B")),
            ("DOTSIZEREMAPABS", str_is(e, self.ps_map, "Grey")),
        ];
        let s = &mut e.cgl.shaders[self.shader];
        for (n, on) in defs {
            s.toggle_define(n, on);
        }
    }
}

impl Op for PointMaterialV6 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        let triggers = [
            self.scale_dist, self.atlas_repeat, self.round, self.round_aa, self.texture, self.tex_colorize, self.tex_mask, self.colorize_random,
            self.flip, self.mask_chan, self.pixel_size, self.tex_opacity, self.tex_point_size, self.ps_map, self.ps_chan, self.tex_mul_color,
            self.atlas_lookup, self.tex_rot, self.vert_cols,
        ];
        if triggers.contains(&p) {
            self.update_defines(e);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let (w, h) = (e.cgl.width, e.cgl.height);
        let f = |p: PortId| UniformValue::F1(e.num(p) as f32);
        let vals = [
            ("pointSize", f(self.point_size)),
            ("texPointSizeMul", f(self.ps_mul)),
            ("randomSize", f(self.random_size)),
            ("minPointSize", f(self.min_point_size)),
            ("color", UniformValue::F4(self.rgba.map(|p| e.num(p) as f32))),
            ("atlasNumX", f(self.atlas_repeat)),
            ("pixelRatio", UniformValue::F1(1.0)),
            ("canvasWidth", UniformValue::F1(w)),
            ("canvasHeight", UniformValue::F1(h)),
        ];
        let s = &mut e.cgl.shaders[self.shader];
        for (n, v) in vals {
            s.set_uniform(n, v);
        }
        let textures = [
            ("diffTex", e.texture(self.texture)),
            ("texMask", e.texture(self.tex_mask)),
            ("texColorize", e.texture(self.tex_colorize)),
            ("texOpacity", e.texture(self.tex_opacity)),
            ("texPointSize", e.texture(self.tex_point_size)),
            ("texAtlasLookup", e.texture(self.atlas_lookup)),
            ("texRot", e.texture(self.tex_rot)),
        ];
        push_textures(e, self.shader, &textures);
        e.cgl.push_shader(self.shader);
        e.trigger(self.trigger);
        e.cgl.pop_shader();
    }
}
