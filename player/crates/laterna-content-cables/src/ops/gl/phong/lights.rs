//! Ops.Gl.Phong.PointLight_v5, DirectionalLight_v5, SpotLight_v5, AmbientLight_v4 and ResetLights.
//!
//! Shadows are not rendered: the "Cast Shadow" ports and their settings exist with the cables
//! defaults, but a light with Cast Shadow on behaves like one with it off (no shadow pass, the
//! "Shadow Map" / "Cubemap" outputs stay empty).

use crate::cgl::Light;
use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm::DEG2RAD;
use crate::glm;
use crate::ops::Registry;

/// vec3.transformMat4
fn transform_mat4(v: [f64; 3], m: &glm::Mat4) -> [f32; 3] {
    let m: Vec<f64> = m.iter().map(|&x| x as f64).collect();
    let [x, y, z] = v;
    let mut w = m[3] * x + m[7] * y + m[11] * z + m[15];
    if w == 0.0 {
        w = 1.0;
    }
    [((m[0] * x + m[4] * y + m[8] * z + m[12]) / w) as f32, ((m[1] * x + m[5] * y + m[9] * z + m[13]) / w) as f32, ((m[2] * x + m[6] * y + m[10] * z + m[14]) / w) as f32]
}

fn f3(e: &Engine, p: [PortId; 3]) -> [f32; 3] {
    p.map(|p| e.num(p) as f32)
}

/// `new CGL.Light(cgl, config)` with the defaults CGL.Light fills in for missing fields.
fn cgl_light(ty: &'static str, color: [f32; 3], specular: [f32; 3], position: [f32; 3], intensity: f32) -> Light {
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
fn or(v: f64, d: f64) -> f32 {
    if v == 0.0 || v.is_nan() {
        d as f32
    } else {
        v as f32
    }
}

/// lightStack.push(light); outTrigger.trigger(); lightStack.pop()
fn with_light(e: &mut Engine, light: &Light, next: PortId) {
    e.cgl.light_stack.push(light.clone());
    e.trigger(next);
    e.cgl.light_stack.pop();
}

// =============================================================================================
// Ops.Gl.Phong.PointLight_v5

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

// =============================================================================================
// Ops.Gl.Phong.DirectionalLight_v5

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

// =============================================================================================
// Ops.Gl.Phong.SpotLight_v5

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

// =============================================================================================
// Ops.Gl.Phong.AmbientLight_v4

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

// =============================================================================================
// Ops.Gl.Phong.ResetLights

struct ResetLights {
    reset: PortId,
    next: PortId,
}

pub fn reset_lights(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger In");
    let reset = b.in_bool("Reset Lights", true);
    let next = b.out_trigger("Trigger Out");
    Box::new(ResetLights { reset, next })
}

impl Op for ResetLights {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.bool(self.reset) {
            let old = std::mem::take(&mut e.cgl.light_stack);
            e.trigger(self.next);
            e.cgl.light_stack = old;
            return;
        }
        e.trigger(self.next);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Phong.AmbientLight_v4", ambient_light_v4);
    r.insert("Ops.Gl.Phong.DirectionalLight_v5", directional_light_v5);
    r.insert("Ops.Gl.Phong.PointLight_v5", point_light_v5);
    r.insert("Ops.Gl.Phong.ResetLights", reset_lights);
    r.insert("Ops.Gl.Phong.SpotLight_v5", spot_light_v5);
}
