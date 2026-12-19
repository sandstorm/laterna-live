//! Ops.Gl.Meshes.Rectangle_v2 (old op, in exports only): geometry at the port size, no scale matrix -

use std::rc::Rc;
use crate::cgl::{Geometry, Mesh};
use crate::engine::{Builder, Engine, MAX_CELLS, Op, PortId, Value};
use crate::ops::gl::meshes::common::rebuild_mesh;
use crate::ops::js::js_round;

struct RectangleV2 {
    width: PortId,
    height: PortId,
    pivot: [PortId; 2],
    grid: [PortId; 2],
    axis: PortId,
    active: PortId,
    trigger: PortId,
    geom_out: PortId,
    mesh: Option<Mesh>,
    dirty: bool,
    /// v1 (Ops.Gl.Meshes.Rectangle): builds at construction and on every change, so its geometry output is set
    /// even when the op is never rendered (patches feed it to RenderGeometry)
    eager: bool,
}

pub fn rectangle_v1(b: &mut Builder) -> Box<dyn Op> {
    rectangle(b, true)
}

pub fn rectangle_v2(b: &mut Builder) -> Box<dyn Op> {
    rectangle(b, false)
}

fn rectangle(b: &mut Builder, eager: bool) -> Box<dyn Op> {
    b.in_trigger("render");
    let trigger = b.out_trigger("trigger");
    let op = RectangleV2 {
        width: b.in_float("width", 1.0),
        height: b.in_float("height", 1.0),
        // inSwitch without default, then .set("center") / .set("xy") in the constructor
        pivot: [b.in_string("pivot x", "center"), b.in_string("pivot y", "center")],
        grid: [b.in_float("num columns", 1.0), b.in_float("num rows", 1.0)],
        axis: b.in_string("axis", "xy"),
        active: b.in_bool("Active", true),
        trigger,
        geom_out: b.out_object("geometry"),
        mesh: None,
        dirty: true,
        eager,
    };
    let mut op = op;
    if eager {
        op.rebuild(b.e);
    }
    Box::new(op)
}

impl RectangleV2 {
    fn rebuild(&mut self, e: &mut Engine) {
        let xz = e.get(self.axis).as_str() == "xz";
        let (w, h) = (e.num(self.width), e.num(self.height));
        let x = match e.get(self.pivot[0]).as_str().as_str() { "right" => -w / 2.0, "left" => w / 2.0, _ => 0.0 };
        let y = match e.get(self.pivot[1]).as_str().as_str() { "top" => -h / 2.0, "bottom" => h / 2.0, _ => 0.0 };
        let cols = e.limit("Rectangle columns", js_round(e.num(self.grid[0])).max(1.0), MAX_CELLS);
        let rows = e.limit("Rectangle rows", js_round(e.num(self.grid[1])).max(1.0), (MAX_CELLS / cols).floor()) as usize;
        let cols = cols as usize;
        let (sc, sr) = (w / cols as f64, h / rows as f64);
        let mut g = Geometry::default();
        for r in 0..=rows {
            for c in 0..=cols {
                let vx = (c as f64 * sc - w / 2.0 + x) as f32;
                let vy = (r as f64 * sr - h / 2.0 + y) as f32;
                if xz { g.vertices.extend([vx, 0.0, vy]) } else { g.vertices.extend([vx, vy, 0.0]) }
                g.tex_coords.extend([(c as f64 / cols as f64) as f32, (1.0 - r as f64 / rows as f64) as f32]);
                if xz {
                    g.normals.extend([0.0, 1.0, 0.0]);
                    g.tangents.extend([1.0, 0.0, 0.0]);
                    g.bitangents.extend([0.0, 0.0, 1.0]);
                } else {
                    g.normals.extend([0.0, 0.0, 1.0]);
                    g.tangents.extend([-1.0, 0.0, 0.0]);
                    g.bitangents.extend([0.0, -1.0, 0.0]);
                }
            }
        }
        for c in 0..cols {
            for r in 0..rows {
                let ind = (c + (cols + 1) * r) as u32;
                let (v1, v2, v3, v4) = (ind, ind + 1, ind + cols as u32 + 1, ind + 1 + cols as u32 + 1);
                g.indices.extend([v1, v3, v2, v2, v3, v4]);
            }
        }
        rebuild_mesh(e, &mut self.mesh, &g);
        // v1: geomOut.set(null); geomOut.set(geom) — v2: setRef(geom)
        if self.eager {
            e.set(self.geom_out, Value::None);
        }
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
        self.dirty = false;
    }
}

impl Op for RectangleV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p != self.active {
            self.dirty = true;
            if self.eager {
                self.rebuild(e);
            }
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.cgl.current_effect.is_some() {
            return; // checkOpNotInTextureEffect
        }
        if self.dirty {
            self.rebuild(e);
        }
        if let Some(mesh) = &self.mesh {
            if e.bool(self.active) {
                e.cgl.draw(mesh);
            }
        }
        e.trigger(self.trigger);
    }
}
