//! Ops.Gl.Meshes.Grid.

use crate::cgl::{Geometry, Mesh};
use crate::engine::{Builder, Engine, MAX_CELLS, Op, PortId};
use crate::ops::Registry;
use crate::ops::gl::meshes::common::GL3_LINES;

// Ops.Gl.Meshes.Grid ---------------------------------------------------------------------------------

struct Grid {
    num: PortId,
    spacing: PortId,
    center: PortId,
    axis: PortId,
    next: PortId,
    mesh: Option<Mesh>,
}

pub fn grid(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let num = b.in_float("Num", 10.0);
    let spacing = b.in_float("Spacing", 1.0);
    let center = b.in_bool("Center", true);
    let axis = b.in_string("Axis", "XY");
    Box::new(Grid { num, spacing, center, axis, next: b.out_trigger("Next"), mesh: None })
}

impl Grid {
    /// init(): lines as vertex pairs (no indices), drawn with the shader's primitive set to LINES
    fn init(&mut self, e: &mut Engine) {
        let space = e.num(self.spacing);
        let num = e.limit("Grid", e.num(self.num).floor(), MAX_CELLS);
        let l = space * num / 2.0;
        let xy = e.get(self.axis).as_str() == "XY";
        let mut v: Vec<f64> = vec![];
        let mut i = -num / 2.0;
        while i < num / 2.0 + 1.0 {
            let s = i * space;
            if xy {
                v.extend([-l, s, 0.0, l, s, 0.0, s, -l, 0.0, s, l, 0.0]);
            } else {
                v.extend([-l, 0.0, s, l, 0.0, s, s, 0.0, -l, s, 0.0, l]);
            }
            i += 1.0;
        }
        if !e.bool(self.center) {
            for k in (0..v.len()).step_by(3) {
                v[k] += l;
                v[k + 1] += l;
            }
        }
        let n = v.len() / 3;
        let g = Geometry { vertices: v.iter().map(|x| *x as f32).collect(), tex_coords: vec![0.0; n * 2], normals: vec![0.0; n * 3], ..Default::default() };
        self.mesh = Some(Mesh::new(&e.cgl.gl, &g));
        e.cgl.state.vao = 0;
    }
}

impl Op for Grid {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if [self.num, self.spacing, self.center, self.axis].contains(&p) {
            if let Some(mut m) = self.mesh.take() {
                m.dispose(&e.cgl.gl);
            }
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.mesh.is_none() {
            self.init(e);
        }
        let sid = e.cgl.current_shader();
        let prim = e.cgl.shaders[sid].prim;
        e.cgl.shaders[sid].prim = Some(GL3_LINES);
        if let Some(mesh) = &self.mesh {
            e.cgl.draw(mesh);
        }
        e.cgl.shaders[sid].prim = prim;
        e.trigger(self.next);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Meshes.Grid", grid);
}
