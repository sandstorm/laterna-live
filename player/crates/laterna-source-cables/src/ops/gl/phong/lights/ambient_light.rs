//! =============================================================================================
//! Ops.Gl.Phong.AmbientLight_v4

use crate::cgl::Light;
use crate::engine::{Builder, Engine, Op, PortId};
use super::cgl_light::{f3, or, with_light};

struct AmbientLightV4 {
    color: [PortId; 3],
    intensity: PortId,
    next: PortId,
    light: Light,
}

pub fn ambient_light_v4(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger In");
    let color = [b.in_float("R", 1.0), b.in_float("G", 1.0), b.in_float("B", 1.0)];
    let intensity = b.in_float("Intensity", 1.0);
    let next = b.out_trigger("Trigger Out");
    // the op's own Light(): no castLight, no position, coneAngle 0 (cos 1), no cosConeAngleInner
    let e = &*b.e;
    let light = Light {
        ty: "ambient",
        color: f3(e, color),
        specular: [0.0; 3],
        position: None,
        intensity: or(e.num(intensity), 1.0),
        falloff: 1.0,
        radius: 1.0,
        cos_cone_angle: 1.0,
        cos_cone_angle_inner: None,
        spot_exponent: 1.0,
        cone_point_at: [0.0; 3],
        cast_light: None,
    };
    Box::new(AmbientLightV4 { color, intensity, next, light })
}

impl Op for AmbientLightV4 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if let Some(i) = self.color.iter().position(|&c| c == p) {
            self.light.color[i] = e.num(p) as f32;
        } else if p == self.intensity {
            self.light.intensity = e.num(p) as f32;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        with_light(e, &self.light, self.next);
    }
}
