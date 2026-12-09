//! Ops.Gl.ShaderEffects.ExplodeDividedMesh (v1) and _v2: move every triangle of an unindexed
//! mesh along its normal by a random amount (per attrVertIndex / 3).
//!
//! v1 adds its module straight to the current shader (shader.addModule) and keeps it there until
//! another shader comes along; _v2 uses CGL.ShaderModifier (a modified copy while children render).

use crate::cgl::{ShaderId, ShaderModule, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::shadermod::{module_prefix, ModuleDef, ShaderModifier};

const BODY_VERT: &str = "\npos=MOD_deform(pos,attrVertNormal,attrVertIndex);\n";

// Ops.Gl.ShaderEffects.ExplodeDividedMesh ---------------------------------------------------------

struct ExplodeDividedMesh {
    next: PortId,
    absolute: PortId,
    /// (port, uniform name without the module prefix), in `new CGL.Uniform` order
    uniforms: [(PortId, &'static str); 11],
    absolute_changed: bool,
    /// the shader the module was added to, and the module's prefix
    shader: Option<(ShaderId, String)>,
}

pub fn explode_divided_mesh(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let next = b.out_trigger("trigger");
    let dist = b.in_float("Distance", 1.0);
    let absolute = b.in_bool("Absolute", false);
    let (x, y, z) = (b.in_float("add x", 0.0), b.in_float("add y", 0.0), b.in_float("add z", 0.0));
    let (mulx, muly, mulz) = (b.in_float("mul x", 1.0), b.in_float("mul y", 1.0), b.in_float("mul z", 1.0));
    let (posx, posy, posz) = (b.in_float("x", 0.0), b.in_float("y", 0.0), b.in_float("z", 0.0));
    let size = b.in_float("Size", 1.0);
    Box::new(ExplodeDividedMesh {
        next,
        absolute,
        uniforms: [
            (dist, "dist"), (x, "x"), (y, "y"), (z, "z"), (mulx, "mulx"), (muly, "muly"), (mulz, "mulz"),
            (posx, "posx"), (posy, "posy"), (posz, "posz"), (size, "size"),
        ],
        absolute_changed: false,
        shader: None,
    })
}

impl Op for ExplodeDividedMesh {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p == self.absolute {
            self.absolute_changed = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let current = e.cgl.current_shader();
        if self.shader.as_ref().map(|(s, _)| *s) != Some(current) {
            // removeModule() on the previous shader, then addModule on the current one
            if let Some((old, prefix)) = self.shader.take() {
                e.cgl.shaders[old].remove_modules(&prefix);
            }
            let prefix = module_prefix();
            let s = &mut e.cgl.shaders[current];
            s.add_module(ShaderModule {
                title: "Ops.Gl.ShaderEffects.ExplodeDividedMesh".into(),
                name: "MODULE_VERTEX_POSITION".into(),
                prefix: prefix.clone(),
                src_head_vert: include_str!("../../shaders/ops/Ops.Gl.ShaderEffects.ExplodeDividedMesh/att_explode_divided_mesh.vert").into(),
                src_body_vert: BODY_VERT.into(),
                ..Default::default()
            });
            // new CGL.Uniform(shader, "f", prefix + name, port): declared by the module head
            for (_, name) in &self.uniforms {
                s.add_uniform(Stage::Undeclared, &format!("{prefix}{name}"), UniformValue::F1(0.0));
            }
            self.shader = Some((current, prefix));
        }
        let (sid, prefix) = self.shader.clone().unwrap();
        for (port, name) in &self.uniforms {
            let v = e.num(*port) as f32;
            e.cgl.shaders[sid].set_uniform(&format!("{prefix}{name}"), UniformValue::F1(v));
        }
        if self.absolute_changed {
            self.absolute_changed = false;
            let on = e.bool(self.absolute);
            e.cgl.shaders[sid].toggle_define("ABSOLUTE", on);
        }
        e.trigger(self.next);
    }
}

// Ops.Gl.ShaderEffects.ExplodeDividedMesh_v2 ------------------------------------------------------

struct ExplodeDividedMeshV2 {
    next: PortId,
    absolute: PortId,
    /// (port, MOD_ uniform)
    uniforms: [(PortId, &'static str); 11],
    modifier: ShaderModifier,
}

pub fn explode_divided_mesh_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let dist = b.in_float("Distance", 1.0);
    let size = b.in_float("Size", 1.0);
    let absolute = b.in_bool("Absolute", false);
    let (x, y, z) = (b.in_float("add x", 0.0), b.in_float("add y", 0.0), b.in_float("add z", 0.0));
    let (mulx, muly, mulz) = (b.in_float("mul x", 1.0), b.in_float("mul y", 1.0), b.in_float("mul z", 1.0));
    let (posx, posy, posz) = (b.in_float("x", 0.0), b.in_float("y", 0.0), b.in_float("z", 0.0));
    let next = b.out_trigger("Next");

    let mut m = ShaderModifier::new();
    m.add_module(ModuleDef {
        title: "Ops.Gl.ShaderEffects.ExplodeDividedMesh_v2".into(),
        name: "MODULE_VERTEX_POSITION",
        src_head_vert: include_str!("../../shaders/ops/Ops.Gl.ShaderEffects.ExplodeDividedMesh_v2/att_explode_divided_mesh.vert").into(),
        src_body_vert: BODY_VERT.into(),
        ..Default::default()
    });
    let uniforms = [
        (dist, "MOD_dist"), (x, "MOD_x"), (y, "MOD_y"), (z, "MOD_z"), (mulx, "MOD_mulx"), (muly, "MOD_muly"), (mulz, "MOD_mulz"),
        (posx, "MOD_posx"), (posy, "MOD_posy"), (posz, "MOD_posz"), (size, "MOD_size"),
    ];
    // mod.addUniform("f", name, port): declared in both stages
    for (p, name) in &uniforms {
        m.add_uniform(Stage::Both, name, UniformValue::F1(b.e.num(*p) as f32));
    }
    Box::new(ExplodeDividedMeshV2 { next, absolute, uniforms, modifier: m })
}

impl Op for ExplodeDividedMeshV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.absolute {
            let on = e.bool(p);
            self.modifier.toggle_define("MOD_ABSOLUTE", on);
        } else if let Some(&(_, name)) = self.uniforms.iter().find(|(u, _)| *u == p) {
            let v = UniformValue::F1(e.num(p) as f32);
            self.modifier.set_uniform(&mut e.cgl, name, v);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.modifier.bind(&mut e.cgl);
        e.trigger(self.next);
        self.modifier.unbind(&mut e.cgl);
    }
}
