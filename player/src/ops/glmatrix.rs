//! Small Ops.Gl.* matrix ops on the generic op type (mathx::func): read, reset or multiply the
//! model / view / projection matrices around their trigger.

use std::rc::Rc;

use super::mathx::{func, Cx, Ev, P::*};
use crate::engine::{Builder, Op, Value};
use crate::glm::{self, Mat4};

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

pub fn register(r: &mut std::collections::HashMap<&'static str, crate::engine::Constructor>) {
    let list: &[(&'static str, crate::engine::Constructor)] = &[
        ("Ops.Gl.Matrix.Coordinates", coordinates),
        ("Ops.Gl.Matrix.TranslateView", translate_view),
        ("Ops.Gl.ResetTransform", reset_transform),
        ("Ops.Gl.Identity", identity),
        ("Ops.Gl.IdentityViewMatrix", identity_view_matrix),
        ("Ops.Gl.Matrix.InvertMatrix", invert_matrix),
        ("Ops.Gl.Matrix.GetViewMatrix", get_view_matrix),
        ("Ops.Gl.Matrix.GetModelMatrix", get_model_matrix),
        ("Ops.Gl.Matrix.GetProjectionMatrix", get_projection_matrix),
        ("Ops.Gl.Matrix.TransformMul", transform_mul),
        ("Ops.Gl.Matrix.MultiplyModelMatrix", multiply_model_matrix),
        ("Ops.Gl.Matrix.MultiplyViewMatrix", multiply_view_matrix),
        ("Ops.Gl.Matrix.CameraPosition", camera_position),
        ("Ops.Gl.Matrix.GetMatrixTranslation", get_matrix_translation),
        ("Ops.Gl.Matrix.GetMatrixScaling", get_matrix_scaling),
    ];
    for (n, f) in list {
        r.insert(n, *f);
    }
}

// --- GL state -------------------------------------------------------------------------------------

pub fn face_culling_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), OT("trigger"), S("Discard", "Back Sides"), B("Active", true)], false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let face = match c.s(2).as_str() {
            "Front Sides" => crate::gl::FRONT,
            "All" => crate::gl::FRONT_AND_BACK,
            _ => crate::gl::BACK,
        };
        let on = c.b(3);
        c.e.cgl.push_cull_face(on);
        c.e.cgl.push_cull_face_facing(face);
        c.trig(1);
        c.e.cgl.pop_cull_face();
        c.e.cgl.pop_cull_face_facing();
    })
}

pub fn blend_mode(b: &mut Builder) -> Box<dyn Op> {
    use crate::cgl::*;
    func(b, &[T("Render"), S("Blendmode", "Normal"), B("Premultiplied", false), OT("Next")], false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let mode = match c.s(1).as_str() {
            "Normal" => BLEND_NORMAL,
            "Add" => BLEND_ADD,
            "Subtract" => BLEND_SUB,
            "Multiply" => BLEND_MUL,
            _ => BLEND_NONE,
        };
        let pm = c.b(2);
        c.e.cgl.push_blend_mode(mode, pm);
        c.e.cgl.push_blend(mode != BLEND_NONE);
        c.trig(3);
        c.e.cgl.pop_blend();
        c.e.cgl.pop_blend_mode();
        let gl = &c.e.cgl.gl;
        unsafe {
            (gl.BlendEquationSeparate)(crate::gl::FUNC_ADD, crate::gl::FUNC_ADD);
            (gl.BlendFuncSeparate)(crate::gl::SRC_ALPHA, crate::gl::ONE_MINUS_SRC_ALPHA, crate::gl::ONE, crate::gl::ONE_MINUS_SRC_ALPHA);
        }
    })
}

/// gl[name] for GlBlendFunc's dropdowns (an unknown name is undefined, which WebGL takes as 0: ZERO)
fn blend_factor(name: &str) -> crate::gl::GLenum {
    use crate::gl::*;
    match name {
        "ONE" => ONE,
        "SRC_COLOR" => SRC_COLOR,
        "ONE_MINUS_SRC_COLOR" => ONE_MINUS_SRC_COLOR,
        "SRC_ALPHA" => SRC_ALPHA,
        "ONE_MINUS_SRC_ALPHA" => ONE_MINUS_SRC_ALPHA,
        "DST_ALPHA" => DST_ALPHA,
        "ONE_MINUS_DST_ALPHA" => ONE_MINUS_DST_ALPHA,
        "DST_COLOR" => DST_COLOR,
        "ONE_MINUS_DST_COLOR" => ONE_MINUS_DST_COLOR,
        "SRC_ALPHA_SATURATE" => SRC_ALPHA_SATURATE,
        "CONSTANT_COLOR" => CONSTANT_COLOR,
        "ONE_MINUS_CONSTANT_COLOR" => ONE_MINUS_CONSTANT_COLOR,
        "CONSTANT_ALPHA" => CONSTANT_ALPHA,
        "ONE_MINUS_CONSTANT_ALPHA" => ONE_MINUS_CONSTANT_ALPHA,
        _ => ZERO,
    }
}

pub fn gl_blend_func(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("Exec"), S("Src RGB", "SRC_COLOR"), S("Dst RGB", "ONE_MINUS_SRC_COLOR"), S("Src Alpha", "SRC_ALPHA"), S("Dst Alpha", "DST_ALPHA"), S("Blend Equation", ""), OT("Next")];
    func(b, &ports, false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        use crate::gl::*;
        c.e.cgl.push_blend(true);
        c.e.cgl.push_blend_mode(crate::cgl::BLEND_NORMAL, false);
        let eq = match c.s(5).as_str() {
            "Add" => Some(FUNC_ADD),
            "Sub" => Some(FUNC_SUBTRACT),
            "Reverse Sub" => Some(FUNC_REVERSE_SUBTRACT),
            "Min" => Some(MIN),
            "Max" => Some(MAX),
            _ => None,
        };
        let f = [1, 2, 3, 4].map(|i| blend_factor(&c.s(i)));
        let gl = &c.e.cgl.gl;
        unsafe {
            if let Some(eq) = eq {
                (gl.BlendEquationSeparate)(eq, eq);
            }
            (gl.BlendFuncSeparate)(f[0], f[1], f[2], f[3]);
        }
        c.trig(6);
        c.e.cgl.pop_blend_mode();
        c.e.cgl.pop_blend();
    })
}

pub fn color_mask(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Execute"), B("Red", true), B("Green", true), B("Blue", true), B("Alpha", true), OT("Next")], false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let m = [1, 2, 3, 4].map(|i| c.b(i) as u8);
        unsafe { (c.e.cgl.gl.ColorMask)(m[0], m[1], m[2], m[3]) };
        c.trig(5);
        unsafe { (c.e.cgl.gl.ColorMask)(1, 1, 1, 1) };
    })
}

pub fn viewport_size(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Exec"), OT("Next"), ON("X", 0.0), ON("Y", 0.0), ON("Width", 0.0), ON("Height", 0.0)], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let vp = c.e.cgl.viewport;
            for k in 0..4 {
                c.set(2 + k, vp[k] as f64);
            }
            c.trig(1);
        }
    })
}

pub fn overwrite_viewport_size(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Exec"), OT("next"), F("Width", 1920.0), F("Height", 1080.0)], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let old = c.e.cgl.viewport;
            let (w, h) = (c.n(2) as i32, c.n(3) as i32);
            c.e.cgl.set_viewport([0, 0, w, h]);
            c.trig(1);
            c.e.cgl.set_viewport([0, 0, old[2], old[3]]);
        }
    })
}

/// The canvas is the render size; pixel density 1 (the reference renders at deviceScaleFactor 1).
pub fn canvas_info_v3(b: &mut Builder) -> Box<dyn Op> {
    let ports = [ON("CSS Width", 0.0), ON("CSS Height", 0.0), ON("Pixel Ratio", 0.0), ON("Pixel Width", 0.0), ON("Pixel Height", 0.0), ON("Aspect Ratio", 0.0), ON("Landscape", 0.0), OO("Canvas"), OO("Canvas Parent"), OT("Resized")];
    func(b, &ports, true, |c, ev| {
        if ev == Ev::Init {
            let (w, h) = (c.e.cgl.width as f64, c.e.cgl.height as f64);
            c.set(1, h);
            c.set(0, w);
            c.set(3, w);
            c.set(4, h);
            c.set(2, 1.0);
            c.set(5, w / h);
            c.set(6, if w > h { 1.0 } else { 0.0 });
        }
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

pub fn register_state(r: &mut std::collections::HashMap<&'static str, crate::engine::Constructor>) {
    let list: &[(&'static str, crate::engine::Constructor)] = &[
        ("Ops.Gl.FaceCulling_v2", face_culling_v2),
        ("Ops.Gl.BlendMode", blend_mode),
        ("Ops.Gl.GlBlendFunc", gl_blend_func),
        ("Ops.Gl.ColorMask", color_mask),
        ("Ops.Gl.ViewPortSize", viewport_size),
        ("Ops.Gl.OverwriteViewportSize", overwrite_viewport_size),
        ("Ops.Gl.CanvasInfo_v3", canvas_info_v3),
        ("Ops.Gl.Matrix.Shear", shear),
        ("Ops.Gl.Matrix.ScaleXYZViewMatrix", scale_xyz_view_matrix),
        ("Ops.Gl.Matrix.Billboard", billboard),
        ("Ops.Gl.Matrix.MultiplyProjectionMatrix_v2", multiply_projection_matrix_v2),
    ];
    for (n, f) in list {
        r.insert(n, *f);
    }
}
