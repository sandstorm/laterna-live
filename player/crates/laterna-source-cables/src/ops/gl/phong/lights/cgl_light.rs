use crate::cgl::Light;
use crate::engine::{Engine, PortId};
use crate::glm;

/// vec3.transformMat4
pub(super) fn transform_mat4(v: [f64; 3], m: &glm::Mat4) -> [f32; 3] {
    let m: Vec<f64> = m.iter().map(|&x| x as f64).collect();
    let [x, y, z] = v;
    let mut w = m[3] * x + m[7] * y + m[11] * z + m[15];
    if w == 0.0 {
        w = 1.0;
    }
    [((m[0] * x + m[4] * y + m[8] * z + m[12]) / w) as f32, ((m[1] * x + m[5] * y + m[9] * z + m[13]) / w) as f32, ((m[2] * x + m[6] * y + m[10] * z + m[14]) / w) as f32]
}

pub(super) fn f3(e: &Engine, p: [PortId; 3]) -> [f32; 3] {
    p.map(|p| e.num(p) as f32)
}

/// `new CGL.Light(cgl, config)` with the defaults CGL.Light fills in for missing fields.
pub(super) fn cgl_light(ty: &'static str, color: [f32; 3], specular: [f32; 3], position: [f32; 3], intensity: f32) -> Light {
    Light {
        ty,
        color,
        specular,
        position: Some(position),
        intensity,
        falloff: 1.0,
        radius: 1.0,
        cos_cone_angle: 0.0,
        cos_cone_angle_inner: Some(0.0),
        spot_exponent: 1.0,
        cone_point_at: [0.0; 3],
        cast_light: None,
    }
}

/// `config.x || default`
pub(super) fn or(v: f64, d: f64) -> f32 {
    if v == 0.0 || v.is_nan() {
        d as f32
    } else {
        v as f32
    }
}

/// lightStack.push(light); outTrigger.trigger(); lightStack.pop()
pub(super) fn with_light(e: &mut Engine, light: &Light, next: PortId) {
    e.cgl.light_stack.push(light.clone());
    e.trigger(next);
    e.cgl.light_stack.pop();
}
