//! Ops.Gl.Meshes.Line

use std::rc::Rc;
use crate::cgl::{Geometry, Mesh};
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::gl::meshes::common::{GL3_LINES, rebuild_mesh};

struct Line {
    coords: [PortId; 6],
    next: PortId,
    out_arr: PortId,
    /// geom.vertices; JS initialises z2 from x2 (sic), onChange fixes it
    verts: [f32; 6],
    /// the Array output: only updated by onChange, starts at zeros
    arr: [f64; 6],
    mesh: Option<Mesh>,
    changed: bool,
}

pub fn line(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let coords = [
        b.in_float("X 1", 0.0), b.in_float("Y 1", 0.0), b.in_float("Z 1", 0.0),
        b.in_float("X 2", 1.0), b.in_float("Y 2", 1.0), b.in_float("Z 2", 1.0),
    ];
    let next = b.out_trigger("Next");
    let out_arr = b.out_array("Array");
    let v = |i: usize| b.e.num(coords[i]) as f32;
    let verts = [v(0), v(1), v(2), v(3), v(4), v(3)];
    Box::new(Line { coords, next, out_arr, verts, arr: [0.0; 6], mesh: None, changed: true })
}

impl Op for Line {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if let Some(i) = self.coords.iter().position(|&c| c == p) {
            let v = e.num(p);
            self.arr[i] = v;
            self.verts[i] = v as f32;
            self.changed = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.changed {
            let g = Geometry { vertices: self.verts.to_vec(), ..Default::default() };
            rebuild_mesh(e, &mut self.mesh, &g);
            if let Some(m) = &mut self.mesh {
                m.prim = Some(GL3_LINES);
            }
            e.set(self.out_arr, Value::Arr(Rc::new(self.arr.to_vec())));
            self.changed = false;
        }
        if let Some(mesh) = &self.mesh {
            e.cgl.draw(mesh);
        }
        e.trigger(self.next);
    }
}
