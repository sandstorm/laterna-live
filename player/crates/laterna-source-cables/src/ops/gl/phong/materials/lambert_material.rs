//! =============================================================================================
//! Ops.Gl.Phong.LambertMaterial

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm;

struct LambertMaterial {
    rgba: [PortId; 4],
    double_sided: PortId,
    next: PortId,
    shader: ShaderId,
}

pub fn lambert_material(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("execute");
    let r = b.random();
    let r = b.in_float("diffuse r", r);
    let g = b.random();
    let g = b.in_float("diffuse g", g);
    let bl = b.random();
    let bl = b.in_float("diffuse b", bl);
    let a = b.in_float("diffuse a", 1.0);
    let double_sided = b.in_bool("Double Sided", false);
    let next = b.out_trigger("next");
    let mut s = Shader::new("LambertMaterial", shader!("ops/Ops.Gl.Phong.LambertMaterial/att_lambert.vert"), shader!("ops/Ops.Gl.Phong.LambertMaterial/att_lambert.frag"));
    s.define("NUM_LIGHTS", "1");
    let rgba = [r, g, bl, a];
    s.add_uniform(Stage::Undeclared, "color", UniformValue::F4(rgba.map(|p| b.e.num(p) as f32)));
    b.out_object("Shader");
    // lights[0] (NUM_LIGHTS stays 1 without light ops). updateLights() without a light stack:
    // the default light, set before every render.
    s.add_uniform(Stage::Undeclared, "lights[0].pos", UniformValue::F3([5.0, 5.0, 5.0]));
    s.add_uniform(Stage::Undeclared, "lights[0].color", UniformValue::F3([1.0, 1.0, 1.0]));
    s.add_uniform(Stage::Undeclared, "lights[0].ambient", UniformValue::F3([0.1, 0.1, 0.1]));
    s.add_uniform(Stage::Undeclared, "lights[0].mul", UniformValue::F1(1.0));
    s.add_uniform(Stage::Undeclared, "lights[0].falloff", UniformValue::F1(0.5));
    s.add_uniform(Stage::Undeclared, "lights[0].radius", UniformValue::F1(1000.0));
    let shader = b.e.cgl.add_shader(s);
    Box::new(LambertMaterial { rgba, double_sided, next, shader })
}

impl Op for LambertMaterial {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.double_sided {
            let on = e.bool(p);
            e.cgl.shaders[self.shader].toggle_define("DOUBLE_SIDED", on);
        } else if self.rgba.contains(&p) {
            let c = self.rgba.map(|p| e.num(p) as f32);
            e.cgl.shaders[self.shader].set_uniform("color", UniformValue::F4(c));
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        e.cgl.push_shader(self.shader);
        e.trigger(self.next);
        e.cgl.pop_shader();
    }
}

// =============================================================================================
// Ops.Gl.Phong.LambertMaterial_v2
struct LambertMaterialV2 {
    rgba: [PortId; 4],
    double_sided: PortId,
    diffuse: PortId,
    colorize: PortId,
    next: PortId,
    shader: ShaderId,
    has_diffuse_uniform: bool,
    // --- lights ---
    /// oldCount: lights the shader was built for (-1 after the default light)
    old_count: i64,
    /// defaultUniform != null
    default_uniform: bool,
}

pub fn lambert_material_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Execute");
    let r = b.random();
    let r = b.in_float("Diffuse R", r);
    let g = b.random();
    let g = b.in_float("Diffuse G", g);
    let bl = b.random();
    let bl = b.in_float("Diffuse B", bl);
    let a = b.in_float("Diffuse A", 1.0);
    let double_sided = b.in_bool("Double Sided", false);
    b.hide(double_sided);
    let diffuse = b.in_texture("Diffuse Texture");
    let colorize = b.in_bool("Colorize Texture", false);
    let next = b.out_trigger("next");
    let mut s = Shader::new("LambertMaterial", shader!("ops/Ops.Gl.Phong.LambertMaterial_v2/att_lambert.vert"), shader!("ops/Ops.Gl.Phong.LambertMaterial_v2/att_lambert.frag"));
    s.define("NUM_LIGHTS", "1");
    let rgba = [r, g, bl, a];
    s.add_uniform(Stage::Undeclared, "materialColor", UniformValue::F4(rgba.map(|p| b.e.num(p) as f32)));
    s.gltf_props = [Some("materialColor"), None, None];
    let out_shader = b.out_object("Shader");
    // MAX_LIGHTS: 16 unless the GPU only has 64 fragment uniform vectors
    s.define("MAX_LIGHTS", "16");
    let shader = b.e.cgl.add_shader(s);
    b.e.set_shader(out_shader, shader);
    Box::new(LambertMaterialV2 { rgba, double_sided, diffuse, colorize, next, shader, has_diffuse_uniform: false, old_count: 0, default_uniform: false })
}

impl LambertMaterialV2 {
    /// updateDiffuseTexture
    fn update_diffuse(&mut self, e: &mut Engine) {
        let s = &mut e.cgl.shaders[self.shader];
        if e.ports[self.diffuse].value.truthy() {
            if !s.has_define("HAS_TEXTURE_DIFFUSE") {
                s.define("HAS_TEXTURE_DIFFUSE", "");
                if !self.has_diffuse_uniform {
                    s.add_uniform(Stage::Undeclared, "texDiffuse", UniformValue::Tex(0));
                    self.has_diffuse_uniform = true;
                }
            }
        } else {
            s.remove_uniform("texDiffuse");
            s.toggle_define("HAS_TEXTURE_DIFFUSE", false);
            self.has_diffuse_uniform = false;
        }
    }

    // --- lights ---
    /// updateLights(): the light stack, or DEFAULT_LIGHTSTACK[0] at the camera position without one
    fn update_lights(&mut self, e: &mut Engine) {
        if e.cgl.light_stack.is_empty() {
            self.default_light(e);
            self.old_count = -1;
        } else {
            self.default_uniform = false;
            let stack = e.cgl.light_stack.clone();
            let s = &mut e.cgl.shaders[self.shader];
            // compareLights: uniforms and HAS_<TYPE> defines are only rebuilt when the count changes
            if stack.len() as i64 != self.old_count {
                Self::create_uniforms(s, &stack);
                self.old_count = stack.len() as i64;
                s.define("NUM_LIGHTS", &stack.len().max(1).to_string());
            }
            // setUniforms
            for (i, l) in stack.iter().enumerate() {
                let n = |f: &str| format!("lights[{}].{}", i, f);
                if let Some(p) = l.position {
                    s.set_uniform(&n("position"), UniformValue::F3(p));
                }
                s.set_uniform(&n("color"), UniformValue::F3(l.color));
                // intensity, attenuation (undefined: unused), falloff, radius
                s.set_uniform(&n("lightProperties"), UniformValue::F4([l.intensity, 0.0, l.falloff, l.radius]));
                s.set_uniform(&n("conePointAt"), UniformValue::F3(l.cone_point_at));
                s.set_uniform(&n("spotProperties"), UniformValue::F3([l.cos_cone_angle, l.cos_cone_angle_inner.unwrap_or(0.0), l.spot_exponent]));
                // [Number(castLight) (NaN -> 0 for ambient lights), LIGHT_TYPES[type]]
                s.set_uniform(&n("castLightType"), UniformValue::I2([l.cast_light.map_or(0, |c| c as i32), Self::light_type(l.ty)]));
            }
        }
    }

    fn light_type(ty: &str) -> i32 {
        match ty {
            "ambient" => 0,
            "point" => 1,
            "directional" => 2,
            _ => 3,
        }
    }

    /// createUniforms(lightStack): new uniforms (initial values) for up to MAX_LIGHTS lights
    fn create_uniforms(s: &mut Shader, stack: &[crate::cgl::Light]) {
        let mut has = [false; 4]; // directional, spot, ambient, point
        for (i, l) in stack.iter().enumerate() {
            if i == 16 {
                return; // (returns before the defines are toggled)
            }
            has[["directional", "spot", "ambient", "point"].iter().position(|t| *t == l.ty).unwrap_or(3)] = true;
            Self::new_light_uniforms(s, i);
        }
        for (k, on) in ["DIRECTIONAL", "SPOT", "AMBIENT", "POINT"].iter().zip(has) {
            s.toggle_define(&format!("HAS_{}", k), on);
        }
    }

    fn new_light_uniforms(s: &mut Shader, i: usize) {
        let n = |f: &str| format!("lights[{}].{}", i, f);
        s.set_or_add_uniform(&n("color"), UniformValue::F3([1.0, 1.0, 1.0]));
        s.set_or_add_uniform(&n("position"), UniformValue::F3([0.0, 11.0, 0.0]));
        s.set_or_add_uniform(&n("lightProperties"), UniformValue::F4([1.0, 1.0, 1.0, 1.0]));
        s.set_or_add_uniform(&n("conePointAt"), UniformValue::F3([0.0; 3]));
        s.set_or_add_uniform(&n("spotProperties"), UniformValue::F3([0.0; 3]));
        s.set_or_add_uniform(&n("castLightType"), UniformValue::I2([0, 0]));
    }

    /// updateLights() without a light stack: DEFAULT_LIGHTSTACK[0] at the camera position
    fn default_light(&mut self, e: &mut Engine) {
        let inv = glm::invert(&e.cgl.v_matrix).unwrap_or(glm::identity());
        let s = &mut e.cgl.shaders[self.shader];
        if !self.default_uniform {
            // createDefaultUniform
            Self::new_light_uniforms(s, 0);
            self.default_uniform = true;
        }
        // setDefaultUniform: the default light has no color / cone (setValue(undefined) is ignored)
        s.define("NUM_LIGHTS", "1");
        s.toggle_define("HAS_SPOT", false);
        s.set_uniform("lights[0].position", UniformValue::F3([inv[12], inv[13], inv[14]]));
        // intensity, attenuation, falloff, radius
        s.set_uniform("lights[0].lightProperties", UniformValue::F4([1.0, 0.0, 0.5, 80.0]));
        // castLight, type (point)
        s.set_uniform("lights[0].castLightType", UniformValue::I2([1, 1]));
    }
}

impl Op for LambertMaterialV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.double_sided {
            let on = e.bool(p);
            e.cgl.shaders[self.shader].toggle_define("DOUBLE_SIDED", on);
        } else if p == self.colorize {
            let on = e.bool(p);
            e.cgl.shaders[self.shader].toggle_define("COLORIZE_TEXTURE", on);
        } else if p == self.diffuse {
            self.update_diffuse(e);
        } else if self.rgba.contains(&p) {
            let c = self.rgba.map(|p| e.num(p) as f32);
            e.cgl.shaders[self.shader].set_uniform("materialColor", UniformValue::F4(c));
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        e.cgl.shaders[self.shader].pop_textures();
        self.update_lights(e);
        if let (Some(t), true) = (e.texture(self.diffuse), self.has_diffuse_uniform) {
            e.cgl.shaders[self.shader].push_texture("texDiffuse", t);
        }
        e.cgl.push_shader(self.shader);
        e.trigger(self.next);
        e.cgl.pop_shader();
    }
}
