//! Ops.Graphics.Meshes.Rectangle_v4

use std::rc::Rc;
use crate::cgl::{Geometry, Mesh};
use crate::engine::{Builder, Engine, MAX_CELLS, Op, PortId, Value};
use crate::ops::gl::meshes::common::rebuild_mesh;

struct RectangleV4 {
    draw: PortId,
    width: PortId,
    height: PortId,
    pivot: [PortId; 2],
    axis: PortId,
    flip: [PortId; 2],
    grid: [PortId; 2],
    trigger: PortId,
    geom_out: PortId,
    mesh: Option<Mesh>,
    dirty: bool,
}

pub fn rectangle_v4(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(RectangleV4 {
        draw: b.in_bool("Render Mesh", true),
        width: b.in_float("width", 1.0),
        height: b.in_float("height", 1.0),
        pivot: [b.in_string("pivot x", "center"), b.in_string("pivot y", "center")],
        axis: b.in_string("axis", "xy"),
        flip: [b.in_bool("Flip TexCoord X", false), b.in_bool("Flip TexCoord Y", true)],
        grid: [b.in_float("num columns", 1.0), b.in_float("num rows", 1.0)],
        trigger: b.out_trigger("trigger"),
        geom_out: b.out_object("geometry"),
        mesh: None,
        dirty: true,
    })
}

impl RectangleV4 {
    fn scaled(&self, e: &Engine) -> bool {
        !e.is_linked(self.geom_out)
    }

    fn rebuild(&mut self, e: &mut Engine) {
        let xz = e.get(self.axis).as_str() == "xz";
        let (mut w, mut h) = (e.num(self.width), e.num(self.height));
        if self.scaled(e) {
            w = 1.0;
            h = 1.0;
        }
        let x = match e.get(self.pivot[0]).as_str().as_str() { "right" => -w / 2.0, "left" => w / 2.0, _ => 0.0 };
        let y = match e.get(self.pivot[1]).as_str().as_str() { "top" => -h / 2.0, "bottom" => h / 2.0, _ => 0.0 };
        let cols = e.limit("Rectangle columns", e.num(self.grid[0]).round().max(1.0), MAX_CELLS);
        let rows = e.limit("Rectangle rows", e.num(self.grid[1]).round().max(1.0), (MAX_CELLS / cols).floor()) as usize;
        let cols = cols as usize;
        let (sc, sr) = (w / cols as f64, h / rows as f64);
        let mut g = Geometry::default();
        for r in 0..=rows {
            for c in 0..=cols {
                let vx = (c as f64 * sc - w / 2.0 + x) as f32;
                let vy = (r as f64 * sr - h / 2.0 + y) as f32;
                if xz { g.vertices.extend([vx, 0.0, vy]) } else { g.vertices.extend([vx, vy, 0.0]) }
                g.tex_coords.extend([(c as f64 / cols as f64) as f32, (r as f64 / rows as f64) as f32]);
                if xz {
                    g.normals.extend([0.0, 1.0, 0.0]);
                    g.tangents.extend([0.0, 0.0, 0.0]);
                    g.bitangents.extend([0.0, 0.0, 1.0]);
                } else {
                    g.normals.extend([0.0, 0.0, 1.0]);
                    g.tangents.extend([1.0, 0.0, 0.0]);
                    g.bitangents.extend([0.0, 1.0, 0.0]);
                }
            }
        }
        for c in 0..cols {
            for r in 0..rows {
                let ind = (c + (cols + 1) * r) as u32;
                let (v1, v2, v3, v4) = (ind, ind + 1, ind + cols as u32 + 1, ind + 1 + cols as u32 + 1);
                if xz { g.indices.extend([v1, v3, v2, v2, v3, v4]) } else { g.indices.extend([v1, v2, v3, v3, v2, v4]) }
            }
        }
        if e.bool(self.flip[1]) {
            for i in (0..g.tex_coords.len()).step_by(2) { g.tex_coords[i + 1] = 1.0 - g.tex_coords[i + 1]; }
        }
        if e.bool(self.flip[0]) {
            for i in (0..g.tex_coords.len()).step_by(2) { g.tex_coords[i] = 1.0 - g.tex_coords[i]; }
        }
        rebuild_mesh(e, &mut self.mesh, &g);
        // geomOut.setRef(geom) (at its real size when linked, see scaled)
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
        self.dirty = false;
    }
}

impl Op for RectangleV4 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        // width/height only change the scale matrix unless the geometry output is used
        if (p == self.width || p == self.height) && self.scaled(e) {
            return;
        }
        self.dirty = true;
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.dirty {
            self.rebuild(e);
        }
        if let Some(mesh) = &self.mesh {
            if e.bool(self.draw) {
                let scaled = self.scaled(e);
                if scaled {
                    let (w, h) = (e.num(self.width) as f32, e.num(self.height) as f32);
                    let xz = e.get(self.axis).as_str() == "xz";
                    e.cgl.push_model_matrix();
                    e.cgl.scale_model(if xz { [w, 1.0, h] } else { [w, h, 1.0] });
                }
                e.cgl.draw(mesh);
                if scaled {
                    e.cgl.pop_model_matrix();
                }
            }
        }
        e.trigger(self.trigger);
    }
}
