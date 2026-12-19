//! Ops.Gl.Meshes.Cube* and Ops.Graphics.Meshes.Cube_v2.

use crate::cgl::{Geometry, Mesh};
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::gl::meshes::common::{rebuild_mesh, rebuild_mesh_allow_empty};
use std::rc::Rc;

// ---------------------------------------------------------------------------------------------
// Ops.Gl.Meshes.Cube (v1)

struct CubeV1 {
    size: [PortId; 3], // width, height, length
    center: PortId,
    active: PortId,
    mapping: PortId,
    trigger: PortId,
    geom_out: PortId,
    mesh: Option<Mesh>,
    dirty: bool,
}

pub fn cube_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let size = [b.in_float("width", 1.0), b.in_float("height", 1.0), b.in_float("length", 1.0)];
    Box::new(CubeV1 {
        size,
        center: b.in_bool("center", true),
        active: b.in_bool("Active", true),
        mapping: b.in_string("Mapping", "Default"),
        trigger: b.out_trigger("trigger"),
        geom_out: b.out_object("geometry"),
        mesh: None,
        dirty: true,
    })
}

impl CubeV1 {
    fn build(&mut self, e: &mut Engine) {
        let [w, hgt, len] = self.size.map(|p| e.num(p));
        // e/t: x, i/s: y (length), g/m: z (height), as in the op
        let (mut ee, mut t, mut i, mut s, mut gg, mut m) = (w, -w, len, -len, hgt, -hgt);
        if e.bool(self.center) {
            (ee, t, i, s, gg, m) = (ee * 0.5, t * 0.5, i * 0.5, s * 0.5, gg * 0.5, m * 0.5);
        } else {
            (t, s, m) = (0.0, 0.0, 0.0);
        }
        let mapping = e.get(self.mapping).as_str();
        let cube = mapping == "Cube" || mapping == "Cube Biased";
        let v: Vec<f64> = if cube {
            vec![t, s, gg, ee, s, gg, ee, i, gg, t, i, gg, t, s, m, ee, s, m, ee, i, m, t, i, m, t, i, m, ee, i, m, ee, i, gg, t, i, gg, t, s, m, ee, s, m, ee, s, gg, t, s, gg, ee, s, m, ee, s, gg, ee, i, gg, ee, i, m, t, s, m, t, s, gg, t, i, gg, t, i, m]
        } else {
            vec![t, s, gg, ee, s, gg, ee, i, gg, t, i, gg, t, s, m, t, i, m, ee, i, m, ee, s, m, t, i, m, t, i, gg, ee, i, gg, ee, i, m, t, s, m, ee, s, m, ee, s, gg, t, s, gg, ee, s, m, ee, i, m, ee, i, gg, ee, s, gg, t, s, m, t, s, gg, t, i, gg, t, i, m]
        };
        let tc: Vec<f64> = if cube {
            let (q, th) = (0.25, 1.0 / 3.0);
            let p = if mapping == "Cube Biased" { 0.01 } else { 0.0 };
            vec![
                q + p, 2.0 * th - p, 2.0 * q - p, 2.0 * th - p, 2.0 * q - p, th + p, q + p, th + p,
                4.0 * q - p, 2.0 * th - p, 3.0 * q + p, 2.0 * th - p, 3.0 * q + p, th + p, 4.0 * q - p, th + p,
                q + p, 0.0 + p, 2.0 * q - p, 0.0 + p, 2.0 * q - p, th - p, q + p, th - p,
                q + p, 2.0 * th + p, 2.0 * q - p, 2.0 * th + p, 2.0 * q - p, 3.0 * th - p, q + p, 3.0 * th - p,
                0.0 * q + p, th + p, q - p, th + p, q - p, 2.0 * th - p, 0.0 * q + p, 2.0 * th - p,
                2.0 * q + p, th + p, 3.0 * q - p, th + p, 3.0 * q - p, 2.0 * th - p, 2.0 * q + p, 2.0 * th - p,
            ]
        } else {
            vec![0., 1., 1., 1., 1., 0., 0., 0., 1., 1., 1., 0., 0., 0., 0., 1., 0., 0., 0., 1., 1., 1., 1., 0., 1., 0., 0., 0., 0., 1., 1., 1., 1., 1., 1., 0., 0., 0., 0., 1., 0., 1., 1., 1., 1., 0., 0., 0.]
        };
        let f32s = |v: &[f64]| v.iter().map(|&x| x as f32).collect::<Vec<f32>>();
        let g = Geometry {
            vertices: f32s(&v),
            tex_coords: f32s(&tc),
            normals: vec![0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0.],
            tangents: vec![-1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1.],
            bitangents: vec![0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0.],
            indices: vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7, 8, 9, 10, 8, 10, 11, 12, 13, 14, 12, 14, 15, 16, 17, 18, 16, 18, 19, 20, 21, 22, 20, 22, 23],
        };
        rebuild_mesh_allow_empty(e, &mut self.mesh, &g);
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
        self.dirty = false;
    }
}

impl Op for CubeV1 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p != self.active {
            self.dirty = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.dirty {
            self.build(e);
        }
        if let (Some(mesh), true) = (&self.mesh, e.bool(self.active)) {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}

// Ops.Graphics.Meshes.Cube_v2 --------------------------------------------------------------------

struct CubeV2 {
    draw: PortId,
    size: [PortId; 3], // Width, Height, Length
    center: PortId,
    sides: [PortId; 6], // Top, Bottom, Left, Right, Front, Back
    trigger: PortId,
    geom_out: PortId,
    mesh: Option<Mesh>,
    dirty: bool,
}

pub fn cube_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let draw = b.in_bool("Render Mesh", true);
    let width = b.in_float("Width", 1.0);
    let len = b.in_float("Length", 1.0);
    let height = b.in_float("Height", 1.0);
    let center = b.in_bool("Center", true);
    b.in_string("Mapping", "Side");
    b.in_float("Bias", 0.0);
    b.in_bool("Flip X", true);
    let sides = [b.in_bool("Top", true), b.in_bool("Bottom", true), b.in_bool("Left", true), b.in_bool("Right", true), b.in_bool("Front", true), b.in_bool("Back", true)];
    Box::new(CubeV2 { draw, size: [width, height, len], center, sides, trigger: b.out_trigger("Next"), geom_out: b.out_object("geometry"), mesh: None, dirty: true })
}

impl CubeV2 {
    fn build(&mut self, e: &mut Engine) {
        let [mut x, mut y, mut z] = self.size.map(|p| e.num(p) as f32);
        let (mut nx, mut ny, mut nz) = (-x, -y, -z);
        if !e.bool(self.center) {
            (nx, ny, nz) = (0.0, 0.0, 0.0);
        } else {
            (x, y, z, nx, ny, nz) = (x * 0.5, y * 0.5, z * 0.5, nx * 0.5, ny * 0.5, nz * 0.5);
        }
        let mut g = Geometry::default();
        g.vertices = vec![
            nx, ny, z, x, ny, z, x, y, z, nx, y, z, nx, ny, nz, nx, y, nz, x, y, nz, x, ny, nz, nx, y, nz, nx, y, z, x, y, z, x, y, nz,
            nx, ny, nz, x, ny, nz, x, ny, z, nx, ny, z, x, ny, nz, x, y, nz, x, y, z, x, ny, z, nx, ny, nz, nx, ny, z, nx, y, z, nx, y, nz,
        ];
        for n in [[0., 0., 1.], [0., 0., -1.], [0., 1., 0.], [0., -1., 0.], [1., 0., 0.], [-1., 0., 0.]] {
            for _ in 0..4 {
                g.normals.extend(n);
            }
        }
        // "Side" mapping, Flip X on (the defaults): u0 and u1 swapped, bias 0
        let (u0, u1, v0, v1) = (1.0f32, 0.0f32, 0.0f32, 1.0f32);
        g.tex_coords = vec![
            u0, v1, u1, v1, u1, v0, u0, v0, u1, v1, u1, v0, u0, v0, u0, v1, u0, v0, u0, v1, u1, v1, u1, v0,
            u1, v0, u0, v0, u0, v1, u1, v1, u1, v1, u1, v0, u0, v0, u0, v1, u0, v1, u1, v1, u1, v0, u0, v0,
        ];
        let faces: [(usize, [u32; 6]); 6] = [
            (0, [8, 9, 10, 8, 10, 11]),   // top
            (1, [12, 13, 14, 12, 14, 15]), // bottom
            (2, [20, 21, 22, 20, 22, 23]), // left
            (3, [16, 17, 18, 16, 18, 19]), // right
            (5, [4, 5, 6, 4, 6, 7]),       // back
            (4, [0, 1, 2, 0, 2, 3]),       // front
        ];
        for (side, idx) in faces {
            if e.bool(self.sides[side]) {
                g.indices.extend(idx);
            }
        }
        if g.indices.is_empty() {
            if let Some(mut m) = self.mesh.take() {
                m.dispose(&e.cgl.gl);
            }
        } else {
            rebuild_mesh(e, &mut self.mesh, &g);
        }
        // geomOut.setRef(geom)
        e.set(self.geom_out, crate::engine::Value::Obj(std::rc::Rc::new(g)));
        self.dirty = false;
    }
}

impl Op for CubeV2 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p != self.draw {
            self.dirty = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.dirty {
            self.build(e);
        }
        if let (Some(mesh), true) = (&self.mesh, e.bool(self.draw)) {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Meshes.Cube_v2", cube_v2);
    r.insert("Ops.Gl.Meshes.Cube", cube_v1);
    r.insert("Ops.Graphics.Meshes.Cube_v2", cube_v2);
}
