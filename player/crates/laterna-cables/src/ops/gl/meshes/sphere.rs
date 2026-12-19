//! Ops.Gl.Meshes.Sphere_* and Ops.Graphics.Meshes.Sphere_*.

use crate::cgl::{Geometry, Mesh};
use crate::engine::{Builder, Engine, MAX_CELLS, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::gl::meshes::common::rebuild_mesh;
use std::rc::Rc;

// Ops.Graphics.Meshes.Sphere_v2 (exports: Ops.Gl.Meshes.Sphere_v2) --------------------------------

struct SphereV2 {
    radius: PortId,
    stacks: PortId,
    slices: PortId,
    limit: PortId,
    draw: PortId,
    trigger: PortId,
    geom_out: PortId,
    /// Sphere_v3: builds a unit sphere and scales the model matrix by the radius, unless the
    /// geometry output is linked (then the radius is built into the vertices)
    v3: bool,
    /// radius the vertices were built with
    built_radius: f64,
    mesh: Option<Mesh>,
    dirty: bool,
}

pub fn sphere_v2(b: &mut Builder) -> Box<dyn Op> {
    sphere(b, false)
}

pub fn sphere_v3(b: &mut Builder) -> Box<dyn Op> {
    sphere(b, true)
}

fn sphere(b: &mut Builder, v3: bool) -> Box<dyn Op> {
    b.in_trigger("render");
    let radius = b.in_float("radius", 0.5);
    let stacks = b.in_float("stacks", 32.0);
    let slices = b.in_float("slices", 32.0);
    let limit = b.in_float("Filloffset", 1.0);
    let draw = b.in_bool("Render", true);
    let trigger = b.out_trigger("trigger");
    let geom_out = b.out_object("geometry");
    Box::new(SphereV2 { radius, stacks, slices, limit, draw, trigger, geom_out, v3, built_radius: f64::NAN, mesh: None, dirty: true })
}

/// vec3.cross + vec3.normalize on Float32Array vectors (gl-matrix): double maths, f32 stores
fn cross_f32(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    let (a, b) = (a.map(|v| v as f64), b.map(|v| v as f64));
    [(a[1] * b[2] - a[2] * b[1]) as f32, (a[2] * b[0] - a[0] * b[2]) as f32, (a[0] * b[1] - a[1] * b[0]) as f32]
}

fn normalize_f32(a: [f32; 3]) -> [f32; 3] {
    let len = a.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>();
    if len > 0.0 {
        let inv = 1.0 / len.sqrt();
        a.map(|v| (v as f64 * inv) as f32)
    } else {
        a
    }
}

impl SphereV2 {
    fn rebuild(&mut self, e: &mut Engine) {
        let tau = std::f64::consts::PI * 2.0;
        let stacks = e.limit("Sphere stacks", e.num(self.stacks).max(2.0).ceil(), MAX_CELLS / 4.0);
        let slices = e.limit("Sphere slices", e.num(self.slices).max(3.0).ceil(), (MAX_CELLS / stacks).floor());
        let limit = (e.num(self.limit) * stacks).max(1.0).min(stacks);
        let radius = if self.do_scale(e) { 1.0 } else { e.num(self.radius) };
        let (ns, nl) = (stacks as usize, slices as usize);
        let mut g = Geometry::default();
        let mut o: u32 = 0;
        for i in 0..=ns {
            let v = (i as f64 / stacks - 0.5) * std::f64::consts::PI;
            let (y, a) = (v.sin(), v.cos());
            for j in (0..=nl).rev() {
                let u = (j as f64 / slices) * tau;
                let (x, z) = (u.cos() * a, u.sin() * a);
                g.vertices.extend([(x * radius) as f32, (y * radius) as f32, (z * radius) as f32]);
                g.tex_coords.extend([(j as f64 / slices) as f32, (i as f64 / (stacks + 1.0)) as f32]);
                let d = (x * x + y * y + z * z).sqrt();
                let n = [(x / d) as f32, (y / d) as f32, (z / d) as f32];
                g.normals.extend(n);
                let t = if y == d { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
                let tan = normalize_f32(cross_f32(n, t));
                g.tangents.extend(tan);
                g.bitangents.extend(cross_f32(tan, n));
            }
            if i == 0 || i as f64 > limit {
                continue;
            }
            let s = nl as u32;
            for _ in 0..nl {
                g.indices.extend([o, o + 1, o + s + 1, o + 1, o + s + 2, o + s + 1]);
                o += 1;
            }
            o += 1;
        }
        rebuild_mesh(e, &mut self.mesh, &g);
        self.built_radius = radius;
        self.dirty = false;
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
    }
    /// Sphere_v3 doScale: the geometry output is not linked
    fn do_scale(&self, e: &Engine) -> bool {
        self.v3 && !e.is_linked(self.geom_out)
    }
}

impl Op for SphereV2 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        // v3 checks the radius when drawing (it only rebuilds when the radius is in the vertices)
        if p != self.draw && !(self.v3 && p == self.radius) {
            self.dirty = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let scale = self.do_scale(e);
        let want = if scale { 1.0 } else { e.num(self.radius) };
        if self.v3 && want != self.built_radius {
            self.dirty = true;
        }
        if self.dirty {
            self.rebuild(e);
        }
        if scale {
            let r = e.num(self.radius) as f32;
            e.cgl.push_model_matrix();
            e.cgl.scale_model([r, r, r]);
        }
        if e.bool(self.draw) {
            if let Some(mesh) = &self.mesh {
                e.cgl.draw(mesh);
            }
        }
        if scale {
            e.cgl.pop_model_matrix();
        }
        e.trigger(self.trigger);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Meshes.Sphere_v2", sphere_v2);
    r.insert("Ops.Gl.Meshes.Sphere_v3", sphere_v3);
    r.insert("Ops.Graphics.Meshes.Sphere_v2", sphere_v2);
    r.insert("Ops.Graphics.Meshes.Sphere_v3", sphere_v3);
}
