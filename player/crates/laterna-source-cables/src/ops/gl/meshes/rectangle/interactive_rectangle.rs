//! Ops.Gl.InteractiveRectangle_v2
//! Renders its rectangle and reports its screen bounds; the pointer outputs stay false/0 (no DOM, no pointer).

use std::rc::Rc;
use crate::cgl::{Geometry, Mesh};
use crate::engine::{Builder, Engine, Op, PortId, Value};

struct InteractiveRectangle {
    trigger: PortId,
    w: PortId,
    h: PortId,
    px: PortId,
    py: PortId,
    axis: PortId,
    render_rect: PortId,
    active: PortId,
    geom_out: PortId,
    bounds: [PortId; 4], // Top, Left, Right, Bottom
    mesh: Option<Mesh>,
    /// divAlign (only set for centered pivots, as in the op)
    align: [f64; 2],
}

pub fn interactive_rectangle_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger in");
    let trigger = b.out_trigger("Trigger out");
    let w = b.in_float("Width", 1.0);
    let h = b.in_float("Height", 1.0);
    b.in_string("ID", "");
    b.in_string("Class", "");
    let px = b.in_string("Pivot x", "center");
    let py = b.in_string("Pivot y", "center");
    let axis = b.in_string("Axis", "xy");
    b.in_bool("Is Interactive", true);
    let render_rect = b.in_bool("Render Rectangle", true);
    b.in_bool("Show Boundings", true);
    b.in_string("Cursor", "pointer");
    let active = b.in_bool("Render", true);
    let geom_out = b.out_object("geometry");
    b.out_number("Pointer Hover");
    b.out_number("Pointer Down");
    b.out_number("Pointer X");
    b.out_number("Pointer Y");
    let bounds = [b.out_number("Top"), b.out_number("Left"), b.out_number("Right"), b.out_number("Bottom")];
    b.out_trigger("Left Click");
    b.out_object("Dom Element");
    let mut op = InteractiveRectangle { trigger, w, h, px, py, axis, render_rect, active, geom_out, bounds, mesh: None, align: [0.0; 2] };
    op.rebuild(b.e);
    Box::new(op)
}

impl InteractiveRectangle {
    fn rebuild(&mut self, e: &mut Engine) {
        let (w, h) = (e.num(self.w), e.num(self.h));
        let (mut x, mut y) = (0.0, 0.0);
        match e.get(self.px).as_str().as_str() {
            "center" => self.align[0] = -w / 2.0,
            "right" => x = -w / 2.0,
            "left" => x = w / 2.0,
            _ => {}
        }
        match e.get(self.py).as_str().as_str() {
            "center" => self.align[1] = -h / 2.0,
            "top" => y = -h / 2.0,
            "bottom" => y = h / 2.0,
            _ => {}
        }
        let axis = e.get(self.axis).as_str();
        let (mut verts, mut tc, mut norms) = (vec![], vec![], vec![]);
        for r in 0..=1 {
            for c in 0..=1 {
                verts.push((c as f64 * w - w / 2.0 + x) as f32);
                if axis == "xz" {
                    verts.push(0.0);
                }
                verts.push((r as f64 * h - h / 2.0 + y) as f32);
                if axis == "xy" {
                    verts.push(0.0);
                }
                tc.extend([c as f32, 1.0 - r as f32]);
                if axis == "xz" {
                    norms.extend([0.0, 1.0, 0.0]);
                }
                if axis == "xy" {
                    norms.extend([0.0, 0.0, -1.0]);
                }
            }
        }
        let g = Geometry { vertices: verts, tex_coords: tc, normals: norms, indices: vec![0, 2, 1, 1, 2, 3], ..Default::default() };
        if let Some(mut m) = self.mesh.take() {
            m.dispose(&e.cgl.gl);
        }
        self.mesh = Some(Mesh::new(&e.cgl.gl, &g));
        e.cgl.state.vao = 0;
        e.set(self.geom_out, Value::None);
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
    }

    /// updateDivSize: the rectangle's corners in canvas pixels
    fn update_bounds(&self, e: &mut Engine) {
        use crate::ops::gl::matrix::transform::transform_mat4;
        let mv = crate::glm::multiply(&e.cgl.v_matrix, &e.cgl.m_matrix);
        let p = e.cgl.p_matrix;
        let (cw, ch) = (e.cgl.width as f64, e.cgl.height as f64);
        let (w, h) = (e.num(self.w), e.num(self.h));
        let a = self.align;
        let corners = [[a[0], a[1]], [a[0] + w, a[1]], [a[0], a[1] + h], [a[0] + w, a[1] + h]].map(|[x, y]| {
            // pos is a Float32Array vec3
            let pos = transform_mat4([x as f32 as f64, y as f32 as f64, 0.0], &mv);
            let t = transform_mat4(pos, &p);
            (t[0] * cw / 2.0 + cw / 2.0, ch - (t[1] * ch / 2.0 + ch / 2.0))
        });
        let fold = |f: fn(f64, f64) -> f64, k: usize| corners.iter().map(|c| if k == 0 { c.0 } else { c.1 }).reduce(f).unwrap();
        let (left, top) = (fold(f64::min, 0), fold(f64::min, 1));
        let (right, bottom) = (fold(f64::max, 0), fold(f64::max, 1));
        for (port, v) in self.bounds.iter().zip([top, left, right, bottom]) {
            e.set_num(*port, v);
        }
    }
}

impl Op for InteractiveRectangle {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if [self.axis, self.px, self.py, self.w, self.h].contains(&p) {
            self.rebuild(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.update_bounds(e);
        if let (true, true, Some(m)) = (e.bool(self.active), e.bool(self.render_rect), &self.mesh) {
            e.cgl.draw(m);
        }
        e.trigger(self.trigger);
    }
}
