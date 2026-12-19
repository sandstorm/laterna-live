//! =============================================================================================
//! Ops.Gl.Phong.SpotLight_v5

use crate::cgl::Light;
use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm::DEG2RAD;
use super::cgl_light::{cgl_light, f3, or, transform_mat4, with_light};

struct SpotLightV5 {
    cast_light: PortId,
    intensity: PortId,
    radius: PortId,
    pos: [PortId; 3],
    point_at: [PortId; 3],
    color: [PortId; 3],
    specular: [PortId; 3],
    cone: [PortId; 3], // angle, inner angle, spot exponent
    falloff: PortId,
    update_ports: Vec<PortId>,
    next: PortId,
    world: [PortId; 3],
    light: Light,
    update_light: bool,
}

pub fn spot_light_v5(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger In");
    let cast_light = b.in_bool("Cast Light", true);
    let intensity = b.in_float("Intensity", 2.0);
    let radius = b.in_float("Radius", 10.0);
    let pos = [b.in_float("X", 1.0), b.in_float("Y", 3.0), b.in_float("Z", 1.0)];
    let point_at = [b.in_float("Point At X", 0.0), b.in_float("Point At Y", 0.0), b.in_float("Point At Z", 0.0)];
    let color = [b.in_float("R", 1.0), b.in_float("G", 1.0), b.in_float("B", 1.0)];
    let specular = [b.in_float("Specular R", 1.0), b.in_float("Specular G", 1.0), b.in_float("Specular B", 1.0)];
    let cone = [b.in_float("Cone Angle", 120.0), b.in_float("Inner Cone Angle", 60.0), b.in_float("Spot Exponent", 0.97)];
    let falloff = b.in_float("Falloff", 0.00001);
    let cast_shadow = b.in_bool("Cast Shadow", false);
    b.in_bool("Rendering Active", true);
    let map_size = b.in_string("Map Size", "512");
    b.hide(map_size);
    let strength = b.in_float("Shadow Strength", 0.99);
    let near = b.in_float("Near", 0.1);
    let far = b.in_float("Far", 30.0);
    for p in [near, far] {
        b.hide(p);
    }
    for (n, v) in [("Bias", 0.0001), ("Polygon Offset", 0.0), ("Normal Offset", 0.0), ("Blur Amount", 0.0)] {
        let p = b.in_float(n, v);
        b.hide(p);
    }
    let adv = b.in_bool("Enable Advanced", false);
    for (n, v) in [("MSAA", "none"), ("Texture Filter", "Linear"), ("Anisotropic", "0")] {
        let p = b.in_string(n, v);
        b.hide(p);
    }
    b.hide(adv);
    let next = b.out_trigger("Trigger Out");
    b.out_texture("Shadow Map");
    let world = [b.out_number("World Position X"), b.out_number("World Position Y"), b.out_number("World Position Z")];
    let e = &*b.e;
    let mut light = cgl_light("spot", f3(e, color), f3(e, specular), f3(e, pos), or(e.num(intensity), 1.0));
    light.cone_point_at = f3(e, point_at);
    light.radius = or(e.num(radius), 1.0);
    light.falloff = or(e.num(falloff), 1.0);
    light.cos_cone_angle_inner = Some(or((DEG2RAD * e.num(cone[1])).cos(), 0.0));
    light.cos_cone_angle = or((DEG2RAD * e.num(cone[0])).cos(), 0.0);
    light.spot_exponent = or(e.num(cone[2]), 1.0);
    light.cast_light = Some(e.bool(cast_light));
    // The colour, position and point-at ports get `onChange = undefined` in cables (a chained
    // assignment that ends in an unset handler): only these set updateLight, which never resets.
    let update_ports = vec![cast_light, intensity, radius, falloff, cone[0], cone[1], cone[2], strength, near, far, cast_shadow];
    Box::new(SpotLightV5 { cast_light, intensity, radius, pos, point_at, color, specular, cone, falloff, update_ports, next, world, light, update_light: false })
}

impl Op for SpotLightV5 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if self.update_ports.contains(&p) {
            self.update_light = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.update_light {
            self.light.color = f3(e, self.color);
            self.light.specular = f3(e, self.specular);
            self.light.intensity = e.num(self.intensity) as f32;
            self.light.cast_light = Some(e.bool(self.cast_light));
            self.light.radius = e.num(self.radius) as f32;
            self.light.falloff = e.num(self.falloff) as f32;
            self.light.cos_cone_angle_inner = Some((DEG2RAD * e.num(self.cone[1])).cos() as f32);
            self.light.cos_cone_angle = (DEG2RAD * e.num(self.cone[0])).cos() as f32;
            self.light.spot_exponent = e.num(self.cone[2]) as f32;
        }
        let p = transform_mat4(self.pos.map(|p| e.num(p)), &e.cgl.m_matrix);
        self.light.position = Some(p);
        self.light.cone_point_at = transform_mat4(self.point_at.map(|p| e.num(p)), &e.cgl.m_matrix);
        for i in 0..3 {
            e.set_num(self.world[i], p[i] as f64);
        }
        with_light(e, &self.light, self.next);
    }
}
