//! Ops.Gl.Meshes.PointCloudFromTexture

use std::rc::Rc;
use crate::cgl::{Geometry, Mesh, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::geometry::drop_mesh;
use crate::shadermod::{ModuleDef, ShaderModifier};
use laterna_base_gl as gl;

struct PointCloudFromTexture {
    num: PortId,
    axis: PortId,
    tex: PortId,
    tex_ps: PortId,
    norm: PortId,
    ignore_alpha0: PortId,
    trigger: PortId,
    out_num_points: PortId,
    modifier: ShaderModifier,
    mesh: Option<Mesh>,
    num_verts: usize,
    current_num: usize,
    needs_mesh_setup: bool,
}

pub fn point_cloud_from_texture(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let num = b.in_float("Num Points", 0.0);
    let axis = b.in_string("Axis", "XYZ");
    let tex = b.in_texture("Texture");
    let tex_ps = b.in_texture("Point Size");
    let norm = b.in_bool("Normalize", false);
    b.in_bool("Remove Point at 0", false);
    let ignore_alpha0 = b.in_bool("Ignore Alpha 0", true);
    let mut op = PointCloudFromTexture {
        num,
        axis,
        tex,
        tex_ps,
        norm,
        ignore_alpha0,
        trigger: b.out_trigger("Trigger"),
        out_num_points: b.out_number("Total Points"),
        modifier: ShaderModifier::new(),
        mesh: None,
        num_verts: 0,
        current_num: 0,
        needs_mesh_setup: true,
    };
    let m = &mut op.modifier;
    m.add_module(ModuleDef {
        title: "Ops.Gl.Meshes.PointCloudFromTexture".into(),
        name: "MODULE_VERTEX_POSITION",
        priority: -10,
        src_body_vert: shader!("ops/Ops.Gl.Meshes.PointCloudFromTexture/att_vertposbody.vert").into(),
        ..Default::default()
    });
    m.add_uniform(Stage::Vert, "MOD_tex", UniformValue::Tex(0));
    m.add_uniform(Stage::Vert, "MOD_texPointSize", UniformValue::Tex(0));
    op.update_defines(b.e);
    op.modifier.add_uniform(Stage::Vert, "MOD_texSize", UniformValue::F1(0.0));
    Box::new(op)
}

impl PointCloudFromTexture {
    fn update_defines(&mut self, e: &Engine) {
        let axis = e.get(self.axis).as_str();
        let m = &mut self.modifier;
        // toggleDefine("MOD_REMOVEZERO", inRemove0): the port object, not its value: always on
        m.toggle_define("MOD_REMOVEZERO", true);
        m.toggle_define("MOD_AXIS_XY", axis == "XY");
        m.toggle_define("MOD_AXIS_XYZ", axis == "XYZ");
        m.toggle_define("MOD_NORMALIZE", e.bool(self.norm));
        m.toggle_define("MOD_HAS_PS_TEX", e.bool(self.tex_ps));
        m.toggle_define("MOD_IGNOREALPHA0", e.bool(self.ignore_alpha0));
    }

    fn setup_mesh(&mut self, e: &mut Engine) {
        let Some(tex) = e.texture(self.tex) else {
            e.set_num(self.out_num_points, 0.0);
            return;
        };
        let (w, h) = (tex.width as usize, tex.height as usize);
        let num = w * h;
        e.set_num(self.out_num_points, num as f64);
        if num == self.current_num {
            return;
        }
        self.current_num = num;
        let mut tc = vec![0.0f32; num * 2];
        let bias = 0.5 * (1.0 / w as f64);
        for x in 0..w {
            for y in 0..h {
                tc[(x + y * w) * 2] = ((x as f64 / w as f64) + bias) as f32;
                tc[(x + y * w) * 2 + 1] = ((y as f64 / h as f64) + bias) as f32;
            }
        }
        let geom = Geometry { vertices: vec![0.0; num * 3], tex_coords: tc, ..Default::default() };
        self.num_verts = num;
        drop_mesh(e, &mut self.mesh);
        if self.num_verts > 0 {
            let mut mesh = Mesh::new(&e.cgl.gl, &geom);
            e.cgl.state.vao = 0;
            mesh.prim = Some(gl::POINTS);
            self.mesh = Some(mesh);
        }
        if self.mesh.is_none() {
            return;
        }
        self.needs_mesh_setup = false;
    }
}

impl Op for PointCloudFromTexture {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.norm || p == self.tex_ps || p == self.ignore_alpha0 || p == self.axis || e.ports[p].name == "Remove Point at 0" {
            self.update_defines(e);
        } else if p == self.tex {
            let empty = e.cgl.empty_texture();
            let is_empty = e.texture(self.tex).is_some_and(|t| Rc::ptr_eq(&t, &empty));
            if !is_empty {
                self.needs_mesh_setup = true;
            }
        } else if p == self.num {
            self.needs_mesh_setup = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let empty = e.cgl.empty_texture();
        if e.texture(self.tex).is_some_and(|t| Rc::ptr_eq(&t, &empty)) {
            e.trigger(self.trigger);
            return;
        }
        if self.needs_mesh_setup {
            self.setup_mesh(e);
        }
        let Some(tex) = e.texture(self.tex) else { return };
        self.modifier.bind(&mut e.cgl);
        self.modifier.push_texture("MOD_tex", tex.clone());
        if let Some(ps) = e.texture(self.tex_ps) {
            self.modifier.push_texture("MOD_texPointSize", ps);
        }
        self.modifier.set_uniform(&mut e.cgl, "MOD_texSize", UniformValue::F1((tex.width + 1) as f32));
        let n = e.num(self.num);
        if self.num_verts > 0 && n >= 0.0 {
            if let Some(mut mesh) = self.mesh.take() {
                // setNumVertices
                let count = if n > 0.0 { (self.num_verts as f64).min(n) } else { self.num_verts as f64 };
                mesh.set_count(count as i32);
                e.cgl.draw(&mesh);
                self.mesh = Some(mesh);
            }
        }
        self.modifier.unbind(&mut e.cgl);
        e.trigger(self.trigger);
    }
}
