//! Ops.Gl.Shader.PointMaterial (v1)

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use laterna_base_gl as gl;
use super::shader_state::blend_func;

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
