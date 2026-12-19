//! Ops.Gl.ShaderEffects.PerlinAreaDeform_v4

use crate::cgl::{Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::shader::basic_material::f1;
use crate::shadermod::{ModuleDef, ShaderModifier};

struct PerlinAreaDeformV4 {
    next: PortId,
    /// (port, MOD_ uniform)
    floats: [(PortId, &'static str); 10],
    defines: [PortId; 5], // Calc Normals, Flip Normals, Output, Source, WorldSpace
    modifier: ShaderModifier,
}

pub fn perlin_area_deform_v4(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let next = b.out_trigger("trigger");
    let scale = b.in_float("Scale", 1.0);
    let size = b.in_float("Size", 1.0);
    let strength = b.in_float("Strength", 1.0);
    let calc_normals = b.in_bool("Calc Normals", false);
    let flip_normals = b.in_bool("Flip Normals", false);
    let falloff = b.in_float("Falloff", 0.5);
    let output = b.in_string("Output", "Add XYZ");
    let source = b.in_string("Source", "Pos");
    let x = b.in_float("x", 0.0);
    let y = b.in_float("y", 0.0);
    let z = b.in_float("z", 0.0);
    let scroll_x = b.in_float("Scroll X", 0.0);
    let scroll_y = b.in_float("Scroll Y", 0.0);
    let scroll_z = b.in_float("Scroll Z", 0.0);
    let world_space = b.in_bool("WorldSpace", false);

    let mut m = ShaderModifier::new();
    m.add_module(ModuleDef {
        title: "Ops.Gl.ShaderEffects.PerlinAreaDeform_v4".into(),
        name: "MODULE_VERTEX_POSITION",
        priority: 6,
        src_head_vert: shader!("ops/Ops.Gl.ShaderEffects.PerlinAreaDeform_v4/att_perlindeform.vert").into(),
        src_body_vert: shader!("ops/Ops.Gl.ShaderEffects.PerlinAreaDeform_v4/att_perlindeform_body.vert").into(),
        ..Default::default()
    });
    let floats = [
        (size, "MOD_size"), (strength, "MOD_strength"), (scale, "MOD_scale"),
        (scroll_x, "MOD_scrollx"), (scroll_y, "MOD_scrolly"), (scroll_z, "MOD_scrollz"),
        (x, "MOD_x"), (y, "MOD_y"), (z, "MOD_z"), (falloff, "MOD_fallOff"),
    ];
    for (p, name) in floats {
        m.add_uniform(Stage::Vert, name, UniformValue::F1(b.e.num(p) as f32));
    }
    m.add_uniform(Stage::Vert, "MOD_mScale", UniformValue::F1(1.0));
    let mut op = PerlinAreaDeformV4 { next, floats, defines: [calc_normals, flip_normals, output, source, world_space], modifier: m };
    op.update_defines(b.e);
    Box::new(op)
}

impl PerlinAreaDeformV4 {
    fn update_defines(&mut self, e: &Engine) {
        let [calc_normals, flip_normals, output, source, world_space] = self.defines;
        let (output, source) = (e.get(output).as_str(), e.get(source).as_str());
        let m = &mut self.modifier;
        m.toggle_define("POS_ATTR", source == "Orig Pos");
        m.toggle_define("POS_MMATRIX", source == "Model");
        for (d, v) in [("MOD_METH_MUL_XYZ", "Mul XYZ"), ("MOD_METH_ADD_XYZ", "Add XYZ"), ("MOD_METH_ADD_Z", "Add Z"), ("MOD_METH_MUL_Z", "Mul Z"), ("MOD_METH_ADD_Y", "Add Y"), ("MOD_METH_ADD_X", "Add X"), ("MOD_METH_MULNORM", "Mul Normal"), ("MOD_METH_MULNORM_Y", "Mul Norm Y")] {
            m.toggle_define(d, output == v);
        }
        m.toggle_define("MOD_WORLDSPACE", e.bool(world_space));
        m.toggle_define("MOD_FLIP_NORMALS", e.bool(flip_normals));
        m.toggle_define("MOD_CALC_NORMALS", e.bool(calc_normals));
    }
}

impl Op for PerlinAreaDeformV4 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if let Some(&(_, name)) = self.floats.iter().find(|(f, _)| *f == p) {
            let v = f1(e, p);
            self.modifier.set_uniform(&mut e.cgl, name, v);
        } else if self.defines.contains(&p) {
            self.update_defines(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.modifier.bind(&mut e.cgl);
        e.trigger(self.next);
        self.modifier.unbind(&mut e.cgl);
    }
}
