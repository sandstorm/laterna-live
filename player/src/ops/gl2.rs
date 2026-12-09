//! gl2 group: small Gl ops (depth clear, texture switch).

use crate::engine::{Builder, Engine, Op, PortId};
use crate::gl;
use crate::glm::{self, DEG2RAD};

// Ops.Gl.ClearDepth ------------------------------------------------------------------------------

struct ClearDepth {
    trigger: PortId,
}

pub fn clear_depth(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(ClearDepth { trigger: b.out_trigger("trigger") })
}

impl Op for ClearDepth {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        unsafe { (e.cgl.gl.Clear)(gl::DEPTH_BUFFER_BIT) };
        e.trigger(self.trigger);
    }
}

// Ops.Gl.CanvasInfo ------------------------------------------------------------------------------
// The native canvas has pixel density 1 (as MainLoop_v2), so Display and CSS units agree. Canvas
// element outputs stay empty.

struct CanvasInfo {
    width: PortId,
    height: PortId,
    pixel_ratio: PortId,
    aspect: PortId,
    landscape: PortId,
}

pub fn canvas_info(b: &mut Builder) -> Box<dyn Op> {
    let width = b.out_number("width");
    let height = b.out_number("height");
    b.in_string("Pixel Unit", "Display");
    let mut op = CanvasInfo {
        width,
        height,
        pixel_ratio: b.out_number("Pixel Ratio"),
        aspect: b.out_number("Aspect Ratio"),
        landscape: b.out_number("Landscape"),
    };
    b.out_object("Canvas");
    b.out_object("Canvas Parent");
    op.update(b.e);
    Box::new(op)
}

impl CanvasInfo {
    fn update(&mut self, e: &mut Engine) {
        let (w, h) = (e.cgl.width as f64, e.cgl.height as f64);
        e.set_num(self.height, h);
        e.set_num(self.width, w);
        e.set_num(self.pixel_ratio, 1.0);
        e.set_num(self.aspect, w / h);
        e.set_num(self.landscape, if w > h { 1.0 } else { 0.0 });
    }
}

impl Op for CanvasInfo {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e);
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        self.update(e); // cgl "resize": the canvas size is final once the patch is loaded
    }
}

// Ops.Gl.Matrix.Camera ---------------------------------------------------------------------------
// The "Look At Array" output is not filled (no array consumers ported yet).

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
}

pub fn camera(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let trigger = b.out_trigger("trigger");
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
    Box::new(Camera { trigger, mode, near, far, fov, auto_aspect, aspect, eye, center, pos, rot, out_aspect, move_matrix: glm::identity(), dirty: true })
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
        let look = super::camera::look_at(eye, center, [0.0, 1.0, 0.0]);
        e.cgl.v_matrix = glm::multiply(&e.cgl.v_matrix, &look);
        e.trigger(self.trigger);
        e.cgl.pop_view_matrix();
        e.cgl.pop_p_matrix();
        e.cgl.pop_view_matrix();
    }
}

// Ops.Gl.Textures.SwitchTextures_v2 --------------------------------------------------------------
// The default texture is the empty (transparent) texture; the opaque temp texture used when
// "Default Texture Transparent" is off is not ported and falls back to the empty texture too.

struct SwitchTexturesV2 {
    num: PortId,
    next: PortId,
    out: PortId,
    textures: Vec<PortId>,
    last_index: i64,
}

pub fn switch_textures_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exec");
    let num = b.in_float("num", 0.0);
    b.in_bool("Default Texture Transparent", true);
    let next = b.out_trigger("Next");
    let out = b.out_texture("texture");
    let textures = (0..16).map(|i| b.in_texture(&format!("texture{i}"))).collect();
    Box::new(SwitchTexturesV2 { num, next, out, textures, last_index: -1 })
}

impl SwitchTexturesV2 {
    fn update(&mut self, e: &mut Engine, force: bool) {
        let n = e.num(self.num);
        let mut index = if n.is_finite() { n.trunc() as i64 } else { 0 };
        if !force && index == self.last_index {
            return;
        }
        if index < 0 || index > self.textures.len() as i64 - 1 {
            index = 0;
        }
        let tex = e.texture(self.textures[index as usize]).unwrap_or_else(|| e.cgl.empty_texture());
        e.set_texture(self.out, Some(tex));
        self.last_index = index;
    }
}

impl Op for SwitchTexturesV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        // texture ports and "Default Texture Transparent" force an update; num only acts on exec
        if p != self.num {
            self.update(e, true);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e, false);
        e.trigger(self.next);
    }
}
