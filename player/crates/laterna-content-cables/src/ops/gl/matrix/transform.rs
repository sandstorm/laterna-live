//! Model and view matrix ops: transform, translate, scale, read, reset or multiply the matrices around their trigger.

use crate::engine::{Builder, Engine, MAX_CELLS, MAX_TRIES, Op, PortId, Value};
use crate::glm::{DEG2RAD, Mat4};
use crate::ops::Registry;
use crate::ops::func::P::*;
use crate::ops::func::{Cx, Ev, func};
use crate::glm;
use std::rc::Rc;

/// vec3.transformMat4 into a Float32Array
pub(crate) fn transform_mat4(v: [f64; 3], m: &Mat4) -> [f64; 3] {
    let m = m.map(|x| x as f64);
    let mut w = m[3] * v[0] + m[7] * v[1] + m[11] * v[2] + m[15];
    if w == 0.0 || w.is_nan() {
        w = 1.0;
    }
    [0, 1, 2].map(|i| ((m[i] * v[0] + m[4 + i] * v[1] + m[8 + i] * v[2] + m[12 + i]) / w) as f32 as f64)
}

/// a matrix from an array port (missing entries are undefined: NaN)
fn mat_of(c: &Cx, i: usize) -> Option<Mat4> {
    match c.v(i) {
        Value::Arr(a) => {
            let mut m = [f32::NAN; 16];
            for (k, v) in a.iter().take(16).enumerate() {
                m[k] = *v as f32;
            }
            Some(m)
        }
        _ => None,
    }
}

fn mat_value(m: &Mat4) -> Value {
    Value::Arr(Rc::new(m.iter().map(|v| *v as f64).collect()))
}

fn identity_value() -> Value {
    mat_value(&glm::identity())
}

pub fn coordinates(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), OT("trigger"), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0)], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let p = transform_mat4([0.0; 3], &c.e.cgl.m_matrix);
            for k in 0..3 {
                c.set(2 + k, p[k]);
            }
            c.trig(1);
        }
    })
}

pub fn translate_view(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), F("x", 0.0), F("y", 0.0), F("z", 0.0), OT("trigger")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let v = [c.n(1) as f32, c.n(2) as f32, c.n(3) as f32];
            c.e.cgl.push_view_matrix();
            let m = glm::translate(&c.e.cgl.v_matrix, v);
            c.e.cgl.set_view(m);
            c.trig(4);
            c.e.cgl.pop_view_matrix();
        }
    })
}

pub fn reset_transform(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("exe"), OT("trigger"), B("Reset Model Transform", true), B("Reset View Transform", true), B("Default View", true)];
    func(b, &ports, false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let (model, view) = (c.b(2), c.b(3));
        if view {
            c.e.cgl.push_view_matrix();
            let mut v = glm::identity();
            if c.b(4) {
                v = glm::translate(&v, [0.0, 0.0, -2.0]);
            }
            c.e.cgl.set_view(v);
        }
        if model {
            c.e.cgl.push_model_matrix();
            c.e.cgl.set_model(glm::identity());
        }
        c.trig(1);
        if view {
            c.e.cgl.pop_view_matrix();
        }
        if model {
            c.e.cgl.pop_model_matrix();
        }
    })
}

pub fn identity(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("exe"), OT("trigger")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            c.e.cgl.push_model_matrix();
            c.e.cgl.set_model(glm::identity());
            c.trig(1);
            c.e.cgl.pop_model_matrix();
        }
    })
}

pub fn identity_view_matrix(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("exe"), OT("trigger")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            c.e.cgl.push_view_matrix();
            c.e.cgl.set_view(glm::identity());
            c.trig(1);
            c.e.cgl.pop_view_matrix();
        }
    })
}

pub fn invert_matrix(b: &mut Builder) -> Box<dyn Op> {
    let mut m = glm::identity();
    func(b, &[A("Matrix"), OA("Result")], false, move |c, ev| {
        if ev.changed(&[0]) {
            let Some(a) = mat_of(c, 0) else { return };
            if let Some(inv) = glm::invert(&a) {
                m = inv; // mat4.invert leaves `out` alone when the determinant is 0
            }
            c.setv(1, Value::None);
            c.setv(1, mat_value(&m));
        }
    })
}

/// GetViewMatrix / GetModelMatrix / GetProjectionMatrix
fn get_matrix(b: &mut Builder, which: u8) -> Box<dyn Op> {
    func(b, &[T("render"), OT("trigger"), OA("matrix")], true, move |c, ev| match ev {
        Ev::Init => c.setv(2, identity_value()),
        Ev::Trigger(0) => {
            let m = match which {
                0 => c.e.cgl.v_matrix,
                1 => c.e.cgl.m_matrix,
                _ => c.e.cgl.p_matrix,
            };
            if which == 2 {
                c.setv(2, Value::None);
            }
            c.setv(2, mat_value(&m));
            c.trig(1);
        }
        _ => {}
    })
}

pub fn get_view_matrix(b: &mut Builder) -> Box<dyn Op> {
    get_matrix(b, 0)
}

pub fn get_model_matrix(b: &mut Builder) -> Box<dyn Op> {
    get_matrix(b, 1)
}

pub fn get_projection_matrix(b: &mut Builder) -> Box<dyn Op> {
    get_matrix(b, 2)
}

pub fn transform_mul(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), F("mul", 0.0), OT("trigger")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let p = transform_mat4([0.0; 3], &c.e.cgl.m_matrix);
            let mul = c.n(1);
            c.e.cgl.push_model_matrix();
            let m = glm::translate(&c.e.cgl.m_matrix, p.map(|x| (x * mul) as f32));
            c.e.cgl.set_model(m);
            c.trig(2);
            c.e.cgl.pop_model_matrix();
        }
    })
}

pub fn multiply_model_matrix(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), B("Identity", false), OT("trigger"), A("matrix")], true, |c, ev| match ev {
        Ev::Init => c.setv(3, identity_value()),
        Ev::Trigger(0) => {
            c.e.cgl.push_model_matrix();
            if c.b(1) {
                c.e.cgl.set_model(glm::identity());
            }
            if let Some(m) = mat_of(c, 3) {
                c.e.cgl.transform_model(&m);
            }
            c.trig(2);
            c.e.cgl.pop_model_matrix();
        }
        _ => {}
    })
}

pub fn multiply_view_matrix(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), A("matrix"), B("Identity", false), OT("trigger")], true, |c, ev| match ev {
        Ev::Init => c.setv(1, identity_value()),
        Ev::Trigger(0) => {
            c.e.cgl.push_view_matrix();
            if let Some(m) = mat_of(c, 1) {
                let v = if c.b(2) { glm::identity() } else { c.e.cgl.v_matrix };
                c.e.cgl.set_view(glm::multiply(&v, &m));
            }
            c.trig(3);
            c.e.cgl.pop_view_matrix();
        }
        _ => {}
    })
}

pub fn camera_position(b: &mut Builder) -> Box<dyn Op> {
    let mut inv = glm::identity();
    func(b, &[T("render"), OT("trigger"), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0)], false, move |c, ev| {
        if ev == Ev::Trigger(0) {
            if let Some(m) = glm::invert(&c.e.cgl.v_matrix) {
                inv = m;
            }
            for k in 0..3 {
                c.set(2 + k, inv[12 + k] as f64);
            }
            c.trig(1);
        }
    })
}

pub fn get_matrix_translation(b: &mut Builder) -> Box<dyn Op> {
    let mut inv = glm::identity();
    func(b, &[T("render"), A("Matrix"), OT("trigger"), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0)], false, move |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let Some(m) = mat_of(c, 1) else { return };
        if let Some(i) = glm::invert(&m) {
            inv = i;
        }
        let p = transform_mat4([0.0; 3], &inv);
        for k in 0..3 {
            c.set(3 + k, p[k]);
        }
        c.trig(2);
    })
}

/// reads the model matrix, not the input (as in cables); the input only has to be set
pub fn get_matrix_scaling(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), A("Matrix"), OT("trigger"), ON("Scaling", 0.0)], false, |c, ev| {
        if ev != Ev::Trigger(0) || !c.v(1).truthy() {
            return;
        }
        let m = c.e.cgl.m_matrix.map(|x| x as f64);
        c.set(3, m[8].hypot(m[9]).hypot(m[10]));
        c.trig(2);
    })
}

pub fn shear(b: &mut Builder) -> Box<dyn Op> {
    let mut m = glm::identity();
    func(b, &[T("render"), F("shearX", 0.5), F("shearY", 0.0), OT("trigger")], false, move |c, ev| match ev {
        Ev::Change(1 | 2) => {
            m = glm::identity();
            m[1] = c.n(1).tan() as f32;
            m[4] = c.n(2).tan() as f32;
        }
        Ev::Trigger(0) => {
            c.e.cgl.push_model_matrix();
            c.e.cgl.transform_model(&m);
            c.trig(3);
            c.e.cgl.pop_model_matrix();
        }
        _ => {}
    })
}

pub fn scale_xyz_view_matrix(b: &mut Builder) -> Box<dyn Op> {
    let mut m = glm::identity();
    func(b, &[T("render"), F("x", 1.0), F("y", 1.0), F("z", 1.0), OT("trigger")], true, move |c, ev| match ev {
        Ev::Init | Ev::Change(1..=3) => m = glm::scale(&glm::identity(), [c.n(1) as f32, c.n(2) as f32, c.n(3) as f32]),
        Ev::Trigger(0) => {
            c.e.cgl.push_view_matrix();
            let v = glm::multiply(&c.e.cgl.v_matrix, &m);
            c.e.cgl.set_view(v);
            c.trig(4);
            c.e.cgl.pop_view_matrix();
        }
        _ => {}
    })
}

pub fn billboard(b: &mut Builder) -> Box<dyn Op> {
    let (mut mm, mut mv) = (glm::identity(), glm::identity());
    func(b, &[T("Exec"), OT("Next")], false, move |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        if let Some(i) = glm::invert(&c.e.cgl.m_matrix) {
            mm = i;
        }
        if let Some(i) = glm::invert(&c.e.cgl.v_matrix) {
            mv = i;
        }
        mm = glm::multiply(&mm, &mv);
        mm[12] = 0.0;
        mm[13] = 0.0;
        mm[14] = 0.0;
        c.e.cgl.push_model_matrix();
        c.e.cgl.push_view_matrix();
        c.e.cgl.transform_model(&mm);
        c.trig(1);
        c.e.cgl.pop_view_matrix();
        c.e.cgl.pop_model_matrix();
    })
}

pub fn multiply_projection_matrix_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), A("matrix"), B("Identity", false), OT("trigger")], true, |c, ev| match ev {
        Ev::Init => c.setv(1, identity_value()),
        Ev::Trigger(0) => {
            c.e.cgl.push_p_matrix();
            if let Some(m) = mat_of(c, 1) {
                let p = if c.b(2) { glm::identity() } else { c.e.cgl.p_matrix };
                c.e.cgl.set_projection(glm::multiply(&p, &m));
            }
            c.trig(3);
            c.e.cgl.pop_p_matrix();
        }
        _ => {}
    })
}

// Ops.Graphics.Transform -------------------------------------------------------------------------

struct Transform {
    pos: [PortId; 3],
    scale: PortId,
    rot: [PortId; 3],
    trigger: PortId,
    matrix: glm::Mat4,
    dirty: bool,
}

pub fn transform(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(Transform {
        pos: [b.in_float("posX", 0.0), b.in_float("posY", 0.0), b.in_float("posZ", 0.0)],
        scale: b.in_float("scale", 1.0),
        rot: [b.in_float("rotX", 0.0), b.in_float("rotY", 0.0), b.in_float("rotZ", 0.0)],
        trigger: b.out_trigger("trigger"),
        matrix: glm::identity(),
        dirty: true,
    })
}

impl Op for Transform {
    fn changed(&mut self, _e: &mut Engine, _p: PortId) {
        self.dirty = true;
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.dirty {
            let pos = self.pos.map(|p| e.num(p) as f32);
            let mut m = glm::identity();
            if pos != [0.0; 3] {
                m = glm::translate(&m, pos);
            }
            let r = self.rot.map(|p| e.num(p));
            if r[0] != 0.0 { m = glm::rotate_x(&m, r[0] * DEG2RAD); }
            if r[1] != 0.0 { m = glm::rotate_y(&m, r[1] * DEG2RAD); }
            if r[2] != 0.0 { m = glm::rotate_z(&m, r[2] * DEG2RAD); }
            let s = e.num(self.scale) as f32;
            m = glm::scale(&m, [s, s, s]);
            self.matrix = m;
            self.dirty = false;
        }
        e.cgl.push_model_matrix();
        e.cgl.transform_model(&self.matrix);
        e.trigger(self.trigger);
        e.cgl.pop_model_matrix();
    }
}

// Ops.Gl.Matrix.Scale ----------------------------------------------------------------------------

struct Scale {
    s: [PortId; 4],
    trigger: PortId,
}

pub fn scale(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(Scale {
        s: [b.in_float("scale", 1.0), b.in_float("x", 1.0), b.in_float("y", 1.0), b.in_float("z", 1.0)],
        trigger: b.out_trigger("trigger"),
    })
}

impl Op for Scale {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let [s, x, y, z] = self.s.map(|p| e.num(p));
        e.cgl.push_model_matrix();
        e.cgl.scale_model([(s * x) as f32, (s * y) as f32, (s * z) as f32]);
        e.trigger(self.trigger);
        e.cgl.pop_model_matrix();
    }
}

// Ops.Gl.Matrix.Translate ------------------------------------------------------------------------

struct Translate {
    trigger: PortId,
    xyz: [PortId; 3],
}

pub fn translate(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(Translate {
        trigger: b.out_trigger("trigger"),
        xyz: [b.in_float("x", 0.0), b.in_float("y", 0.0), b.in_float("z", 0.0)],
    })
}

impl Op for Translate {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let v = self.xyz.map(|p| e.num(p) as f32);
        e.cgl.push_model_matrix();
        e.cgl.m_matrix = glm::translate(&e.cgl.m_matrix, v);
        e.trigger(self.trigger);
        e.cgl.pop_model_matrix();
    }
}

// Ops.Gl.RandomCluster ---------------------------------------------------------------------------

struct RandomCluster {
    num: PortId,
    seed: PortId,
    round: PortId,
    size: PortId,
    scale: [PortId; 3],
    trigger: PortId,
    idx: PortId,
    rnd: PortId,
    rot: [PortId; 3],
    scroll_x: PortId,
    /// vec3.fromValues: Float32Array
    randoms: Vec<[f32; 3]>,
    orig: Vec<[f32; 3]>,
    rots: Vec<[f32; 3]>,
    floats: Vec<f64>,
}

pub fn random_cluster(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    let num = b.in_float("num", 0.0);
    let mut op = RandomCluster {
        num,
        seed: b.in_float("random seed", 1.5),
        round: b.in_bool("round", false),
        size: b.in_float("size", 10.0),
        scale: [b.in_float("scaleX", 1.0), b.in_float("scaleY", 1.0), b.in_float("scaleZ", 1.0)],
        trigger: b.out_trigger("trigger"),
        idx: b.out_number("index"),
        rnd: b.out_number("rnd"),
        rot: [b.in_float("Rotate X", 1.0), b.in_float("Rotate Y", 1.0), b.in_float("Rotate Z", 1.0)],
        scroll_x: b.in_float("Scroll X", 0.0),
        randoms: vec![],
        orig: vec![],
        rots: vec![],
        floats: vec![],
    };
    // num.set(100) after the onChange handlers are assigned: runs reset()
    b.e.set_num(num, 100.0);
    op.reset(b.e);
    Box::new(op)
}

impl RandomCluster {
    fn random_pos(&self, e: &mut Engine) -> [f32; 3] {
        let size = e.num(self.size);
        let mut v = [0f32; 3];
        for (i, s) in self.scale.iter().enumerate() {
            let s = e.num(*s);
            v[i] = (s * (e.seeded_random() - 0.5) * size) as f32;
        }
        v
    }
    fn reset(&mut self, e: &mut Engine) {
        self.randoms.clear();
        self.rots.clear();
        self.floats.clear();
        self.orig.clear();
        e.random_seed = e.num(self.seed);
        let make_round = e.bool(self.round);
        let size = e.num(self.size);
        let deg2rad = std::f64::consts::PI / 180.0;
        let mut i = 0.0;
        let num = e.limit("RandomCluster", e.num(self.num), MAX_CELLS);
        while i < num {
            let f = e.seeded_random();
            self.floats.push(f);
            let mut v = self.random_pos(e);
            let len = |v: &[f32; 3]| (v.iter().map(|x| (*x as f64) * (*x as f64)).sum::<f64>()).sqrt();
            if make_round && size > 0.0 {
                for _ in 0..MAX_TRIES {
                    if !(len(&v) > size / 2.0) {
                        break;
                    }
                    v = self.random_pos(e);
                }
            }
            self.orig.push(v);
            self.randoms.push(v);
            let mut r = [0f32; 3];
            for (k, p) in self.rot.iter().enumerate() {
                r[k] = (e.seeded_random() * 360.0 * deg2rad * e.num(*p)) as f32;
            }
            self.rots.push(r);
            i += 1.0;
        }
    }
}

impl Op for RandomCluster {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p != self.scroll_x {
            self.reset(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let scroll = e.num(self.scroll_x);
        if scroll != 0.0 {
            let size = e.num(self.size);
            for i in 0..self.orig.len() {
                let x = self.orig[i][0] as f64 + scroll;
                self.randoms[i][0] = ((x as f32 as f64) % size - size / 2.0) as f32;
            }
        }
        for i in 0..self.randoms.len() {
            e.cgl.push_model_matrix();
            e.cgl.m_matrix = glm::translate(&e.cgl.m_matrix, self.randoms[i]);
            let [rx, ry, rz] = self.rots[i];
            if rx != 0.0 {
                e.cgl.m_matrix = glm::rotate_x(&e.cgl.m_matrix, rx as f64);
            }
            if ry != 0.0 {
                e.cgl.m_matrix = glm::rotate_y(&e.cgl.m_matrix, ry as f64);
            }
            if rz != 0.0 {
                e.cgl.m_matrix = glm::rotate_z(&e.cgl.m_matrix, rz as f64);
            }
            e.set_num(self.idx, i as f64);
            e.set_num(self.rnd, self.floats[i]);
            e.trigger(self.trigger);
            e.cgl.pop_model_matrix();
        }
    }
}

// Ops.Graphics.TransformView / Ops.Gl.Matrix.TransformView ----------------------------------------

struct TransformView {
    pos: [PortId; 3],
    scale: PortId,
    rot: [PortId; 3],
    trigger: PortId,
}

pub fn transform_view(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let pos = [b.in_float("posX", 0.0), b.in_float("posY", 0.0), b.in_float("posZ", 0.0)];
    // inFloat("scale") is 0, then scale.set(1.0) in the constructor
    let scale = b.in_float("scale", 1.0);
    let rot = [b.in_float("rotX", 0.0), b.in_float("rotY", 0.0), b.in_float("rotZ", 0.0)];
    Box::new(TransformView { pos, scale, rot, trigger: b.out_trigger("trigger") })
}

impl Op for TransformView {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // The ops' dirty flags never reset (the reset assigns to the handler names), so the
        // matrix is rebuilt on every frame from the current values.
        let pos = self.pos.map(|p| e.num(p));
        let mut m = glm::identity();
        if pos != [0.0; 3] {
            m = glm::translate(&m, pos.map(|x| x as f32));
        }
        let r = self.rot.map(|p| e.num(p));
        if r[0] != 0.0 {
            m = glm::rotate_x(&m, r[0] * DEG2RAD);
        }
        if r[1] != 0.0 {
            m = glm::rotate_y(&m, r[1] * DEG2RAD);
        }
        if r[2] != 0.0 {
            m = glm::rotate_z(&m, r[2] * DEG2RAD);
        }
        let s = e.num(self.scale);
        if s != 0.0 {
            m = glm::scale(&m, [s as f32; 3]);
        }
        e.cgl.push_view_matrix();
        let v = glm::multiply(&e.cgl.v_matrix, &m);
        e.cgl.set_view(v);
        e.trigger(self.trigger);
        e.cgl.pop_view_matrix();
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Identity", identity);
    r.insert("Ops.Gl.IdentityViewMatrix", identity_view_matrix);
    r.insert("Ops.Gl.Matrix.Billboard", billboard);
    r.insert("Ops.Gl.Matrix.CameraPosition", camera_position);
    r.insert("Ops.Gl.Matrix.Coordinates", coordinates);
    r.insert("Ops.Gl.Matrix.GetMatrixScaling", get_matrix_scaling);
    r.insert("Ops.Gl.Matrix.GetMatrixTranslation", get_matrix_translation);
    r.insert("Ops.Gl.Matrix.GetModelMatrix", get_model_matrix);
    r.insert("Ops.Gl.Matrix.GetProjectionMatrix", get_projection_matrix);
    r.insert("Ops.Gl.Matrix.GetViewMatrix", get_view_matrix);
    r.insert("Ops.Gl.Matrix.InvertMatrix", invert_matrix);
    r.insert("Ops.Gl.Matrix.MultiplyModelMatrix", multiply_model_matrix);
    r.insert("Ops.Gl.Matrix.MultiplyProjectionMatrix_v2", multiply_projection_matrix_v2);
    r.insert("Ops.Gl.Matrix.MultiplyViewMatrix", multiply_view_matrix);
    r.insert("Ops.Gl.Matrix.Scale", scale);
    r.insert("Ops.Gl.Matrix.ScaleXYZViewMatrix", scale_xyz_view_matrix);
    r.insert("Ops.Gl.Matrix.Shear", shear);
    r.insert("Ops.Gl.Matrix.Transform", transform);
    r.insert("Ops.Gl.Matrix.TransformMul", transform_mul);
    r.insert("Ops.Gl.Matrix.TransformView", transform_view);
    r.insert("Ops.Gl.Matrix.Translate", translate);
    r.insert("Ops.Gl.Matrix.TranslateView", translate_view);
    r.insert("Ops.Gl.RandomCluster", random_cluster);
    r.insert("Ops.Gl.ResetTransform", reset_transform);
    r.insert("Ops.Graphics.Transform", transform);
    r.insert("Ops.Graphics.TransformView", transform_view);
}
