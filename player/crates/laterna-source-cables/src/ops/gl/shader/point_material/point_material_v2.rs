//! Ops.Gl.Shader.PointMaterial_v2

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use laterna_base_gl as gl;
use super::shader_state::{blend_func, push_textures};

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
