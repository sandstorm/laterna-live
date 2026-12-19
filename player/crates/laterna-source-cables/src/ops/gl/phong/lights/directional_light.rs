//! =============================================================================================
//! Ops.Gl.Phong.DirectionalLight_v5

use crate::cgl::Light;
use crate::engine::{Builder, Engine, Op, PortId};
use super::cgl_light::{cgl_light, f3, or, with_light};

struct DirectionalLightV5 {
    cast_light: PortId,
    intensity: PortId,
    pos: [PortId; 3],
    color: [PortId; 3],
    specular: [PortId; 3],
    update_ports: Vec<PortId>,
    next: PortId,
    light: Light,
    update_light: bool,
}

pub fn directional_light_v5(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger In");
    let cast_light = b.in_bool("Cast Light", true);
    let intensity = b.in_float("Intensity", 1.0);
    let pos = [b.in_float("X", 0.0), b.in_float("Y", 3.0), b.in_float("Z", 5.0)];
    let color = [b.in_float("R", 1.0), b.in_float("G", 1.0), b.in_float("B", 1.0)];
    let specular = [b.in_float("Specular R", 0.2), b.in_float("Specular G", 0.2), b.in_float("Specular B", 0.2)];
    let cast_shadow = b.in_bool("Cast Shadow", false);
    b.in_bool("Rendering Active", true);
    b.in_string("Map Size", "512");
    let strength = b.in_float("Shadow Strength", 1.0);
    let mut hidden = vec![];
    for (n, v) in [("LR-BottomTop", 8.0), ("Near", 0.1), ("Far", 30.0), ("Bias", 0.004), ("Polygon Offset", 0.0), ("Normal Offset", 0.0)] {
        let p = b.in_float(n, v);
        b.hide(p);
        hidden.push(p);
    }
    b.in_float("Blur Amount", 0.0);
    b.in_bool("Enable Advanced", false);
    for (n, v) in [("MSAA", "none"), ("Texture Filter", "Linear"), ("Anisotropic", "0")] {
        let p = b.in_string(n, v);
        b.hide(p);
    }
    let next = b.out_trigger("Trigger Out");
    b.out_texture("Shadow Map");
    let e = &*b.e;
    let mut light = cgl_light("directional", f3(e, color), f3(e, specular), f3(e, pos), or(e.num(intensity), 1.0));
    light.cast_light = Some(e.bool(cast_light));
    // R G B, specular, X Y Z, Bias, Intensity, Cast Light, Shadow Strength, Normal Offset;
    // LR-BottomTop, Near, Far; Cast Shadow
    let mut update_ports = vec![cast_light, intensity, cast_shadow, strength];
    update_ports.extend(pos.iter().chain(&color).chain(&specular).chain(&hidden[..4]).chain(&hidden[5..]));
    Box::new(DirectionalLightV5 { cast_light, intensity, pos, color, specular, update_ports, next, light, update_light: false })
}

impl Op for DirectionalLightV5 {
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
            self.light.position = Some(f3(e, self.pos));
            self.update_light = false;
        }
        with_light(e, &self.light, self.next);
    }
}
