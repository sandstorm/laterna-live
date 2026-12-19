//! Ops.Gl.Shader.PointMaterial (v1 ... _v6).

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use laterna_base_gl as gl;
use std::rc::Rc;

// Point materials ---------------------------------------------------------------------------------

/// Binds `textures` to units 0.. in push order and points their sampler uniforms at them
/// (shader.pushTexture).
fn push_textures(e: &mut Engine, shader: ShaderId, textures: &[(&str, Option<Rc<crate::texture::Texture>>)]) {
    let mut unit = 0;
    for (name, tex) in textures {
        if let Some(t) = tex {
            e.cgl.shaders[shader].set_uniform(name, UniformValue::Tex(unit));
            e.cgl.set_texture(unit as u32, t.tex);
            unit += 1;
        }
    }
}

fn blend_func(e: &Engine, src: gl::GLenum, dst: gl::GLenum) {
    unsafe { (e.cgl.gl.BlendFuncSeparate)(src, dst, src, dst) };
}

// Ops.Gl.Shader.PointMaterial_v6 -----------------------------------------------------------------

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

// Ops.Gl.Shader.PointMaterial_v3 / _v4 -----------------------------------------------------------------
// Defines are only set when a port changes (not at construction); the texture defines follow the texture
// value. v4 adds "Random Atlas" / "Atlas Repeat X" (define ATLAS_NUMX, uniform atlasNumX).

struct PointMaterialV4 {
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
    /// v4: Random Atlas, Atlas Repeat X
    atlas: Option<(PortId, PortId)>,
    trigger: PortId,
    shader: ShaderId,
    /// name of the opacity sampler uniform (v3: "TextureOpacity", which the shader does not use)
    opacity_uniform: &'static str,
}

pub fn point_material_v3(b: &mut Builder) -> Box<dyn Op> {
    point_material_v34(b, true)
}

pub fn point_material_v4(b: &mut Builder) -> Box<dyn Op> {
    point_material_v34(b, false)
}

fn point_material_v34(b: &mut Builder, v3: bool) -> Box<dyn Op> {
    b.in_trigger("render");
    let point_size = b.in_float("PointSize", 3.0);
    let pixel_size = b.in_bool("Size in Pixels", false);
    let random_size = b.in_float("Random Size", 0.0);
    let round = b.in_bool("Round", true);
    let round_aa = b.in_bool("Round Antialias", false);
    let scale_dist = b.in_bool("Scale by Distance", false);
    let (r, g, bl) = (b.random(), b.random(), b.random());
    let rgba = [b.in_float("r", r), b.in_float("g", g), b.in_float("b", bl), b.in_float("a", 1.0)];
    let mut op = PointMaterialV4 {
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
        colorize_random: b.in_bool("Colorize Randomize", true),
        tex_opacity: b.in_texture("Texture Opacity"),
        tex_point_size: b.in_texture("Texture Point Size"),
        ps_chan: b.in_string("Point Size Channel", "R"),
        ps_mul: b.in_float("Texture Point Size Mul", 1.0),
        ps_map: b.in_string("Map Size 0", "Black"),
        flip: b.in_bool("Flip Texture", false),
        atlas: (!v3).then(|| (b.in_bool("Random Atlas", false), b.in_float("Atlas Repeat X", 4.0))),
        trigger: b.out_trigger("trigger"),
        shader: 0,
        opacity_uniform: if v3 { "TextureOpacity" } else { "texOpacity" },
    };
    b.out_object("shader");
    let mut s = if v3 {
        Shader::new("PointMaterial", shader!("ops/Ops.Gl.Shader.PointMaterial_v3/att_pointmat.vert"), shader!("ops/Ops.Gl.Shader.PointMaterial_v3/att_pointmat.frag"))
    } else {
        Shader::new("PointMaterial", shader!("ops/Ops.Gl.Shader.PointMaterial_v4/att_pointmat.vert"), shader!("ops/Ops.Gl.Shader.PointMaterial_v4/att_pointmat.frag"))
    };
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.define("MAKE_ROUND", "");
    for n in ["pointSize", "texPointSizeMul", "randomSize"] {
        s.add_uniform(Stage::Undeclared, n, UniformValue::F1(0.0));
    }
    s.add_uniform(Stage::Undeclared, "color", UniformValue::F4([0.0; 4]));
    if !v3 {
        s.add_uniform(Stage::Undeclared, "atlasNumX", UniformValue::F1(4.0));
    }
    s.add_uniform(Stage::Undeclared, "canvasWidth", UniformValue::F1(0.0));
    s.add_uniform(Stage::Undeclared, "canvasHeight", UniformValue::F1(0.0));
    for n in ["diffTex", "texColorize", op.opacity_uniform, "texPointSize", "texMask"] {
        s.add_uniform(Stage::Undeclared, n, UniformValue::Tex(0));
    }
    s.define("HAS_TEXTURES", "");
    s.prim = Some(gl::POINTS);
    op.shader = b.e.cgl.add_shader(s);
    Box::new(op)
}

impl PointMaterialV4 {
    fn update_defines(&self, e: &mut Engine) {
        let str_is = |e: &Engine, p: PortId, v: &str| e.get(p).as_str() == v;
        let has = |e: &Engine, p: PortId| e.texture(p).is_some();
        let mut defs = vec![
            ("SCALE_BY_DISTANCE", e.bool(self.scale_dist)),
            ("MAKE_ROUND", e.bool(self.round)),
            ("MAKE_ROUNDAA", e.bool(self.round_aa)),
            ("VERTEX_COLORS", e.bool(self.vert_cols)),
            ("RANDOM_COLORIZE", e.bool(self.colorize_random)),
            ("HAS_TEXTURE_DIFFUSE", has(e, self.texture)),
            ("HAS_TEXTURE_MASK", has(e, self.tex_mask)),
            ("HAS_TEXTURE_COLORIZE", has(e, self.tex_colorize)),
            ("HAS_TEXTURE_OPACITY", has(e, self.tex_opacity)),
            ("HAS_TEXTURE_POINTSIZE", has(e, self.tex_point_size)),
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
        if let Some((rand_atlas, _)) = self.atlas {
            defs.insert(0, ("ATLAS_NUMX", e.bool(rand_atlas)));
        }
        let s = &mut e.cgl.shaders[self.shader];
        for (n, on) in defs {
            s.toggle_define(n, on);
        }
    }
}

impl Op for PointMaterialV4 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        let mut triggers = vec![
            self.scale_dist, self.round, self.round_aa, self.texture, self.tex_colorize, self.tex_mask, self.colorize_random, self.flip,
            self.mask_chan, self.pixel_size, self.tex_opacity, self.tex_point_size, self.ps_map, self.ps_chan, self.tex_mul_color, self.vert_cols,
        ];
        if let Some((rand_atlas, _)) = self.atlas {
            triggers.push(rand_atlas);
        }
        if triggers.contains(&p) {
            self.update_defines(e);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let (w, h) = (e.cgl.width, e.cgl.height);
        let f = |p: PortId| UniformValue::F1(e.num(p) as f32);
        let mut vals = vec![
            ("pointSize", f(self.point_size)),
            ("texPointSizeMul", f(self.ps_mul)),
            ("randomSize", f(self.random_size)),
            ("color", UniformValue::F4(self.rgba.map(|p| e.num(p) as f32))),
            ("canvasWidth", UniformValue::F1(w)),
            ("canvasHeight", UniformValue::F1(h)),
        ];
        if let Some((_, num_x)) = self.atlas {
            vals.push(("atlasNumX", f(num_x)));
        }
        let s = &mut e.cgl.shaders[self.shader];
        for (n, v) in vals {
            s.set_uniform(n, v);
        }
        let textures = [
            ("diffTex", e.texture(self.texture)),
            ("texMask", e.texture(self.tex_mask)),
            ("texColorize", e.texture(self.tex_colorize)),
            (self.opacity_uniform, e.texture(self.tex_opacity)),
            ("texPointSize", e.texture(self.tex_point_size)),
        ];
        push_textures(e, self.shader, &textures);
        e.cgl.push_shader(self.shader);
        e.trigger(self.trigger);
        e.cgl.pop_shader();
    }
}

// Ops.Gl.Shader.PointMaterial_v2 -----------------------------------------------------------------

struct PointMaterialV2 {
    point_size: PortId,
    random_size: PortId,
    round: PortId,
    scale_dist: PortId,
    rgba: [PortId; 4],
    premultiplied: PortId,
    vert_cols: PortId,
    texture: PortId,
    tex_mask: PortId,
    mask_chan: PortId,
    tex_colorize: PortId,
    colorize_random: PortId,
    flip: PortId,
    trigger: PortId,
    shader: ShaderId,
}

pub fn point_material_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let point_size = b.in_float("PointSize", 3.0);
    let random_size = b.in_float("Random Size", 3.0);
    let round = b.in_bool("Round", true);
    let scale_dist = b.in_bool("Scale by Distance", false);
    let (r, g, bl) = (b.random(), b.random(), b.random());
    let rgba = [b.in_float("r", r), b.in_float("g", g), b.in_float("b", bl), b.in_float("a", 1.0)];
    let mut op = PointMaterialV2 {
        point_size,
        random_size,
        round,
        scale_dist,
        rgba,
        premultiplied: b.in_bool("preMultiplied alpha", false),
        vert_cols: b.in_bool("Vertex Colors", false),
        texture: b.in_texture("texture"),
        tex_mask: b.in_texture("Texture Mask"),
        mask_chan: b.in_string("Mask Channel", "R"),
        tex_colorize: b.in_texture("Texture Colorize"),
        colorize_random: b.in_bool("Colorize Randomize", true),
        flip: b.in_bool("Flip Texture", false),
        trigger: b.out_trigger("trigger"),
        shader: 0,
    };
    b.out_object("shader");
    let mut s = Shader::new("PointMaterial", shader!("ops/Ops.Gl.Shader.PointMaterial_v2/att_shader.vert"), shader!("ops/Ops.Gl.Shader.PointMaterial_v2/att_shader.frag"));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.define("MAKE_ROUND", "");
    s.add_uniform(Stage::Undeclared, "pointSize", UniformValue::F1(0.0));
    s.add_uniform(Stage::Undeclared, "randomSize", UniformValue::F1(0.0));
    s.add_uniform(Stage::Undeclared, "color", UniformValue::F4([0.0; 4]));
    s.add_uniform(Stage::Undeclared, "canvasWidth", UniformValue::F1(0.0));
    s.add_uniform(Stage::Undeclared, "canvasHeight", UniformValue::F1(0.0));
    for n in ["diffTex", "texColorize", "texMask"] {
        s.add_uniform(Stage::Undeclared, n, UniformValue::Tex(0));
    }
    s.define("HAS_TEXTURES", "");
    s.prim = Some(gl::POINTS);
    op.shader = b.e.cgl.add_shader(s);
    Box::new(op)
}

impl Op for PointMaterialV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        let triggers = [self.scale_dist, self.round, self.texture, self.tex_colorize, self.tex_mask, self.colorize_random, self.flip, self.mask_chan, self.vert_cols];
        if !triggers.contains(&p) {
            return;
        }
        let chan = e.get(self.mask_chan).as_str();
        let defs = [
            ("SCALE_BY_DISTANCE", e.bool(self.scale_dist)),
            ("MAKE_ROUND", e.bool(self.round)),
            ("VERTEX_COLORS", e.bool(self.vert_cols)),
            ("RANDOM_COLORIZE", e.bool(self.colorize_random)),
            ("HAS_TEXTURE_DIFFUSE", e.texture(self.texture).is_some()),
            ("HAS_TEXTURE_MASK", e.texture(self.tex_mask).is_some()),
            ("HAS_TEXTURE_COLORIZE", e.texture(self.tex_colorize).is_some()),
            ("FLIP_TEX", e.bool(self.flip)),
            ("TEXTURE_MASK_R", chan == "R"),
            ("TEXTURE_MASK_A", chan == "A"),
            ("TEXTURE_MASK_LUMI", chan == "Luminance"),
        ];
        let s = &mut e.cgl.shaders[self.shader];
        for (n, on) in defs {
            s.toggle_define(n, on);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let vals = [
            ("pointSize", UniformValue::F1(e.num(self.point_size) as f32)),
            ("randomSize", UniformValue::F1(e.num(self.random_size) as f32)),
            ("color", UniformValue::F4(self.rgba.map(|p| e.num(p) as f32))),
            ("canvasWidth", UniformValue::F1(e.cgl.width)),
            ("canvasHeight", UniformValue::F1(e.cgl.height)),
        ];
        let s = &mut e.cgl.shaders[self.shader];
        for (n, v) in vals {
            s.set_uniform(n, v);
        }
        let textures = [("diffTex", e.texture(self.texture)), ("texMask", e.texture(self.tex_mask)), ("texColorize", e.texture(self.tex_colorize))];
        push_textures(e, self.shader, &textures);
        e.cgl.push_shader(self.shader);
        let pm = e.bool(self.premultiplied);
        if pm {
            blend_func(e, gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
        }
        e.trigger(self.trigger);
        if pm {
            blend_func(e, gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
        }
        e.cgl.pop_shader();
    }
}

// Ops.Gl.Shader.PointMaterial (v1) ---------------------------------------------------------------

struct PointMaterialV1 {
    point_size: PortId,
    random_size: PortId,
    round: PortId,
    scale_dist: PortId,
    rgba: [PortId; 4],
    premultiplied: PortId,
    vert_cols: PortId,
    texture: PortId,
    tex_mask: PortId,
    colorize: PortId,
    lookup: PortId,
    trigger: PortId,
    shader: ShaderId,
}

pub fn point_material_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let point_size = b.in_float("PointSize", 3.0);
    let random_size = b.in_float("Random Size", 3.0);
    let round = b.in_bool("Round", true);
    let scale_dist = b.in_bool("Scale by Distance", false);
    let (r, g, bl) = (b.random(), b.random(), b.random());
    let rgba = [b.in_float("r", r), b.in_float("g", g), b.in_float("b", bl), b.in_float("a", 1.0)];
    let mut op = PointMaterialV1 {
        point_size,
        random_size,
        round,
        scale_dist,
        rgba,
        premultiplied: b.in_bool("preMultiplied alpha", false),
        vert_cols: b.in_bool("Vertex Colors", false),
        texture: b.in_texture("texture"),
        tex_mask: b.in_texture("Texture Mask"),
        colorize: b.in_bool("colorizeTexture", false),
        lookup: b.in_bool("texture Lookup", false),
        trigger: b.out_trigger("trigger"),
        shader: 0,
    };
    b.out_object("shader");
    let mut s = Shader::new("PointMaterial", shader!("ops/Ops.Gl.Shader.PointMaterial/att_shader.vert"), shader!("ops/Ops.Gl.Shader.PointMaterial/att_shader.frag"));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.define("MAKE_ROUND", "");
    for n in ["pointSize", "randomSize", "r", "g", "b", "a", "canvasWidth", "canvasHeight"] {
        s.add_uniform(Stage::Undeclared, n, UniformValue::F1(0.0));
    }
    s.prim = Some(gl::POINTS);
    op.shader = b.e.cgl.add_shader(s);
    Box::new(op)
}

impl Op for PointMaterialV1 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        let on = e.ports[p].value.truthy();
        let s = &mut e.cgl.shaders[self.shader];
        if p == self.scale_dist {
            s.toggle_define("SCALE_BY_DISTANCE", on);
        } else if p == self.round {
            s.toggle_define("MAKE_ROUND", on);
        } else if p == self.colorize {
            s.toggle_define("COLORIZE_TEXTURE", on);
        } else if p == self.lookup {
            s.toggle_define("LOOKUP_TEXTURE", on);
        } else if p == self.vert_cols {
            s.toggle_define("VERTEX_COLORS", on);
        } else if p == self.texture || p == self.tex_mask {
            // the sampler uniform exists only while a texture is set (HAS_TEXTURES follows it)
            let (uni, def, unit) = if p == self.texture { ("diffTex", "HAS_TEXTURE_DIFFUSE", 0) } else { ("texMask", "HAS_TEXTURE_MASK", 1) };
            let has = s.uniforms.iter().any(|u| u.name == uni);
            if on && !has {
                s.toggle_define(def, true);
                s.add_uniform(Stage::Undeclared, uni, UniformValue::Tex(unit));
            } else if !on {
                s.remove_uniform(uni);
                s.toggle_define(def, false);
            }
            let any = s.uniforms.iter().any(|u| matches!(u.value, UniformValue::Tex(_)));
            s.toggle_define("HAS_TEXTURES", any);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let mut vals = vec![
            ("pointSize", e.num(self.point_size)),
            ("randomSize", e.num(self.random_size)),
            ("canvasWidth", e.cgl.width as f64),
            ("canvasHeight", e.cgl.height as f64),
        ];
        for (n, p) in ["r", "g", "b", "a"].into_iter().zip(self.rgba) {
            vals.push((n, e.num(p)));
        }
        let s = &mut e.cgl.shaders[self.shader];
        for (n, v) in vals {
            s.set_uniform(n, UniformValue::F1(v as f32));
        }
        e.cgl.push_shader(self.shader);
        // bindTextures: fixed units
        if let Some(t) = e.texture(self.texture) {
            e.cgl.set_texture(0, t.tex);
        }
        if let Some(t) = e.texture(self.tex_mask) {
            e.cgl.set_texture(1, t.tex);
        }
        let pm = e.bool(self.premultiplied);
        if pm {
            blend_func(e, gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
        }
        e.trigger(self.trigger);
        if pm {
            blend_func(e, gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
        }
        e.cgl.pop_shader();
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Shader.PointMaterial_v2", point_material_v2);
    r.insert("Ops.Gl.Shader.PointMaterial_v3", point_material_v3);
    r.insert("Ops.Gl.Shader.PointMaterial_v4", point_material_v4);
    r.insert("Ops.Gl.Shader.PointMaterial_v6", point_material_v6);
    r.insert("Ops.Gl.Shader.PointMaterial", point_material_v1);
}
