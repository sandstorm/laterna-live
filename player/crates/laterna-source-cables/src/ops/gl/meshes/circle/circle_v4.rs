//! Ops.Graphics.Meshes.Circle_v4

use std::rc::Rc;
use crate::cgl::{Geometry, Mesh};
use crate::engine::{Builder, Engine, MAX_CELLS, Op, PortId, Value};
use crate::glm::DEG2RAD;
use crate::ops::gl::meshes::common::rebuild_mesh;

struct CircleV4 {
    radius: PortId,
    inner: PortId,
    segments: PortId,
    percent: PortId,
    steps: PortId,
    invert_steps: PortId,
    mapping: PortId,
    spline: PortId,
    draw: PortId,
    trigger: PortId,
    geom_out: PortId,
    mesh: Option<Mesh>,
    dirty: bool,
    /// Circle_v3: "round" texture coordinates differ, and ring segments also start at i = 0
    v3: bool,
}

pub fn circle_v3(b: &mut Builder) -> Box<dyn Op> {
    circle(b, true)
}

pub fn circle_v4(b: &mut Builder) -> Box<dyn Op> {
    circle(b, false)
}

fn circle(b: &mut Builder, v3: bool) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(CircleV4 {
        v3,
        radius: b.in_float("radius", 0.5),
        inner: b.in_float("innerRadius", 0.0),
        segments: b.in_float("segments", 40.0),
        percent: b.in_float("percent", 1.0),
        steps: b.in_float("steps", 0.0),
        invert_steps: b.in_bool("invertSteps", false),
        mapping: b.in_string("mapping", "flat"),
        spline: b.in_bool("Spline", false),
        draw: b.in_bool("Draw", true),
        trigger: b.out_trigger("trigger"),
        geom_out: b.out_object("geometry"),
        mesh: None,
        dirty: true,
    })
}

impl CircleV4 {
    fn calc(&mut self, e: &mut Engine) -> Result<(), String> {
        if e.bool(self.spline) {
            return Err("Circle_v4: Spline mode not implemented".into());
        }
        let segs = e.limit("Circle segments", e.num(self.segments).floor().max(3.0), MAX_CELLS);
        let radius = e.num(self.radius);
        let inner = e.num(self.inner);
        let perc = e.num(self.percent).max(0.0);
        let round = e.get(self.mapping).as_str() == "round";
        let end = e.limit("Circle segments", segs * perc, MAX_CELLS);
        let mut faces: Vec<[f32; 3]> = vec![];
        let mut tc: Vec<f32> = vec![];
        let (mut normals, mut tangents, mut bitangents) = (vec![], vec![], vec![]);
        let (mut old_x, mut old_y) = (0.0f64, 0.0f64);
        let (mut old_tx, mut old_ty) = (0.0f64, 0.0f64);
        let mut g;
        if inner <= 0.0 {
            let mut i = 0.0;
            while i <= end {
                let rad = (360.0 / segs) * i * DEG2RAD;
                let (x, y) = (rad.cos() * radius, rad.sin() * radius);
                let (tx, ty, tix, tiy) = if round && self.v3 {
                    (1.0 - i / segs, 0.0, 1.0 - i / segs, 1.0)
                } else if round {
                    (1.0 - (i + 1.0) / segs, 0.0, i / segs, 1.0)
                } else {
                    ((rad.cos() + 1.0) / 2.0, 1.0 - (rad.sin() + 1.0) / 2.0, 0.5, 0.5)
                };
                faces.extend([[0.0, 0.0, 0.0], [old_x as f32, old_y as f32, 0.0], [x as f32, y as f32, 0.0]]);
                tc.extend([tix, tiy, old_tx, old_ty, tx, ty].map(|v| v as f32));
                normals.extend([0.0, 0.0, 1.0f32].repeat(3));
                tangents.extend([1.0, 0.0, 0.0f32].repeat(3));
                bitangents.extend([0.0, -1.0, 0.0f32].repeat(3));
                (old_tx, old_ty, old_x, old_y) = (tx, ty, x, y);
                i += 1.0;
            }
            g = Geometry::from_faces(&faces);
            g.tex_coords = tc;
        } else {
            let steps = e.num(self.steps);
            let invert = e.bool(self.invert_steps);
            let (mut old_xi, mut old_yi, mut old_txi) = (0.0f64, 0.0f64, 0.0f64);
            let (mut tx, mut txi) = (0.0f64, 0.0f64);
            let mut count = 0i64;
            let mut i = 0.0;
            while i <= end {
                count += 1;
                let rad = (360.0 / segs) * i * DEG2RAD;
                let (x, y) = (rad.cos() * radius, rad.sin() * radius);
                let (xi, yi) = (rad.cos() * inner * radius, rad.sin() * inner * radius);
                if round {
                    tx = 1.0 - i / segs;
                    txi = tx;
                }
                let step = steps.trunc() as i64; // parseInt(steps)
                let emit = steps == 0.0 || (step != 0 && ((count % step == 0 && !invert) || (count % step != 0 && invert)));
                if (i > 0.0 || self.v3) && emit {
                    faces.extend([[xi, yi, 0.0], [old_x, old_y, 0.0], [x, y, 0.0]].map(|v| v.map(|c| c as f32)));
                    faces.extend([[old_xi, old_yi, 0.0], [old_x, old_y, 0.0], [xi, yi, 0.0]].map(|v| v.map(|c| c as f32)));
                    if round && !self.v3 {
                        let t = 1.0 - i / segs;
                        let t2 = 1.0 - (i + 1.0) / segs;
                        tc.extend([t2, 1.0, t, 0.0, t2, 0.0, t, 1.0, t, 0.0, t2, 1.0].map(|v| v as f32));
                    } else {
                        tc.extend([tx, 0.0, old_tx, 0.0, txi, 1.0, tx, 1.0, old_tx, 0.0, old_txi, 1.0].map(|v| v as f32));
                    }
                    normals.extend([0.0, 0.0, 1.0f32].repeat(6));
                    tangents.extend([1.0, 0.0, 0.0f32].repeat(6));
                    bitangents.extend([0.0, 0.0, -1.0f32].repeat(6));
                }
                (old_txi, old_tx, old_x, old_y, old_xi, old_yi) = (txi, tx, x, y, xi, yi);
                i += 1.0;
            }
            let _ = old_ty;
            g = Geometry::from_faces(&faces);
            if round { g.tex_coords = tc } else { g = g.map_tex_coords_2d() }
        }
        g.normals = normals;
        g.tangents = tangents;
        g.bitangents = bitangents;
        rebuild_mesh(e, &mut self.mesh, &g);
        // geomOut.setRef(geom): instancers and other geometry ops take it
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
        self.dirty = false;
        Ok(())
    }
}

impl Op for CircleV4 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p != self.draw {
            self.dirty = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.dirty {
            if let Err(err) = self.calc(e) {
                if !e.log.contains(&err) {
                    e.log.push(err);
                }
                self.dirty = false;
            }
        }
        if let (Some(mesh), true) = (&self.mesh, e.bool(self.draw)) {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}
