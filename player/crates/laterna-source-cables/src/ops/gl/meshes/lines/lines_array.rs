//! Ops.Gl.Meshes.LinesArray

use crate::cgl::{Geometry, Mesh};
use crate::engine::{Builder, Engine, MAX_CELLS, Op, PortId};
use crate::ops::gl::meshes::common::{GL3_LINES, rebuild_mesh};

struct LinesArray {
    size: [PortId; 2],
    log: PortId,
    pivot: [PortId; 2],
    grid: [PortId; 2], // num columns, num rows
    axis: PortId,
    trigger: PortId,
    mesh: Option<Mesh>,
    dirty: bool,
}

pub fn lines_array(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let size = [b.in_float("width", 10.0), b.in_float("height", 1.0)];
    let log = b.in_bool("Logarithmic", false);
    let pivot = [b.in_string("pivot x", "center"), b.in_string("pivot y", "center")];
    let grid = [b.in_float("num columns", 10.0), b.in_float("num rows", 10.0)];
    let axis = b.in_string("axis", "xy");
    let trigger = b.out_trigger("trigger");
    // "Point Arrays" (array of per-row point arrays) is not carried: no native op consumes it yet
    b.out_array("Point Arrays");
    Box::new(LinesArray { size, log, pivot, grid, axis, trigger, mesh: None, dirty: true })
}

impl LinesArray {
    fn rebuild(&mut self, e: &mut Engine) {
        self.dirty = false;
        let (w, h) = (e.num(self.size[0]), e.num(self.size[1]));
        let x = match e.get(self.pivot[0]).as_str().as_str() { "right" => -w / 2.0, "left" => w / 2.0, _ => 0.0 };
        let y = match e.get(self.pivot[1]).as_str().as_str() { "top" => -h / 2.0, "bottom" => h / 2.0, _ => 0.0 };
        let num_cols = e.limit("LinesArray columns", e.num(self.grid[0]).trunc(), MAX_CELLS);
        let num_rows = e.limit("LinesArray rows", e.num(self.grid[1]).trunc(), (MAX_CELLS / num_cols.max(1.0)).floor());
        let (step_col, step_row) = (w / num_cols, h / num_rows);
        let do_log = e.bool(self.log);
        let xz = e.get(self.axis).as_str() == "xz";
        let min = (1.0 / num_rows).ln();
        let mut g = Geometry::default();
        let mut count = 0u32;
        let (nr, nc) = (num_rows.max(-1.0) as i64, num_cols.max(-1.0) as i64);
        for r in (0..=nr).rev() {
            let mut last: Option<([f64; 3], [f64; 2])> = None;
            for c in (0..=nc).rev() {
                let (r, c) = (r as f64, c as f64);
                let vx = c * step_col - w / 2.0 + x;
                let mut vy = if do_log { ((r / num_rows).ln() / min) * h - h / 2.0 + y } else { r * step_row - h / 2.0 + y };
                let tx = c / num_cols;
                let ty = if do_log { (r / num_rows).ln() / min } else { 1.0 - r / num_rows };
                let mut vz = 0.0;
                if xz {
                    vz = vy;
                    vy = 0.0;
                }
                if let Some((lv, lt)) = last {
                    g.vertices.extend([lv[0] as f32, lv[1] as f32, lv[2] as f32, vx as f32, vy as f32, vz as f32]);
                    g.tex_coords.extend([lt[0] as f32, lt[1] as f32, tx as f32, ty as f32]);
                    g.indices.extend([count, count + 1]);
                    count += 2;
                }
                last = Some(([vx, vy, vz], [tx, ty]));
            }
        }
        rebuild_mesh(e, &mut self.mesh, &g);
        if let Some(m) = &mut self.mesh {
            m.prim = Some(GL3_LINES);
        }
    }
}

impl Op for LinesArray {
    fn changed(&mut self, _e: &mut Engine, _p: PortId) {
        // JS rebuilds 60ms later (setTimeout); here on the next render
        self.dirty = true;
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.dirty {
            self.rebuild(e);
        }
        if let Some(mesh) = &self.mesh {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}
