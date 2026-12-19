//! =============================================================================================
//! Ops.Gl.Phong.PointLight_v5

use crate::cgl::Light;
use crate::engine::{Builder, Engine, Op, PortId};
use super::cgl_light::{cgl_light, f3, or, transform_mat4, with_light};

struct PointLightV5 {
    cast_light: PortId,
    intensity: PortId,
    radius: PortId,
    pos: [PortId; 3],
    color: [PortId; 3],
    specular: [PortId; 3],
    falloff: PortId,
    /// ports whose onChange sets updateLight
    update_ports: Vec<PortId>,
    next: PortId,
    world: [PortId; 3],
    light: Light,
    update_light: bool,
}

pub fn point_light_v5(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger In");
    let cast_light = b.in_bool("Cast Light", true);
    let intensity = b.in_float("Intensity", 2.0);
    let radius = b.in_float("Radius", 15.0);
    let pos = [b.in_float("X", 0.0), b.in_float("Y", 2.0), b.in_float("Z", 0.75)];
    let color = [b.in_float("R", 0.8), b.in_float("G", 0.8), b.in_float("B", 0.8)];
    let specular = [b.in_float("Specular R", 1.0), b.in_float("Specular G", 1.0), b.in_float("Specular B", 1.0)];
    let falloff = b.in_float("Falloff", 0.5);
    let cast_shadow = b.in_bool("Cast Shadow", false);
    b.in_bool("Rendering Active", true);
    b.in_string("Map Size", "512");
    let strength = b.in_float("Shadow Strength", 1.0);
    let near = b.in_float("Near", 0.1);
    let far = b.in_float("Far", 30.0);
    b.in_float("Bias", 0.004);
    b.in_float("Polygon Offset", 0.0);
    let next = b.out_trigger("Trigger Out");
    b.out_object("Cubemap");
    let world = [b.out_number("World Position X"), b.out_number("World Position Y"), b.out_number("World Position Z")];
    let e = &*b.e;
    let mut light = cgl_light("point", f3(e, color), f3(e, specular), f3(e, pos), or(e.num(intensity), 1.0));
    light.radius = or(e.num(radius), 1.0);
    light.falloff = or(e.num(falloff), 1.0);
    light.cast_light = Some(e.bool(cast_light));
    let mut update_ports = vec![cast_light, intensity, radius, falloff, near, far, strength, cast_shadow];
    update_ports.extend(pos.iter().chain(&color).chain(&specular));
    Box::new(PointLightV5 { cast_light, intensity, radius, pos, color, specular, falloff, update_ports, next, world, light, update_light: false })
}

impl Op for PointLightV5 {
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
            self.light.radius = e.num(self.radius) as f32;
            self.light.falloff = e.num(self.falloff) as f32;
            self.light.cast_light = Some(e.bool(self.cast_light));
            self.update_light = false;
        }
        let p = transform_mat4(self.pos.map(|p| e.num(p)), &e.cgl.m_matrix);
        self.light.position = Some(p);
        for i in 0..3 {
            e.set_num(self.world[i], p[i] as f64);
        }
        with_light(e, &self.light, self.next);
    }
}
