//! Lights and the material that reads all of them: Ops.Gl.Phong.PointLight_v5,
//! DirectionalLight_v5, SpotLight_v5, AmbientLight_v4, ResetLights and PhongMaterial_v7.
//!
//! Light ops push their light onto cgl.tempData.lightStack (`Cgl::light_stack`) while their
//! children run; materials read the stack when they are triggered and rebuild their shader when
//! the number of lights changes (LambertMaterial_v2 in materials.rs does the same).
//!
//! Shadows are not rendered: the "Cast Shadow" ports and their settings exist with the cables
//! defaults, but a light with Cast Shadow on behaves like one with it off (no shadow pass, the
//! "Shadow Map" / "Cubemap" outputs stay empty).

use crate::cgl::{Light, Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm;

/// CGL.DEG2RAD
const DEG2RAD: f64 = std::f64::consts::PI / 180.0;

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

// =============================================================================================
// Ops.Gl.Phong.PhongMaterial_v7

const PHONG_VERT: &str = include_str!("../../shaders/ops/Ops.Gl.Phong.PhongMaterial_v7/att_phong.vert");
const PHONG_FRAG: &str = include_str!("../../shaders/ops/Ops.Gl.Phong.PhongMaterial_v7/att_phong.frag");
const SNIPPET_HEAD: &str = include_str!("../../shaders/ops/Ops.Gl.Phong.PhongMaterial_v7/att_snippet_head.frag");

fn phong_snippet(ty: &str) -> &'static str {
    match ty {
        "spot" => include_str!("../../shaders/ops/Ops.Gl.Phong.PhongMaterial_v7/att_snippet_body_spot.frag"),
        "ambient" => include_str!("../../shaders/ops/Ops.Gl.Phong.PhongMaterial_v7/att_snippet_body_ambient.frag"),
        "directional" => include_str!("../../shaders/ops/Ops.Gl.Phong.PhongMaterial_v7/att_snippet_body_directional.frag"),
        _ => include_str!("../../shaders/ops/Ops.Gl.Phong.PhongMaterial_v7/att_snippet_body_point.frag"),
    }
}

/// createFragmentHead (String.replace: first occurrence) / createFragmentBody (global)
fn phong_head(n: usize) -> String {
    SNIPPET_HEAD.replacen("{{LIGHT_INDEX}}", &n.to_string(), 1)
}
fn phong_body(n: usize, ty: &str) -> String {
    phong_snippet(ty).replace("{{LIGHT_INDEX}}", &n.to_string())
}

const LIGHT_KINDS: [&str; 4] = ["directional", "spot", "ambient", "point"];

struct PhongMaterialV7 {
    diffuse: [PortId; 4],
    oren_nayar: PortId,
    material_props: [PortId; 4], // Albedo, Roughness, Shininess, Specular Amount
    fresnel_active: PortId,
    fresnel: [PortId; 4],       // R, G, B, Intensity
    fresnel_we: [PortId; 2],    // Width, Exponent
    emissive_active: PortId,
    emissive: [PortId; 4],      // R, G, B, Color Intensity
    specular_mode: PortId,
    energy: PortId,
    double_sided: PortId,
    falloff_mode: PortId,
    /// diffuse, specular, normal, ao, emissive, emissive mask, alpha, env, luminance mask
    tex: [PortId; 9],
    colorize: PortId,
    repeat_offset: [PortId; 4],
    intensities: [PortId; 4], // Normal, AO, Specular, Emissive
    ao_channel: PortId,
    emissive_mask_intensity: PortId,
    env_intensity: PortId,
    env_blend: PortId,
    lum_mask_intensity: PortId,
    alpha_src: PortId,
    discard: PortId,
    next: PortId,
    shader: ShaderId,
    uniforms: Uniforms,
    update_env_later: bool,
    old_count: i64,
    default_uniform: bool,
    /// PhongMaterial_v6 (gl3): same op, older ambient snippet
    v6: bool,
}

/// which optional uniforms exist (the JS keeps CGL.Uniform objects or null)
#[derive(Default)]
struct Uniforms {
    fresnel: bool,
    emissive_color: bool,
    diffuse: bool,
    specular: bool,
    normal: bool,
    emissive: bool,
    emissive_mask: bool,
    alpha: bool,
    env: bool,
    env_intensity: bool,
    env_width: bool,
    luminance: bool,
}

pub fn phong_material_v7(b: &mut Builder) -> Box<dyn Op> {
    phong_material(b, false)
}

// --- gl3 ---
/// Ops.Gl.Phong.PhongMaterial_v6: identical ports and logic; only the ambient snippet differs.
pub fn phong_material_v6(b: &mut Builder) -> Box<dyn Op> {
    phong_material(b, true)
}

fn phong_material(b: &mut Builder, v6: bool) -> Box<dyn Op> {
    b.in_trigger("Trigger In");
    let r = b.random();
    let r = b.in_float("R", r);
    let g = b.random();
    let g = b.in_float("G", g);
    let bl = b.random();
    let bl = b.in_float("B", bl);
    let diffuse = [r, g, bl, b.in_float("A", 1.0)];
    let oren_nayar = b.in_bool("Enable", false);
    let albedo = b.in_float("Albedo", 0.707);
    let roughness = b.in_float("Roughness", 0.835);
    b.hide(oren_nayar);
    let fresnel_active = b.in_bool("Active", false);
    b.hide(fresnel_active);
    let fresnel_i = b.in_float("Fresnel Intensity", 0.7);
    let fresnel_we = [b.in_float("Fresnel Width", 1.0), b.in_float("Fresnel Exponent", 6.0)];
    let fresnel = [b.in_float("Fresnel R", 1.0), b.in_float("Fresnel G", 1.0), b.in_float("Fresnel B", 1.0), fresnel_i];
    let emissive_active = b.in_bool("Emissive Active", false);
    let emissive_ci = b.in_float("Color Intensity", 0.3);
    let er = b.random();
    let er = b.in_float("Emissive R", er);
    let eg = b.random();
    let eg = b.in_float("Emissive G", eg);
    let eb = b.random();
    let eb = b.in_float("Emissive B", eb);
    let emissive = [er, eg, eb, emissive_ci];
    let shininess = b.in_float("Shininess", 4.0);
    let spec_amount = b.in_float("Specular Amount", 0.5);
    let specular_mode = b.in_string("Specular Model", "Blinn");
    b.hide(specular_mode);
    let energy = b.in_bool("Energy Conservation", false);
    let double_sided = b.in_bool("Double Sided Material", false);
    let falloff_mode = b.in_string("Falloff Mode", "A");
    for p in [energy, double_sided, falloff_mode] {
        b.hide(p);
    }
    let tex = ["Diffuse Texture", "Specular Texture", "Normal Map", "AO Texture", "Emissive Texture", "Emissive Mask", "Opacity Texture", "Environment Map", "Env Map Mask"].map(|n| b.in_texture(n));
    let colorize = b.in_bool("Colorize Texture", false);
    let repeat_offset = [b.in_float("Diffuse Repeat X", 1.0), b.in_float("Diffuse Repeat Y", 1.0), b.in_float("Texture Offset X", 0.0), b.in_float("Texture Offset Y", 0.0)];
    let spec_i = b.in_float("Specular Intensity", 1.0);
    let normal_i = b.in_float("Normal Map Intensity", 0.5);
    let ao_i = b.in_float("AO Intensity", 1.0);
    let ao_channel = b.in_string("AO UV Channel", "1");
    let emissive_i = b.in_float("Emissive Intensity", 1.0);
    let emissive_mask_intensity = b.in_float("Emissive Mask Intensity", 1.0);
    let env_intensity = b.in_float("Env Map Intensity", 1.0);
    let env_blend = b.in_string("Env Map Blend", "Add");
    let lum_mask_intensity = b.in_float("Env Mask Intensity", 1.0);
    b.hide(colorize);
    let alpha_src = b.in_string("Alpha Mask Source", "Luminance");
    let discard = b.in_bool("Discard Transparent Pixels", false);
    b.hide(discard);
    let next = b.out_trigger("Trigger Out");
    b.out_object("Shader");

    // the sources are set on the first trigger (createDefaultShader / createShader)
    let mut s = Shader::new("phongmaterial", PHONG_VERT, PHONG_FRAG);
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG", "MODULE_BASE_COLOR", "MODULE_VERTEX_MODELVIEW"]);
    s.define("FALLOFF_MODE_A", "");
    // aoTextureUniform = new CGL.Uniform(shader, "t", "texAO"): a texture uniform, so HAS_TEXTURES is always on
    s.add_uniform(Stage::Undeclared, "texAO", UniformValue::Tex(0));
    s.define("MAX_LIGHTS", "16");
    s.define("SPECULAR_PHONG", "");
    let material_props = [albedo, roughness, shininess, spec_amount];
    let intensities = [normal_i, ao_i, spec_i, emissive_i];
    let e = &*b.e;
    let v4 = |p: [PortId; 4]| UniformValue::F4(p.map(|p| e.num(p) as f32));
    s.add_uniform(Stage::Undeclared, "inMaterialProperties", v4(material_props));
    s.add_uniform(Stage::Undeclared, "inDiffuseColor", v4(diffuse));
    s.add_uniform(Stage::Undeclared, "inTextureIntensities", v4(intensities));
    s.add_uniform(Stage::Undeclared, "inTextureRepeatOffset", v4(repeat_offset));
    s.gltf_props = [Some("inDiffuseColor"), None, None];
    // materialPropUniforms: diffuseTexture is null when the object is made (the uniform comes later)
    s.mat_props = Some(crate::cgl::MatPropUniforms { diffuse_color: Some("inDiffuseColor"), occlusion_texture: Some("texAO"), ..Default::default() });
    let shader = b.e.cgl.add_shader(s);
    let mut op = PhongMaterialV7 {
        diffuse,
        oren_nayar,
        material_props,
        fresnel_active,
        fresnel,
        fresnel_we,
        emissive_active,
        emissive,
        specular_mode,
        energy,
        double_sided,
        falloff_mode,
        tex,
        colorize,
        repeat_offset,
        intensities,
        ao_channel,
        emissive_mask_intensity,
        env_intensity,
        env_blend,
        lum_mask_intensity,
        alpha_src,
        discard,
        next,
        shader,
        uniforms: Uniforms::default(),
        update_env_later: false,
        old_count: 0,
        default_uniform: false,
        v6,
    };
    // updateDiffuseTexture() .. updateLuminanceMaskTexture()
    for i in [0, 1, 2, 3, 6, 4, 5] {
        op.update_texture(b.e, i);
    }
    op.update_env_texture(b.e);
    op.update_texture(b.e, 8);
    Box::new(op)
}

impl PhongMaterialV7 {
    fn s<'a>(&self, e: &'a mut Engine) -> &'a mut Shader {
        &mut e.cgl.shaders[self.shader]
    }

    /// updateDefines
    fn update_defines(&self, e: &mut Engine) {
        let blend = e.get(self.env_blend).as_str();
        let alpha = e.get(self.alpha_src).as_str();
        let ao = e.get(self.ao_channel).as_str();
        let s = self.s(e);
        s.toggle_define("ENV_BLEND_ADD", blend == "Add");
        s.toggle_define("ENV_BLEND_MUL", blend == "Multiply");
        s.toggle_define("ENV_BLEND_MIX", blend == "Mix");
        s.toggle_define("ALPHA_MASK_ALPHA", alpha == "A" || alpha == "Alpha");
        s.toggle_define("ALPHA_MASK_LUMI", alpha == "Luminance");
        s.toggle_define("ALPHA_MASK_R", alpha == "R");
        s.toggle_define("ALPHA_MASK_G", alpha == "G");
        s.toggle_define("ALPHA_MASK_B", alpha == "B");
        s.toggle_define("AO_CHAN_0", ao == "1");
        s.toggle_define("AO_CHAN_1", ao == "2");
    }

    /// update{Diffuse,Specular,Normal,Ao,Emissive,EmissiveMask,Alpha,LuminanceMask}Texture
    fn update_texture(&mut self, e: &mut Engine, i: usize) {
        let on = e.ports[self.tex[i]].value.truthy();
        let u = &mut self.uniforms;
        let s = &mut e.cgl.shaders[self.shader];
        // (define, uniform, has-uniform flag) of the simple ones
        let simple = |s: &mut Shader, flag: &mut bool, define: &str, uni: &str| {
            if on {
                if !s.has_define(define) {
                    s.define(define, "");
                    if !*flag {
                        s.add_uniform(Stage::Undeclared, uni, UniformValue::Tex(0));
                        *flag = true;
                    }
                }
            } else {
                s.remove_uniform(uni);
                s.toggle_define(define, false);
                *flag = false;
            }
        };
        match i {
            0 => simple(s, &mut u.diffuse, "HAS_TEXTURE_DIFFUSE", "texDiffuse"),
            1 => simple(s, &mut u.specular, "HAS_TEXTURE_SPECULAR", "texSpecular"),
            2 => simple(s, &mut u.normal, "HAS_TEXTURE_NORMAL", "texNormal"),
            3 => s.toggle_define("HAS_TEXTURE_AO", on),
            4 => simple(s, &mut u.emissive, "HAS_TEXTURE_EMISSIVE", "texEmissive"),
            5 => {
                if on {
                    if !s.has_define("HAS_TEXTURE_EMISSIVE_MASK") {
                        s.define("HAS_TEXTURE_EMISSIVE_MASK", "");
                        if !u.emissive_mask {
                            s.add_uniform(Stage::Undeclared, "texMaskEmissive", UniformValue::Tex(0));
                            s.add_uniform(Stage::Undeclared, "inEmissiveMaskIntensity", UniformValue::F1(e.ports[self.emissive_mask_intensity].value.num() as f32));
                            u.emissive_mask = true;
                        }
                    }
                } else {
                    s.remove_uniform("texMaskEmissive");
                    s.remove_uniform("inEmissiveMaskIntensity");
                    s.toggle_define("HAS_TEXTURE_EMISSIVE_MASK", false);
                    u.emissive_mask = false;
                }
            }
            6 => {
                if on {
                    if u.alpha {
                        return;
                    }
                    s.remove_uniform("texAlpha");
                    s.define("HAS_TEXTURE_ALPHA", "");
                    s.add_uniform(Stage::Undeclared, "texAlpha", UniformValue::Tex(0));
                    u.alpha = true;
                } else {
                    s.remove_uniform("texAlpha");
                    s.toggle_define("HAS_TEXTURE_ALPHA", false);
                    u.alpha = false;
                }
                self.update_defines(e);
            }
            8 => {
                if on {
                    if !u.luminance {
                        s.define("HAS_TEXTURE_LUMINANCE_MASK", "");
                        s.add_uniform(Stage::Undeclared, "texLuminance", UniformValue::Tex(0));
                        s.add_uniform(Stage::Undeclared, "inLuminanceMaskIntensity", UniformValue::F1(e.ports[self.lum_mask_intensity].value.num() as f32));
                        u.luminance = true;
                    }
                } else {
                    s.toggle_define("HAS_TEXTURE_LUMINANCE_MASK", false);
                    s.remove_uniform("inLuminanceMaskIntensity");
                    s.remove_uniform("texLuminance");
                    u.luminance = false;
                }
            }
            _ => {}
        }
    }

    /// updateEnvTexture (2D textures only: square = matcap, else equirectangular)
    fn update_env_texture(&mut self, e: &mut Engine) {
        let tex = e.texture(self.tex[7]);
        let on = e.ports[self.tex[7]].value.truthy();
        let intensity = e.num(self.env_intensity) as f32;
        let u = &mut self.uniforms;
        let s = &mut e.cgl.shaders[self.shader];
        s.toggle_define("HAS_TEXTURE_ENV", on);
        if on {
            if !u.env {
                s.add_uniform(Stage::Undeclared, "texEnv", UniformValue::Tex(0));
                u.env = true;
            }
            s.toggle_define("TEX_FORMAT_CUBEMAP", false);
            let (w, h) = tex.as_ref().map(|t| (t.width, t.height)).unwrap_or((0, 0));
            s.toggle_define("TEX_FORMAT_EQUIRECT", w != h);
            s.toggle_define("ENVMAP_MATCAP", w == h);
            if !u.env_intensity {
                s.add_uniform(Stage::Undeclared, "inEnvMapIntensity", UniformValue::F1(intensity));
                u.env_intensity = true;
            }
            if !u.env_width {
                s.add_uniform(Stage::Undeclared, "inEnvMapWidth", UniformValue::F1(w as f32));
                u.env_width = true;
            }
        } else {
            s.remove_uniform("inEnvMapIntensity");
            s.remove_uniform("inEnvMapWidth");
            s.remove_uniform("texEnv");
            s.toggle_define("HAS_TEXTURE_ENV", false);
            s.toggle_define("ENVMAP_MATCAP", false);
            u.env = false;
            u.env_intensity = false;
            // (inEnvMapWidthUni is not reset in cables)
        }
        self.update_env_later = false;
    }

    /// the uniforms bound to ports (`new CGL.Uniform(shader, type, name, port...)`)
    fn sync_port_uniforms(&self, e: &mut Engine) {
        let v4 = |p: [PortId; 4]| UniformValue::F4(p.map(|p| e.num(p) as f32));
        let vals = [
            ("inMaterialProperties", v4(self.material_props)),
            ("inDiffuseColor", v4(self.diffuse)),
            ("inTextureIntensities", v4(self.intensities)),
            ("inTextureRepeatOffset", v4(self.repeat_offset)),
            ("inFresnel", v4(self.fresnel)),
            ("inFresnelWidthExponent", UniformValue::F2(self.fresnel_we.map(|p| e.num(p) as f32))),
            ("inEmissiveColor", v4(self.emissive)),
            ("inEmissiveMaskIntensity", UniformValue::F1(e.num(self.emissive_mask_intensity) as f32)),
            ("inEnvMapIntensity", UniformValue::F1(e.num(self.env_intensity) as f32)),
            ("inLuminanceMaskIntensity", UniformValue::F1(e.num(self.lum_mask_intensity) as f32)),
        ];
        let s = self.s(e);
        for (n, v) in vals {
            s.set_uniform(n, v);
        }
    }

    /// createShader(lightStack): one head/body snippet per light, HAS_<TYPE> defines
    fn create_shader(&self, e: &mut Engine, types: &[&'static str]) {
        let mut head = String::new();
        let mut body = String::new();
        for (i, ty) in types.iter().enumerate() {
            head += &phong_head(i);
            if self.v6 && *ty == "ambient" {
                // --- gl3 --- v6: the ambient light is not multiplied by baseColor
                body += &include_str!("../../shaders/ops/Ops.Gl.Phong.PhongMaterial_v6/att_snippet_body_ambient.frag").replace("{{LIGHT_INDEX}}", &i.to_string());
            } else {
                body += &phong_body(i, ty);
            }
        }
        let frag = PHONG_FRAG.replace("{{PHONG_FRAGMENT_HEAD}}", &head).replace("{{PHONG_FRAGMENT_BODY}}", &body);
        let s = self.s(e);
        s.set_source(PHONG_VERT, &frag);
        for k in LIGHT_KINDS {
            s.toggle_define(&format!("HAS_{}", k.to_uppercase()), types.contains(&k));
        }
    }

    /// createDefaultShader: one point light
    fn create_default_shader(&self, e: &mut Engine) {
        let frag = PHONG_FRAG.replace("{{PHONG_FRAGMENT_HEAD}}", &phong_head(0)).replace("{{PHONG_FRAGMENT_BODY}}", &phong_body(0, "point"));
        let s = self.s(e);
        s.set_source(PHONG_VERT, &frag);
        s.define("HAS_POINT", "");
        for d in ["HAS_SPOT", "HAS_DIRECTIONAL", "HAS_AMBIENT"] {
            s.toggle_define(d, false);
        }
    }

    /// createUniforms / createDefaultUniform: new uniforms with their initial values
    fn create_uniforms(s: &mut Shader, count: usize) {
        for i in 0..count {
            let n = |f: &str| format!("phongLight{}.{}", i, f);
            s.set_or_add_uniform(&n("color"), UniformValue::F3([1.0; 3]));
            s.set_or_add_uniform(&n("position"), UniformValue::F3([0.0, 11.0, 0.0]));
            s.set_or_add_uniform(&n("specular"), UniformValue::F3([1.0; 3]));
            s.set_or_add_uniform(&n("lightProperties"), UniformValue::F4([1.0; 4]));
            s.set_or_add_uniform(&n("conePointAt"), UniformValue::F3([0.0; 3]));
            s.set_or_add_uniform(&n("spotProperties"), UniformValue::F3([0.0; 3]));
            s.set_or_add_uniform(&n("castLight"), UniformValue::I1(1));
        }
    }

    /// setUniforms(lightStack)
    fn set_uniforms(s: &mut Shader, stack: &[Light]) {
        for (i, l) in stack.iter().enumerate() {
            let n = |f: &str| format!("phongLight{}.{}", i, f);
            if let Some(p) = l.position {
                s.set_uniform(&n("position"), UniformValue::F3(p));
            }
            s.set_uniform(&n("color"), UniformValue::F3(l.color));
            s.set_uniform(&n("specular"), UniformValue::F3(l.specular));
            // intensity, attenuation (undefined on CGL.Light: unused), falloff, radius
            s.set_uniform(&n("lightProperties"), UniformValue::F4([l.intensity, 0.0, l.falloff, l.radius]));
            s.set_uniform(&n("conePointAt"), UniformValue::F3(l.cone_point_at));
            s.set_uniform(&n("spotProperties"), UniformValue::F3([l.cos_cone_angle, l.cos_cone_angle_inner.unwrap_or(0.0), l.spot_exponent]));
            // uniform1i(true) = 1; undefined (ambient) = 0
            s.set_uniform(&n("castLight"), UniformValue::I1(l.cast_light.map_or(0, |c| c as i32)));
        }
    }

    /// updateLights
    fn update_lights(&mut self, e: &mut Engine) {
        if e.cgl.light_stack.is_empty() {
            if !self.default_uniform {
                self.create_default_shader(e);
                Self::create_uniforms(self.s(e), 1);
                self.default_uniform = true;
            }
            let inv = glm::invert(&e.cgl.v_matrix).unwrap_or(glm::identity());
            // setDefaultUniform(DEFAULT_LIGHTSTACK[0]) at the camera position
            let s = self.s(e);
            s.set_uniform("phongLight0.position", UniformValue::F3([inv[12], inv[13], inv[14]]));
            s.set_uniform("phongLight0.color", UniformValue::F3([1.0; 3]));
            s.set_uniform("phongLight0.specular", UniformValue::F3([1.0; 3]));
            s.set_uniform("phongLight0.lightProperties", UniformValue::F4([1.0, 0.0, 0.5, 80.0]));
            // conePointAt undefined: ignored; spotProperties all undefined (NaN): unused by a point light
            self.old_count = -1;
        } else {
            self.default_uniform = false;
            let stack = e.cgl.light_stack.clone();
            if stack.len() as i64 != self.old_count {
                let types: Vec<&'static str> = stack.iter().map(|l| l.ty).collect();
                self.create_shader(e, &types);
                Self::create_uniforms(self.s(e), stack.len());
                self.old_count = stack.len() as i64;
            }
            Self::set_uniforms(self.s(e), &stack);
        }
    }
}

impl Op for PhongMaterialV7 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.oren_nayar {
            // toggleDefine(name, port): the port object is truthy, so any change turns it on
            self.s(e).toggle_define("ENABLE_OREN_NAYAR_DIFFUSE", true);
        } else if p == self.fresnel_active {
            let on = e.bool(p);
            let s = &mut e.cgl.shaders[self.shader];
            s.toggle_define("ENABLE_FRESNEL", true);
            if on {
                if !self.uniforms.fresnel {
                    s.add_uniform(Stage::Undeclared, "inFresnel", UniformValue::F4([0.0; 4]));
                    s.add_uniform(Stage::Undeclared, "inFresnelWidthExponent", UniformValue::F2([0.0; 2]));
                    self.uniforms.fresnel = true;
                }
            } else if self.uniforms.fresnel {
                s.remove_uniform("inFresnel");
                s.remove_uniform("inFresnelWidthExponent");
                self.uniforms.fresnel = false;
            }
        } else if p == self.emissive_active {
            let on = e.bool(p);
            let s = &mut e.cgl.shaders[self.shader];
            s.toggle_define("ADD_EMISSIVE_COLOR", true);
            if on {
                s.set_or_add_uniform("inEmissiveColor", UniformValue::F4([0.0; 4]));
                self.uniforms.emissive_color = true;
            } else {
                s.remove_uniform("inEmissiveColor");
                self.uniforms.emissive_color = false;
            }
        } else if p == self.specular_mode {
            let mode = e.get(p).as_str();
            let def = match mode.as_str() {
                "Phong" => "SPECULAR_PHONG",
                "Blinn" => "SPECULAR_BLINN",
                "Gauss" => "SPECULAR_GAUSS",
                "Schlick" => "SPECULAR_SCHLICK",
                _ => "",
            };
            if !def.is_empty() {
                let s = self.s(e);
                s.define(def, "");
                for d in ["SPECULAR_PHONG", "SPECULAR_BLINN", "SPECULAR_GAUSS", "SPECULAR_SCHLICK"] {
                    if d != def {
                        s.toggle_define(d, false);
                    }
                }
            }
        } else if p == self.energy {
            let on = e.bool(p);
            self.s(e).toggle_define("CONSERVE_ENERGY", on);
        } else if p == self.double_sided {
            let on = e.bool(p);
            self.s(e).toggle_define("DOUBLE_SIDED", on);
        } else if p == self.falloff_mode {
            let mode = e.get(p).as_str();
            let s = self.s(e);
            s.define(&format!("FALLOFF_MODE_{}", mode), "");
            for m in ["A", "B", "C", "D"] {
                if m != mode {
                    s.toggle_define(&format!("FALLOFF_MODE_{}", m), false);
                }
            }
        } else if p == self.colorize {
            let on = e.bool(p);
            self.s(e).toggle_define("COLORIZE_TEXTURE", on);
        } else if p == self.discard {
            let on = e.bool(p);
            self.s(e).toggle_define("DISCARDTRANS", on);
        } else if p == self.ao_channel || p == self.env_blend || p == self.alpha_src {
            self.update_defines(e);
        } else if p == self.tex[7] {
            self.update_env_later = true;
        } else if let Some(i) = self.tex.iter().position(|&t| t == p) {
            self.update_texture(e, i);
        }
        self.sync_port_uniforms(e);
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.update_env_later {
            self.update_env_texture(e);
            self.sync_port_uniforms(e);
        }
        self.s(e).pop_textures();
        // textures in the order cables pushes them; AO uses the always-present texAO uniform
        let names = [
            (0, "texDiffuse", self.uniforms.diffuse),
            (1, "texSpecular", self.uniforms.specular),
            (2, "texNormal", self.uniforms.normal),
            (3, "texAO", true),
            (4, "texEmissive", self.uniforms.emissive),
            (5, "texMaskEmissive", self.uniforms.emissive_mask),
            (6, "texAlpha", self.uniforms.alpha),
            (7, "texEnv", self.uniforms.env),
            (8, "texLuminance", self.uniforms.luminance),
        ];
        for (i, name, has) in names {
            if let (Some(t), true) = (e.texture(self.tex[i]), has) {
                self.s(e).push_texture(name, t);
            }
        }
        self.update_lights(e);
        e.cgl.push_shader(self.shader);
        e.trigger(self.next);
        e.cgl.pop_shader();
    }
}
