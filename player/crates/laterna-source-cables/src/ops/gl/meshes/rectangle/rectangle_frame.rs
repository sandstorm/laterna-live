//! Ops.Gl.Meshes.RectangleFrame_v2

use std::rc::Rc;
use crate::cgl::{Geometry, Mesh};
use crate::engine::{Builder, Engine, Op, PortId, Value};

struct RectangleFrame {
    w: PortId,
    h: PortId,
    th: PortId,
    px: PortId,
    py: PortId,
    trigger: PortId,
    geom_out: PortId,
    sides: [PortId; 4],
    active: PortId,
    mesh: Option<Mesh>,
    /// geom.texCoords, made on the first create only
    tex_coords: Vec<f32>,
}

pub fn rectangle_frame_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let w = b.in_float("Width", 1.0);
    let h = b.in_float("Height", 1.0);
    let th = b.in_float("Thickness", -0.1);
    let px = b.in_string("pivot x", "center");
    let py = b.in_string("pivot y", "center");
    let trigger = b.out_trigger("trigger");
    let geom_out = b.out_object("Geometry");
    let sides = [b.in_bool("Draw Top", true), b.in_bool("Draw Bottom", true), b.in_bool("Draw Left", true), b.in_bool("Draw Right", true)];
    let active = b.in_bool("Active", true);
    Box::new(RectangleFrame { w, h, th, px, py, trigger, geom_out, sides, active, mesh: None, tex_coords: vec![] })
}

impl RectangleFrame {
    fn create(&mut self, e: &mut Engine) {
        let (w, h, th) = (e.num(self.w), e.num(self.h), e.num(self.th));
        let mut x = -w / 2.0;
        let mut y = -h / 2.0;
        match e.get(self.px).as_str().as_str() {
            "right" => x = -w,
            "left" => x = 0.0,
            _ => {}
        }
        match e.get(self.py).as_str().as_str() {
            "top" => y = -h,
            "bottom" => y = 0.0,
            _ => {}
        }
        let v = [x, y, 0.0, x + w, y, 0.0, x + w, y + h, 0.0, x, y + h, 0.0, x - th, y - th, 0.0, x + w + th, y - th, 0.0, x + w + th, y + h + th, 0.0, x - th, y + h + th, 0.0];
        let [top, bottom, left, right] = self.sides.map(|p| e.bool(p));
        let mut ind: Vec<u32> = vec![];
        if bottom {
            ind.extend([0, 1, 4, 1, 5, 4]);
        }
        if right {
            ind.extend([1, 2, 5, 5, 2, 6]);
        }
        if top {
            ind.extend([7, 6, 3, 6, 2, 3]);
        }
        if left {
            ind.extend([0, 4, 3, 4, 7, 3]);
        }
        if self.tex_coords.is_empty() {
            self.tex_coords = v.chunks(3).flat_map(|p| [(p[0] / w - 0.5) as f32, (p[1] / h - 0.5) as f32]).collect();
        }
        let g = Geometry {
            vertices: v.iter().map(|x| *x as f32).collect(),
            tex_coords: self.tex_coords.clone(),
            normals: [0.0, 0.0, 1.0].repeat(8),
            tangents: [1.0, 0.0, 0.0].repeat(8),
            bitangents: [0.0, 1.0, 0.0].repeat(8),
            indices: ind,
        };
        if let Some(mut m) = self.mesh.take() {
            m.dispose(&e.cgl.gl);
        }
        self.mesh = Some(Mesh::new(&e.cgl.gl, &g));
        e.cgl.state.vao = 0;
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
    }
}

impl Op for RectangleFrame {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if [self.w, self.px, self.py, self.h, self.th].contains(&p) || self.sides.contains(&p) {
            if let Some(mut m) = self.mesh.take() {
                m.dispose(&e.cgl.gl);
            }
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.mesh.is_none() {
            self.create(e);
        }
        if let (true, Some(m)) = (e.bool(self.active), &self.mesh) {
            e.cgl.draw(m);
        }
        e.trigger(self.trigger);
    }
}
