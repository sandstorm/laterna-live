//! Ops.Gl.Matrix.Camera
//! The "Look At Array" output is not filled (no array consumers ported yet).

use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm::DEG2RAD;
use crate::glm;
use super::look_at::look_at;

struct Camera {
    trigger: PortId,
    mode: PortId,
    near: PortId,
    far: PortId,
    fov: PortId,
    auto_aspect: PortId,
    aspect: PortId,
    eye: [PortId; 3],
    center: [PortId; 3],
    pos: [PortId; 3],
    rot: [PortId; 3],
    out_aspect: PortId,
    move_matrix: glm::Mat4,
    dirty: bool,
    /// Camera_v2: "Identity" resets the view matrix first
    identity: Option<PortId>,
}

pub fn camera(b: &mut Builder) -> Box<dyn Op> {
    camera_impl(b, false)
}

pub fn camera_v2(b: &mut Builder) -> Box<dyn Op> {
    camera_impl(b, true)
}

fn camera_impl(b: &mut Builder, v2: bool) -> Box<dyn Op> {
    b.in_trigger("render");
    let trigger = b.out_trigger("trigger");
    let identity = v2.then(|| b.in_bool("Identity", true));
    let mode = b.in_string("projection mode", "prespective");
    let near = b.in_float("frustum near", 0.01);
    let far = b.in_float("frustum far", 5000.0);
    let fov = b.in_float("fov", 45.0);
    let auto_aspect = b.in_bool("Auto Aspect Ratio", true);
    let aspect = b.in_float("Aspect Ratio", 1.0);
    let eye = [b.in_float("eye X", 0.0), b.in_float("eye Y", 0.0), b.in_float("eye Z", 5.0)];
    let center = [b.in_float("center X", 0.0), b.in_float("center Y", 0.0), b.in_float("center Z", 0.0)];
    let pos = [b.in_float("truck", 0.0), b.in_float("boom", 0.0), b.in_float("dolly", 0.0)];
    let rot = [b.in_float("tilt", 0.0), b.in_float("pan", 0.0), b.in_float("roll", 0.0)];
    let out_aspect = b.out_number("Aspect");
    b.out_array("Look At Array");
    Box::new(Camera { trigger, mode, near, far, fov, auto_aspect, aspect, eye, center, pos, rot, out_aspect, move_matrix: glm::identity(), dirty: true, identity })
}

impl Op for Camera {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if self.pos.contains(&p) || self.rot.contains(&p) {
            self.dirty = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let asp = if !e.bool(self.auto_aspect) {
            e.num(self.aspect)
        } else {
            let vp = e.cgl.viewport;
            vp[2] as f64 / vp[3] as f64
        };
        e.set_num(self.out_aspect, asp);
        e.cgl.push_view_matrix();
        if self.identity.is_some_and(|p| e.bool(p)) {
            e.cgl.v_matrix = glm::identity();
        }
        if self.dirty {
            let mut m = glm::identity();
            let pos = self.pos.map(|p| e.num(p));
            if pos != [0.0; 3] {
                m = glm::translate(&m, pos.map(|v| v as f32));
            }
            let [rx, ry, rz] = self.rot.map(|p| e.num(p));
            if rx != 0.0 {
                m = glm::rotate_x(&m, rx * DEG2RAD);
            }
            if ry != 0.0 {
                m = glm::rotate_y(&m, ry * DEG2RAD);
            }
            if rz != 0.0 {
                m = glm::rotate_z(&m, rz * DEG2RAD);
            }
            self.move_matrix = m;
            self.dirty = false;
        }
        e.cgl.v_matrix = glm::multiply(&e.cgl.v_matrix, &self.move_matrix);
        e.cgl.push_p_matrix();
        e.cgl.push_view_matrix();
        let (fov, near, far) = (e.num(self.fov), e.num(self.near), e.num(self.far));
        match e.get(self.mode).as_str().as_str() {
            "prespective" => e.cgl.p_matrix = glm::perspective(fov * 0.0174533, asp, near, far),
            "ortogonal" => {
                let s = fov / 14.0;
                e.cgl.p_matrix = glm::ortho(-s, s, -s / asp, s / asp, near, far);
            }
            _ => {}
        }
        let eye = self.eye.map(|p| e.num(p));
        let center = self.center.map(|p| e.num(p));
        let look = look_at(eye, center, [0.0, 1.0, 0.0]);
        e.cgl.v_matrix = glm::multiply(&e.cgl.v_matrix, &look);
        e.trigger(self.trigger);
        e.cgl.pop_view_matrix();
        e.cgl.pop_p_matrix();
        e.cgl.pop_view_matrix();
    }
}
