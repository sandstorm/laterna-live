//! Materials and their inputs: Ops.Gl.Phong.LambertMaterial (+ _v2, with the light stack),
//! Ops.Gl.Shader.MatCapMaterial (old name MatCapMaterialNew, + _v3), Ops.Gl.Shader.WireframeMaterial,
//! Ops.Gl.Textures.ColorTexture, Ops.Gl.Textures.NoiseTexture and the shader module
//! Ops.Gl.ShaderEffects.VertexDisplacementMap_v5.
//!
//! Uniforms that cables binds to ports (`new CGL.Uniform(shader, "f", "x", port)`) follow the
//! port's change event, so they are updated in `changed`, not read when triggered.

use super::framebuffer::Framebuffer2;
use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, OpId, PortId};
use crate::gl;
use crate::glm;
use crate::shadermod::{ModuleDef, ShaderModifier};
use crate::texture::{Filter, PixelFormat, Texture, Wrap};
use std::ffi::c_void;
use std::rc::Rc;

/// Writing a JavaScript number into a Uint8Array (ToUint8: truncate, modulo 256).
fn to_u8(x: f64) -> u8 {
    if !x.is_finite() {
        return 0;
    }
    (x.trunc().rem_euclid(256.0)) as u8
}

/// texture.initFromData with flip on (the CGL.Texture default): UNPACK_FLIP_Y_WEBGL reverses rows.
fn flip_rows<T: Copy>(data: &[T], row: usize) -> Vec<T> {
    data.chunks(row).rev().flatten().copied().collect()
}

/// The default matcap of MatCapMaterial / _v3: 16x16 grey ramp (CGL.defaultTextureMap).
fn default_matcap(e: &mut Engine, wrap: Wrap) -> Rc<Texture> {
    let mut px = vec![0u8; 256 * 4];
    for x in 0..16 {
        for y in 0..16 {
            let c = (y * 16) as f64 * (1f64).min((x as f64 + y as f64 / 3.0) / 8.0);
            let i = (x + y * 16) * 4;
            px[i] = to_u8(c);
            px[i + 1] = to_u8(c);
            px[i + 2] = to_u8(c);
            px[i + 3] = 255;
        }
    }
    let tex = Texture::new(&e.cgl.gl, 16, 16, Filter::Linear, wrap, PixelFormat::Rgba8, Some(&flip_rows(&px, 16 * 4)));
    e.cgl.state.vao = 0;
    tex
}

fn f1(e: &Engine, p: PortId) -> UniformValue {
    UniformValue::F1(e.num(p) as f32)
}

// =============================================================================================
// Ops.Gl.Phong.LambertMaterial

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
    let mut s = Shader::new("LambertMaterial", include_str!("../../shaders/ops/Ops.Gl.Phong.LambertMaterial/att_lambert.vert"), include_str!("../../shaders/ops/Ops.Gl.Phong.LambertMaterial/att_lambert.frag"));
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
    let mut s = Shader::new("LambertMaterial", include_str!("../../shaders/ops/Ops.Gl.Phong.LambertMaterial_v2/att_lambert.vert"), include_str!("../../shaders/ops/Ops.Gl.Phong.LambertMaterial_v2/att_lambert.frag"));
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

// =============================================================================================
// Ops.Gl.Shader.MatCapMaterial (saved as Ops.Gl.Shader.MatCapMaterialNew by older patches)

/// (port, uniform name, define, uniform value at creation) of the optional texture maps
type TexMap = (PortId, &'static str, &'static str, i32);

struct MatCapMaterial {
    matcap: PortId,
    maps: [TexMap; 3], // Diffuse, Normal, AO
    spec: [PortId; 2], // Specular, Specular MatCap
    opacity_tex: PortId,
    rgb_op: [PortId; 4],
    ao: PortId,
    repeat: [PortId; 2],
    offset: [PortId; 2],
    calc_tangents: PortId,
    project: PortId,
    ss_normals: PortId,
    alpha_src: PortId,
    tc_alpha: PortId,
    discard: PortId,
    next: PortId,
    shader: ShaderId,
    has_matcap_uniform: bool,
    map_uniforms: [bool; 3],
    spec_uniforms: bool,
    opacity_uniform: bool,
    default_tex: Option<Rc<Texture>>,
}

pub fn matcap_material(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let matcap = b.in_texture("MatCap");
    let diffuse = b.in_texture("Diffuse");
    let normal = b.in_texture("Normal");
    let spec = b.in_texture("Specular");
    let spec_matcap = b.in_texture("Specular MatCap");
    let ao_tex = b.in_texture("AO Texture");
    let opacity_tex = b.in_texture("Opacity Texture");
    let rgb_op = [b.in_float("r", 1.0), b.in_float("g", 1.0), b.in_float("b", 1.0), b.in_float("Opacity", 1.0)];
    let ao = b.in_float("AO Intensity", 1.0);
    let repeat = [b.in_float("Repeat X", 1.0), b.in_float("Repeat Y", 1.0)];
    let offset = [b.in_float("Offset X", 0.0), b.in_float("Offset Y", 0.0)];
    let calc_tangents = b.in_bool("calc normal tangents", true);
    let project = b.in_string("projectCoords", "no");
    let ss_normals = b.in_bool("Screen Space Normals", false);
    let next = b.out_trigger("trigger");
    b.out_object("Shader");
    let alpha_src = b.in_string("Alpha Mask Source", "Luminance");
    let tc_alpha = b.in_bool("Opacity TexCoords Transform", false);
    let discard = b.in_bool("Discard Transparent Pixels", false);

    let mut s = Shader::new("MatCapMaterialNew", include_str!("../../shaders/ops/Ops.Gl.Shader.MatCapMaterial/att_matcap.vert"), include_str!("../../shaders/ops/Ops.Gl.Shader.MatCapMaterial/att_matcap.frag"));
    s.add_uniform(Stage::Undeclared, "opacity", UniformValue::F1(1.0));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.add_uniform(Stage::Undeclared, "texOffset", UniformValue::F2([0.0, 0.0]));
    s.add_uniform(Stage::Undeclared, "texRepeat", UniformValue::F2([1.0, 1.0]));
    s.add_uniform(Stage::Undeclared, "aoIntensity", UniformValue::F1(1.0));
    s.add_uniform(Stage::Undeclared, "b", UniformValue::F1(1.0));
    s.add_uniform(Stage::Undeclared, "g", UniformValue::F1(1.0));
    s.add_uniform(Stage::Undeclared, "r", UniformValue::F1(1.0));
    s.define("CALC_TANGENT", ""); // updateDefines()
    let shader = b.e.cgl.add_shader(s);
    let mut op = MatCapMaterial {
        matcap,
        maps: [(diffuse, "texDiffuse", "HAS_DIFFUSE_TEXTURE", 1), (normal, "texNormal", "HAS_NORMAL_TEXTURE", 2), (ao_tex, "texAo", "HAS_AO_TEXTURE", 5)],
        spec: [spec, spec_matcap],
        opacity_tex,
        rgb_op,
        ao,
        repeat,
        offset,
        calc_tangents,
        project,
        ss_normals,
        alpha_src,
        tc_alpha,
        discard,
        next,
        shader,
        has_matcap_uniform: false,
        map_uniforms: [false; 3],
        spec_uniforms: false,
        opacity_uniform: false,
        default_tex: None,
    };
    op.update_matcap(b.e);
    Box::new(op)
}

impl MatCapMaterial {
    fn update_matcap(&mut self, e: &mut Engine) {
        if e.ports[self.matcap].value.truthy() {
            if self.has_matcap_uniform {
                return;
            }
        } else {
            // CGL.defaultTextureMap: linear, clamp to edge (initFromData defaults)
            if self.default_tex.is_none() {
                self.default_tex = Some(default_matcap(e, Wrap::ClampToEdge));
            }
            // (in cables this set re-enters updateMatcap, which returns: the uniform exists)
            e.set_texture(self.matcap, self.default_tex.clone());
        }
        let s = &mut e.cgl.shaders[self.shader];
        s.remove_uniform("tex");
        s.add_uniform(Stage::Undeclared, "tex", UniformValue::Tex(0));
        self.has_matcap_uniform = true;
    }

    fn update_alpha_mask(&self, e: &mut Engine) {
        let src = e.get(self.alpha_src).as_str();
        let s = &mut e.cgl.shaders[self.shader];
        for (d, v) in [("ALPHA_MASK_ALPHA", "Alpha Channel"), ("ALPHA_MASK_LUMI", "Luminance"), ("ALPHA_MASK_R", "R"), ("ALPHA_MASK_G", "G"), ("ALPHA_MASK_B", "B")] {
            s.toggle_define(d, src == v);
        }
    }
}

impl Op for MatCapMaterial {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        let id = self.shader;
        if p == self.matcap {
            self.update_matcap(e);
        } else if let Some(i) = self.maps.iter().position(|m| m.0 == p) {
            let (port, uni, define, unit) = self.maps[i];
            let s = &mut e.cgl.shaders[id];
            if e.ports[port].value.truthy() {
                if self.map_uniforms[i] {
                    return;
                }
                s.define(define, "");
                s.remove_uniform(uni);
                s.add_uniform(Stage::Undeclared, uni, UniformValue::Tex(unit));
                self.map_uniforms[i] = true;
            } else {
                s.toggle_define(define, false);
                s.remove_uniform(uni);
                self.map_uniforms[i] = false;
            }
        } else if self.spec.contains(&p) {
            let s = &mut e.cgl.shaders[id];
            if e.ports[self.spec[0]].value.truthy() && e.ports[self.spec[1]].value.truthy() {
                if self.spec_uniforms {
                    return;
                }
                s.define("USE_SPECULAR_TEXTURE", "");
                s.remove_uniform("texSpec");
                s.remove_uniform("texSpecMatCap");
                s.add_uniform(Stage::Undeclared, "texSpec", UniformValue::Tex(3));
                s.add_uniform(Stage::Undeclared, "texSpecMatCap", UniformValue::Tex(4));
                self.spec_uniforms = true;
            } else {
                s.toggle_define("USE_SPECULAR_TEXTURE", false);
                s.remove_uniform("texSpec");
                s.remove_uniform("texSpecMatCap");
                self.spec_uniforms = false;
            }
        } else if p == self.opacity_tex {
            let s = &mut e.cgl.shaders[id];
            if e.ports[p].value.truthy() {
                if self.opacity_uniform {
                    return;
                }
                s.remove_uniform("texOpacity");
                s.define("HAS_TEXTURE_OPACITY", "");
                s.add_uniform(Stage::Undeclared, "texOpacity", UniformValue::Tex(6));
                self.opacity_uniform = true;
            } else {
                s.remove_uniform("texOpacity");
                s.toggle_define("HAS_TEXTURE_OPACITY", false);
                self.opacity_uniform = false;
            }
            self.update_alpha_mask(e);
        } else if p == self.alpha_src {
            self.update_alpha_mask(e);
        } else if p == self.discard {
            let on = e.bool(p);
            e.cgl.shaders[id].toggle_define("DISCARDTRANS", on);
        } else if p == self.tc_alpha {
            let on = e.bool(p);
            e.cgl.shaders[id].toggle_define("TRANSFORMALPHATEXCOORDS", on);
        } else if p == self.calc_tangents {
            let on = e.bool(p);
            e.cgl.shaders[id].toggle_define("CALC_TANGENT", on);
        } else if p == self.ss_normals {
            let on = e.bool(p);
            e.cgl.shaders[id].toggle_define("CALC_SSNORMALS", on);
        } else if p == self.project {
            let v = e.get(p).as_str();
            let s = &mut e.cgl.shaders[id];
            s.toggle_define("DO_PROJECT_COORDS_XY", v == "xy");
            s.toggle_define("DO_PROJECT_COORDS_YZ", v == "yz");
            s.toggle_define("DO_PROJECT_COORDS_XZ", v == "xz");
        } else if let Some(i) = self.rgb_op.iter().position(|&x| x == p) {
            let v = f1(e, p);
            e.cgl.shaders[id].set_uniform(["r", "g", "b", "opacity"][i], v);
        } else if p == self.ao {
            let v = f1(e, p);
            e.cgl.shaders[id].set_uniform("aoIntensity", v);
        } else if self.repeat.contains(&p) {
            let v = UniformValue::F2(self.repeat.map(|p| e.num(p) as f32));
            e.cgl.shaders[id].set_uniform("texRepeat", v);
        } else if self.offset.contains(&p) {
            let v = UniformValue::F2(self.offset.map(|p| e.num(p) as f32));
            e.cgl.shaders[id].set_uniform("texOffset", v);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let mut stack: Vec<(&str, Rc<Texture>)> = vec![];
        let tex = |e: &Engine, p: PortId| e.texture(p);
        if let (Some(t), true) = (tex(e, self.matcap), self.has_matcap_uniform) {
            stack.push(("tex", t));
        }
        let [d, n, ao] = self.maps;
        for (i, m) in [d, n].iter().enumerate() {
            if let (Some(t), true) = (tex(e, m.0), self.map_uniforms[i]) {
                stack.push((m.1, t));
            }
        }
        if self.spec_uniforms {
            if let Some(t) = tex(e, self.spec[0]) {
                stack.push(("texSpec", t));
            }
            if let Some(t) = tex(e, self.spec[1]) {
                stack.push(("texSpecMatCap", t));
            }
        }
        if let (Some(t), true) = (tex(e, ao.0), self.map_uniforms[2]) {
            stack.push((ao.1, t));
        }
        if let (Some(t), true) = (tex(e, self.opacity_tex), self.opacity_uniform) {
            stack.push(("texOpacity", t));
        }
        let s = &mut e.cgl.shaders[self.shader];
        s.pop_textures();
        for (u, t) in stack {
            s.push_texture(u, t);
        }
        e.cgl.push_shader(self.shader);
        e.trigger(self.next);
        e.cgl.pop_shader();
    }
}

// =============================================================================================
// Ops.Gl.Shader.MatCapMaterial_v3

struct MatCapMaterialV3 {
    matcap: PortId,
    maps: [(PortId, &'static str, &'static str); 3], // Diffuse, Normal, AO
    spec: [PortId; 2],
    opacity_tex: PortId,
    color: [PortId; 4],
    ao: PortId,
    normal_intensity: PortId,
    repeat: [PortId; 2],
    offset: [PortId; 2],
    double_sided: PortId,
    ss_normals: PortId,
    calc_tangents: PortId,
    tc_alpha: PortId,
    discard: PortId,
    alpha_src: PortId,
    next: PortId,
    shader: ShaderId,
    map_uniforms: [bool; 3],
    normal_intensity_uniform: bool,
    spec_uniforms: bool,
    opacity_uniform: bool,
    default_tex: Option<Rc<Texture>>,
}

pub fn matcap_material_v3(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let matcap = b.in_texture("MatCap");
    let diffuse = b.in_texture("Diffuse");
    let normal = b.in_texture("Normal");
    let spec = b.in_texture("Specular Mask");
    let spec_matcap = b.in_texture("Specular MatCap");
    let ao_tex = b.in_texture("AO Texture");
    let opacity_tex = b.in_texture("Opacity Texture");
    let color = [b.in_float("r", 1.0), b.in_float("g", 1.0), b.in_float("b", 1.0), b.in_float("Opacity", 1.0)];
    let ao = b.in_float("AO Intensity", 1.0);
    let normal_intensity = b.in_float("Normal Map Intensity", 1.0);
    let repeat = [b.in_float("Repeat X", 1.0), b.in_float("Repeat Y", 1.0)];
    let offset = [b.in_float("Offset X", 0.0), b.in_float("Offset Y", 0.0)];
    let double_sided = b.in_bool("Double Sided", false);
    let ss_normals = b.in_bool("Screen Space Normals", false);
    let calc_tangents = b.in_bool("Calc normal tangents", true);
    let tc_alpha = b.in_bool("Opacity TexCoords Transform", false);
    let discard = b.in_bool("Discard Transparent Pixels", false);
    let next = b.out_trigger("Next");
    b.out_object("Shader");
    let alpha_src = b.in_string("Alpha Mask Source", "Luminance");

    let mut s = Shader::new("MatCapMaterialNew3", include_str!("../../shaders/ops/Ops.Gl.Shader.MatCapMaterial_v3/att_matcap.vert"), include_str!("../../shaders/ops/Ops.Gl.Shader.MatCapMaterial_v3/att_matcap.frag"));
    s.add_uniform(Stage::Undeclared, "opacity", UniformValue::F1(1.0));
    s.add_uniform(Stage::Undeclared, "texMatcap", UniformValue::Tex(0));
    s.add_uniform(Stage::Undeclared, "texOffset", UniformValue::F2([0.0, 0.0]));
    s.add_uniform(Stage::Undeclared, "texRepeat", UniformValue::F2([1.0, 1.0]));
    s.add_uniform(Stage::Undeclared, "aoIntensity", UniformValue::F1(1.0));
    s.add_uniform(Stage::Undeclared, "inColor", UniformValue::F4([1.0; 4]));
    s.define("CALC_TANGENT", ""); // updateDefines()
    let shader = b.e.cgl.add_shader(s);
    Box::new(MatCapMaterialV3 {
        matcap,
        maps: [(diffuse, "texDiffuse", "HAS_DIFFUSE_TEXTURE"), (normal, "texNormal", "HAS_NORMAL_TEXTURE"), (ao_tex, "texAo", "HAS_AO_TEXTURE")],
        spec: [spec, spec_matcap],
        opacity_tex,
        color,
        ao,
        normal_intensity,
        repeat,
        offset,
        double_sided,
        ss_normals,
        calc_tangents,
        tc_alpha,
        discard,
        alpha_src,
        next,
        shader,
        map_uniforms: [false; 3],
        normal_intensity_uniform: false,
        spec_uniforms: false,
        opacity_uniform: false,
        default_tex: None,
    })
}

impl MatCapMaterialV3 {
    fn update_alpha_mask(&self, e: &mut Engine) {
        let src = e.get(self.alpha_src).as_str();
        let s = &mut e.cgl.shaders[self.shader];
        for (d, v) in [("ALPHA_MASK_ALPHA", "Alpha Channel"), ("ALPHA_MASK_LUMI", "Luminance"), ("ALPHA_MASK_R", "R"), ("ALPHA_MASK_G", "G"), ("ALPHA_MASK_B", "B")] {
            s.toggle_define(d, src == v);
        }
    }
}

impl Op for MatCapMaterialV3 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        let id = self.shader;
        if p == self.matcap {
            // updateMatcap only creates the default texture (done when rendering)
        } else if let Some(i) = self.maps.iter().position(|m| m.0 == p) {
            let (port, uni, define) = self.maps[i];
            let has = e.ports[port].value.truthy();
            let s = &mut e.cgl.shaders[id];
            if has {
                if self.map_uniforms[i] {
                    return;
                }
                s.define(define, "");
                s.remove_uniform(uni);
                s.add_uniform(Stage::Undeclared, uni, UniformValue::Tex(0));
                if i == 1 && !self.normal_intensity_uniform {
                    s.add_uniform(Stage::Undeclared, "normalMapIntensity", UniformValue::F1(e.ports[self.normal_intensity].value.num() as f32));
                    self.normal_intensity_uniform = true;
                }
                self.map_uniforms[i] = true;
            } else {
                s.toggle_define(define, false);
                s.remove_uniform(uni);
                self.map_uniforms[i] = false;
            }
        } else if self.spec.contains(&p) {
            let s = &mut e.cgl.shaders[id];
            if e.ports[self.spec[0]].value.truthy() && e.ports[self.spec[1]].value.truthy() {
                if self.spec_uniforms {
                    return;
                }
                s.define("USE_SPECULAR_TEXTURE", "");
                s.remove_uniform("texSpec");
                s.remove_uniform("texSpecMatCap");
                s.add_uniform(Stage::Undeclared, "texSpec", UniformValue::Tex(0));
                s.add_uniform(Stage::Undeclared, "texSpecMatCap", UniformValue::Tex(0));
                self.spec_uniforms = true;
            } else {
                s.toggle_define("USE_SPECULAR_TEXTURE", false);
                s.remove_uniform("texSpec");
                s.remove_uniform("texSpecMatCap");
                self.spec_uniforms = false;
            }
        } else if p == self.opacity_tex {
            let s = &mut e.cgl.shaders[id];
            if e.ports[p].value.truthy() {
                if self.opacity_uniform {
                    return;
                }
                s.remove_uniform("texOpacity");
                s.define("HAS_TEXTURE_OPACITY", "");
                s.add_uniform(Stage::Undeclared, "texOpacity", UniformValue::Tex(0));
                self.opacity_uniform = true;
            } else {
                s.remove_uniform("texOpacity");
                s.toggle_define("HAS_TEXTURE_OPACITY", false);
                self.opacity_uniform = false;
            }
            self.update_alpha_mask(e);
        } else if p == self.alpha_src {
            self.update_alpha_mask(e);
        } else if p == self.discard {
            let on = e.bool(p);
            e.cgl.shaders[id].toggle_define("DISCARDTRANS", on);
        } else if p == self.tc_alpha {
            let on = e.bool(p);
            e.cgl.shaders[id].toggle_define("TRANSFORMALPHATEXCOORDS", on);
        } else if p == self.double_sided || p == self.calc_tangents {
            let (ds, ct) = (e.bool(self.double_sided), e.bool(self.calc_tangents));
            let s = &mut e.cgl.shaders[id];
            s.toggle_define("DOUBLE_SIDED", ds);
            s.toggle_define("CALC_TANGENT", ct);
        } else if p == self.ss_normals {
            let on = e.bool(p);
            e.cgl.shaders[id].toggle_define("CALC_SSNORMALS", on);
        } else if self.color.contains(&p) {
            let v = UniformValue::F4(self.color.map(|p| e.num(p) as f32));
            let o = f1(e, self.color[3]);
            let s = &mut e.cgl.shaders[id];
            s.set_uniform("inColor", v);
            s.set_uniform("opacity", o);
        } else if p == self.ao {
            let v = f1(e, p);
            e.cgl.shaders[id].set_uniform("aoIntensity", v);
        } else if p == self.normal_intensity {
            let v = f1(e, p);
            e.cgl.shaders[id].set_uniform("normalMapIntensity", v);
        } else if self.repeat.contains(&p) {
            let v = UniformValue::F2(self.repeat.map(|p| e.num(p) as f32));
            e.cgl.shaders[id].set_uniform("texRepeat", v);
        } else if self.offset.contains(&p) {
            let v = UniformValue::F2(self.offset.map(|p| e.num(p) as f32));
            e.cgl.shaders[id].set_uniform("texOffset", v);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.default_tex.is_none() {
            // cgl.defaultMatcapTex3: linear, repeat
            self.default_tex = Some(default_matcap(e, Wrap::Repeat));
        }
        let mut stack: Vec<(&str, Rc<Texture>)> = vec![];
        let matcap = e.texture(self.matcap).or_else(|| self.default_tex.clone()).unwrap();
        stack.push(("texMatcap", matcap));
        let [d, n, ao] = self.maps;
        for (i, m) in [d, n].iter().enumerate() {
            if let (Some(t), true) = (e.texture(m.0), self.map_uniforms[i]) {
                stack.push((m.1, t));
            }
        }
        if self.spec_uniforms {
            if let Some(t) = e.texture(self.spec[0]) {
                stack.push(("texSpec", t));
            }
            if let Some(t) = e.texture(self.spec[1]) {
                stack.push(("texSpecMatCap", t));
            }
        }
        if let (Some(t), true) = (e.texture(ao.0), self.map_uniforms[2]) {
            stack.push((ao.1, t));
        }
        if let (Some(t), true) = (e.texture(self.opacity_tex), self.opacity_uniform) {
            stack.push(("texOpacity", t));
        }
        let s = &mut e.cgl.shaders[self.shader];
        s.pop_textures();
        for (u, t) in stack {
            s.push_texture(u, t);
        }
        e.cgl.push_shader(self.shader);
        e.trigger(self.next);
        e.cgl.pop_shader();
    }
}

// =============================================================================================
// Ops.Gl.Shader.WireframeMaterial

struct WireframeMaterial {
    trigger: PortId,
    depth: PortId,
    fill: PortId,
    width: PortId,
    opacity: PortId,
    colors: [PortId; 6], // diffuse r g b, Fill R G B
    shader: ShaderId,
}

pub fn wireframe_material(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let trigger = b.out_trigger("trigger");
    let depth = b.in_bool("enable depth testing", true);
    let fill = b.in_bool("fill", true);
    let width = b.in_float("width", 0.25);
    let opacity = b.in_float("opacity", 1.0);
    let mut s = Shader::new("Wireframe Material", include_str!("../../shaders/ops/Ops.Gl.Shader.WireframeMaterial/att_wireframe.vert"), include_str!("../../shaders/ops/Ops.Gl.Shader.WireframeMaterial/att_wireframe.frag"));
    s.add_uniform(Stage::Undeclared, "width", UniformValue::F1(0.25));
    s.add_uniform(Stage::Undeclared, "opacity", UniformValue::F1(1.0));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.wireframe = true;
    s.define("WIREFRAME_FILL", ""); // setDefines() with fill on
    let mut colors = [0; 6];
    for (i, name) in ["diffuse r", "diffuse g", "diffuse b", "Fill R", "Fill G", "Fill B"].iter().enumerate() {
        let v = b.random();
        colors[i] = b.in_float(name, v);
    }
    for (i, u) in ["r", "g", "b", "fr", "fg", "fb"].iter().enumerate() {
        s.add_uniform(Stage::Undeclared, u, UniformValue::F1(b.e.num(colors[i]) as f32));
    }
    let shader = b.e.cgl.add_shader(s);
    Box::new(WireframeMaterial { trigger, depth, fill, width, opacity, colors, shader })
}

impl Op for WireframeMaterial {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        let s = &mut e.cgl.shaders[self.shader];
        if p == self.fill {
            s.toggle_define("WIREFRAME_FILL", e.ports[p].value.truthy());
        } else if p == self.width {
            s.set_uniform("width", UniformValue::F1(e.ports[p].value.num() as f32));
        } else if p == self.opacity {
            s.set_uniform("opacity", UniformValue::F1(e.ports[p].value.num() as f32));
        } else if let Some(i) = self.colors.iter().position(|&c| c == p) {
            s.set_uniform(["r", "g", "b", "fr", "fg", "fb"][i], UniformValue::F1(e.ports[p].value.num() as f32));
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let depth = e.bool(self.depth);
        e.cgl.push_depth_test(depth);
        e.cgl.push_shader(self.shader);
        e.trigger(self.trigger);
        e.cgl.pop_shader();
        e.cgl.pop_depth_test();
    }
}

// =============================================================================================
// Ops.Gl.Shader.WireframeMaterial_v2: vec4 wire/fill colours, AntiAlias, depth write

struct WireframeMaterialV2 {
    trigger: PortId,
    depth: PortId,
    write_depth: PortId,
    fill: PortId,
    /// (uniform, ports)
    uniforms: Vec<(&'static str, Vec<PortId>)>,
    shader: ShaderId,
}

fn ports_uniform(e: &Engine, ports: &[PortId]) -> UniformValue {
    let v: Vec<f32> = ports.iter().map(|p| e.num(*p) as f32).collect();
    if v.len() == 1 { UniformValue::F1(v[0]) } else { UniformValue::F4([v[0], v[1], v[2], v[3]]) }
}

pub fn wireframe_material_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let trigger = b.out_trigger("trigger");
    let depth = b.in_bool("enable depth testing", true);
    let write_depth = b.in_bool("Write to depth buffer", true);
    let w = b.in_float("width", 1.0);
    let aa = b.in_float("AntiAlias", 0.95);
    let wire: Vec<PortId> = ["diffuse r", "diffuse g", "diffuse b", "diffuse A"].iter().map(|n| b.in_float(n, 1.0)).collect();
    let fill = b.in_bool("fill", true);
    let fill_col: Vec<PortId> = [("Fill R", 0.5), ("Fill G", 0.5), ("Fill B", 0.5), ("Fill A", 1.0)].iter().map(|(n, d)| b.in_float(n, *d)).collect();
    let mut s = Shader::new("Wireframe Material", include_str!("../../shaders/ops/Ops.Gl.Shader.WireframeMaterial_v2/att_wireframe.vert"), include_str!("../../shaders/ops/Ops.Gl.Shader.WireframeMaterial_v2/att_wireframe.frag"));
    let uniforms: Vec<(&'static str, Vec<PortId>)> = vec![("width", vec![w]), ("aa", vec![aa]), ("colorFill", fill_col), ("colorWire", wire)];
    for (n, ports) in &uniforms {
        s.add_uniform(Stage::Undeclared, n, ports_uniform(b.e, ports));
    }
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_VERTEX_MODELVIEW", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.wireframe = true;
    s.toggle_define("WIREFRAME_FILL", b.e.bool(fill)); // setDefines()
    let shader = b.e.cgl.add_shader(s);
    // the constructor ends with doRender(): nothing is linked yet, so it only pushes and pops state
    Box::new(WireframeMaterialV2 { trigger, depth, write_depth, fill, uniforms, shader })
}

impl Op for WireframeMaterialV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.fill {
            let on = e.bool(p);
            e.cgl.shaders[self.shader].toggle_define("WIREFRAME_FILL", on);
        }
        for (n, ports) in &self.uniforms {
            if ports.contains(&p) {
                let v = ports_uniform(e, ports);
                e.cgl.shaders[self.shader].set_uniform(n, v);
            }
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let (depth, write) = (e.bool(self.depth), e.bool(self.write_depth));
        e.cgl.push_depth_test(depth);
        e.cgl.push_depth_write(write);
        e.cgl.push_shader(self.shader);
        e.trigger(self.trigger);
        e.cgl.pop_shader();
        e.cgl.pop_depth_write();
        e.cgl.pop_depth_test();
    }
}

// =============================================================================================
// Ops.Gl.Textures.ColorTexture

struct ColorTexture {
    op: OpId,
    rgba: [PortId; 4],
    out: PortId,
    fb: Option<Framebuffer2>,
    was_fp: bool,
}

pub fn color_texture(b: &mut Builder) -> Box<dyn Op> {
    let mut rgba = [0; 4];
    for (i, name) in ["r", "g", "b"].iter().enumerate() {
        let v = b.random();
        rgba[i] = b.in_float(name, v);
    }
    rgba[3] = b.in_float("a", 1.0);
    let out = b.out_texture("texture_out");
    b.e.add_next_frame_once(b.op);
    Box::new(ColorTexture { op: b.op, rgba, out, fb: None, was_fp: false })
}

impl Op for ColorTexture {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        e.add_next_frame_once(self.op);
    }
    fn frame_once(&mut self, e: &mut Engine) {
        let [r, g, b, a] = self.rgba.map(|p| e.num(p));
        let out_of_range = |x: f64| !(0.0..=1.0).contains(&x);
        let fp = self.was_fp || out_of_range(r) || out_of_range(g) || out_of_range(b);
        if self.fb.is_none() || self.was_fp != fp {
            let format = if fp { PixelFormat::Rgba32F } else { PixelFormat::Rgba8 };
            self.fb = Some(Framebuffer2::new(&e.cgl.gl, 8, 8, format, 0, Filter::Linear, Wrap::Repeat, false, true));
            self.was_fp = fp;
        }
        let fb = self.fb.as_ref().unwrap();
        fb.render_start(e);
        e.cgl.clear(r as f32, g as f32, b as f32, a as f32, false);
        fb.render_end(e);
        let tex = fb.color.clone();
        e.set_texture(self.out, Some(tex));
    }
}

// =============================================================================================
// Ops.Gl.Textures.NoiseTexture

struct NoiseTexture {
    op: OpId,
    size: [PortId; 2],
    filter: PortId,
    wrap: PortId,
    color: PortId,
    pixel: PortId,
    integer: PortId,
    seed: PortId,
    /// per channel: (out, min, max)
    channels: [(PortId, PortId, PortId); 4],
    out: PortId,
    num_pixel: PortId,
}

pub fn noise_texture(b: &mut Builder) -> Box<dyn Op> {
    let size = [b.in_float("Width", 256.0), b.in_float("Height", 256.0)];
    let filter = b.in_string("Filter", "nearest");
    let wrap = b.in_string("Wrap", "repeat");
    let color = b.in_bool("Color", false);
    let pixel = b.in_string("Pixel Format", "RGBA 8bit ubyte");
    let integer = b.in_bool("Integer", false);
    let seed = b.in_float("Seed", 1.0);
    let mut channels = [(0, 0, 0); 4];
    for (i, (c, min)) in [("R", 0.0), ("G", 0.0), ("B", 0.0), ("A", 1.0)].iter().enumerate() {
        channels[i] = (b.in_bool(&format!("Channel {}", c), true), b.in_float(&format!("Min {}", c), *min), b.in_float(&format!("Max {}", c), 1.0));
    }
    let out = b.out_texture("Texture");
    let num_pixel = b.out_number("Total Pixel");
    b.e.add_next_frame_once(b.op);
    Box::new(NoiseTexture { op: b.op, size, filter, wrap, color, pixel, integer, seed, channels, out, num_pixel })
}

impl Op for NoiseTexture {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        e.add_next_frame_once(self.op);
    }
    fn frame_once(&mut self, e: &mut Engine) {
        let is_fp = e.get(self.pixel).as_str().contains("float");
        let max = e.cgl.max_tex_size as f64;
        let w = (e.limit("RandomTexture width", e.num(self.size[0]).ceil(), max) as i64).max(1) as usize;
        let h = (e.limit("RandomTexture height", e.num(self.size[1]).ceil(), max) as i64).max(1) as usize;
        let num = w * 4 * h;
        let ch = self.channels.map(|(o, min, max)| (e.bool(o), e.num(min), e.num(max) - e.num(min)));
        e.random_seed = e.num(self.seed);
        let color = e.bool(self.color);
        // values as JavaScript computes them (f64), stored per format below
        let mut px = vec![0f64; num];
        let rnd = |c: usize, e: &mut Engine| ch[c].1 + e.seeded_random() * ch[c].2;
        for i in (0..num).step_by(4) {
            if color {
                for c in 0..4 {
                    px[i + c] = rnd(c, e);
                }
            } else {
                let c = rnd(0, e);
                px[i..i + 3].fill(c);
                px[i + 3] = if is_fp { 1.0 } else { 255.0 };
            }
        }
        let (filter, wrap) = (
            if e.get(self.filter).as_str() == "linear" { Filter::Linear } else { Filter::Nearest },
            match e.get(self.wrap).as_str().as_str() { "mirrored repeat" => Wrap::MirroredRepeat, "clamp to edge" => Wrap::ClampToEdge, _ => Wrap::Repeat },
        );
        let integer = e.bool(self.integer);
        let g = e.cgl.gl;
        let tex = if is_fp {
            let mut data: Vec<f32> = px.iter().map(|&v| v as f32).collect();
            if integer {
                // Math.round(x - 0.5), read back from and stored into the Float32Array
                data.iter_mut().for_each(|v| *v = ((*v as f64 - 0.5) + 0.5).floor() as f32);
            }
            for (c, (on, _, _)) in ch.iter().enumerate() {
                if !on {
                    data.iter_mut().skip(c).step_by(4).for_each(|v| *v = 0.0);
                }
            }
            let data = flip_rows(&data, w * 4);
            let t = Texture::new(&g, w as i32, h as i32, filter, wrap, PixelFormat::Rgba32F, None);
            unsafe {
                (g.BindTexture)(gl::TEXTURE_2D, t.tex);
                (g.PixelStorei)(gl::UNPACK_ALIGNMENT, 1);
                (g.TexSubImage2D)(gl::TEXTURE_2D, 0, 0, 0, w as i32, h as i32, gl::RGBA, gl::FLOAT, data.as_ptr() as *const c_void);
                (g.BindTexture)(gl::TEXTURE_2D, 0);
            }
            t
        } else {
            // (Integer: Math.round(x - 0.5) of the whole numbers a Uint8Array holds is a no-op)
            let mut data: Vec<u8> = px.iter().enumerate().map(|(i, &v)| if !color && i % 4 == 3 { 255 } else { to_u8(v * 255.0) }).collect();
            for (c, (on, _, _)) in ch.iter().enumerate() {
                if !on {
                    data.iter_mut().skip(c).step_by(4).for_each(|v| *v = 0);
                }
            }
            Texture::new(&g, w as i32, h as i32, filter, wrap, PixelFormat::Rgba8, Some(&flip_rows(&data, w * 4)))
        };
        e.cgl.state.vao = 0;
        e.set_num(self.num_pixel, (w * h) as f64);
        e.set_texture(self.out, Some(tex));
    }
}

// =============================================================================================
// Ops.Gl.ShaderEffects.VertexDisplacementMap_v5

struct VertexDisplacementMapV5 {
    next: PortId,
    texture: PortId,
    /// (port, MOD_ uniform)
    floats: [(PortId, &'static str); 6],
    defines: [PortId; 10], // Mode, Axis, Coordinates, Channel, Flip, Range, Calc Normals, Normal Axis, Discard Zero, colorize
    modifier: ShaderModifier,
}

const VDM_HEAD_FRAG: &str = "\nIN vec3 MOD_displHeightMapColor;\nvec3 MOD_map(vec3 value, float inMin, float inMax, float outMin, float outMax) { return outMin + (outMax - outMin) * (value - inMin) / (inMax - inMin);}\n";
const VDM_BODY_FRAG: &str = "\n#ifdef MOD_HEIGHTMAP_COLORIZE\n   col.rgb*=MOD_map( MOD_displHeightMapColor, 0.0,1.0 , MOD_colorizeMin,MOD_colorizeMax);\n#endif\n#ifdef MOD_DISPLACE_REMOVE_ZERO\n   if(MOD_displHeightMapColor.r==0.0)discard;\n#endif\n";

pub fn vertex_displacement_map_v5(b: &mut Builder) -> Box<dyn Op> {
    vertex_displacement_map(b, "Ops.Gl.ShaderEffects.VertexDisplacementMap_v5", include_str!("../../shaders/ops/Ops.Gl.ShaderEffects.VertexDisplacementMap_v5/att_vertdisplace_head.vert"), include_str!("../../shaders/ops/Ops.Gl.ShaderEffects.VertexDisplacementMap_v5/att_vertdisplace_body.vert"))
}

// --- gl3 ---
/// v4: same ports and logic as v5, only the attachments differ (normalized Sobel normal, added to norm).
pub fn vertex_displacement_map_v4(b: &mut Builder) -> Box<dyn Op> {
    vertex_displacement_map(b, "Ops.Gl.ShaderEffects.VertexDisplacementMap_v4", include_str!("../../shaders/ops/Ops.Gl.ShaderEffects.VertexDisplacementMap_v4/att_vertdisplace_head.vert"), include_str!("../../shaders/ops/Ops.Gl.ShaderEffects.VertexDisplacementMap_v4/att_vertdisplace_body.vert"))
}

fn vertex_displacement_map(b: &mut Builder, title: &str, head_vert: &str, body_vert: &str) -> Box<dyn Op> {
    b.in_trigger("Render");
    let extrude = b.in_float("Extrude", 0.5);
    let mode = b.in_string("Mode", "Norm");
    let axis = b.in_string("Axis", "XYZ");
    let coords = b.in_string("Coordinates", "Tex Coords");
    let texture = b.in_texture("Texture");
    let channel = b.in_string("Channel", "Luminance");
    let flip = b.in_string("Flip", "None");
    let range = b.in_string("Range", "0-1");
    let offset_x = b.in_float("Offset X", 0.0);
    let offset_y = b.in_float("Offset Y", 0.0);
    let scale = b.in_float("Scale", 1.0);
    let calc_normals = b.in_bool("Calc Normals", false);
    let normal_axis = b.in_string("Normal Axis", "Z");
    let remove_zero = b.in_bool("Discard Zero Values", false);
    let colorize = b.in_bool("colorize", false);
    let colorize_min = b.in_float("Colorize Min", 0.0);
    let colorize_max = b.in_float("Colorize Max", 1.0);
    let next = b.out_trigger("trigger");

    let title = title.to_string();
    let mut m = ShaderModifier::new();
    m.add_module(ModuleDef {
        title: title.clone(),
        name: "MODULE_VERTEX_POSITION",
        src_head_vert: head_vert.into(),
        src_body_vert: body_vert.into(),
        ..Default::default()
    });
    m.add_module(ModuleDef { title, name: "MODULE_COLOR", src_head_frag: VDM_HEAD_FRAG.into(), src_body_frag: VDM_BODY_FRAG.into(), ..Default::default() });
    m.add_uniform(Stage::Vert, "MOD_texture", UniformValue::Tex(0));
    let floats = [(extrude, "MOD_extrude"), (offset_x, "MOD_offsetX"), (offset_y, "MOD_offsetY"), (scale, "MOD_scale"), (colorize_min, "MOD_colorizeMin"), (colorize_max, "MOD_colorizeMax")];
    for (i, (p, name)) in floats.iter().enumerate() {
        m.add_uniform(if i < 4 { Stage::Vert } else { Stage::Frag }, name, UniformValue::F1(b.e.num(*p) as f32));
    }
    let mut op = VertexDisplacementMapV5 { next, texture, floats, defines: [mode, axis, coords, channel, flip, range, calc_normals, normal_axis, remove_zero, colorize], modifier: m };
    op.update_defines(b.e);
    Box::new(op)
}

impl VertexDisplacementMapV5 {
    fn update_defines(&mut self, e: &Engine) {
        let [mode, axis, coords, channel, flip, range, calc_normals, normal_axis, remove_zero, colorize] = self.defines;
        let s = |p: PortId| e.get(p).as_str();
        let (mode, axis, coords, channel, flip, range, normal_axis) = (s(mode), s(axis), s(coords), s(channel), s(flip), s(range), s(normal_axis));
        let m = &mut self.modifier;
        m.toggle_define("MOD_HEIGHTMAP_COLORIZE", e.bool(colorize));
        m.toggle_define("MOD_HEIGHTMAP_INVERT", range == "1-0");
        m.toggle_define("MOD_HEIGHTMAP_NORMALIZE", range == "Normalized");
        m.toggle_define("MOD_DISPLACE_REMOVE_ZERO", e.bool(remove_zero));
        for (d, v) in [("MOD_INPUT_R", "R"), ("MOD_INPUT_G", "G"), ("MOD_INPUT_B", "B"), ("MOD_INPUT_A", "A"), ("MOD_INPUT_RGB", "RGB"), ("MOD_INPUT_LUMI", "Luminance")] {
            m.toggle_define(d, channel == v);
        }
        for (d, v) in [("MOD_FLIP_X", "X"), ("MOD_FLIP_Y", "Y"), ("MOD_FLIP_XY", "XY")] {
            m.toggle_define(d, flip == v);
        }
        for (d, v) in [("MOD_AXIS_X", "X"), ("MOD_AXIS_Y", "Y"), ("MOD_AXIS_Z", "Z"), ("MOD_AXIS_XYZ", "XYZ"), ("MOD_AXIS_XY", "XY")] {
            m.toggle_define(d, axis == v);
        }
        for (d, v) in [("MOD_MODE_BITANGENT", "BiTang"), ("MOD_MODE_TANGENT", "Tang"), ("MOD_MODE_NORMAL", "Norm"), ("MOD_MODE_VERTCOL", "VertCol"), ("MOD_MODE_MUL", "*"), ("MOD_MODE_ADD", "+"), ("MOD_MODE_DIV", "/")] {
            m.toggle_define(d, mode == v);
        }
        m.toggle_define("MOD_SMOOTHSTEP", false);
        for (d, v) in [("MOD_COORD_TC", "Tex Coords"), ("MOD_COORD_MESHXY", "Mesh XY"), ("MOD_COORD_MESHXZ", "Mesh XZ")] {
            m.toggle_define(d, coords == v);
        }
        m.toggle_define("MOD_CALC_NORMALS", e.bool(calc_normals));
        for (d, v) in [("MOD_NORMALS_X", "X"), ("MOD_NORMALS_Y", "Y"), ("MOD_NORMALS_Z", "Z")] {
            m.toggle_define(d, normal_axis == v);
        }
    }
}

impl Op for VertexDisplacementMapV5 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if let Some(&(_, name)) = self.floats.iter().find(|(f, _)| *f == p) {
            let v = f1(e, p);
            self.modifier.set_uniform(&mut e.cgl, name, v);
        } else if self.defines.contains(&p) {
            self.update_defines(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.modifier.bind(&mut e.cgl);
        let tex = e.texture(self.texture).unwrap_or_else(|| e.cgl.empty_texture());
        self.modifier.push_texture("MOD_texture", tex);
        e.trigger(self.next);
        self.modifier.unbind(&mut e.cgl);
    }
}

// --- gl3 ---
// Ops.Gl.ShaderEffects.PerlinAreaDeform_v4

struct PerlinAreaDeformV4 {
    next: PortId,
    /// (port, MOD_ uniform)
    floats: [(PortId, &'static str); 10],
    defines: [PortId; 5], // Calc Normals, Flip Normals, Output, Source, WorldSpace
    modifier: ShaderModifier,
}

pub fn perlin_area_deform_v4(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let next = b.out_trigger("trigger");
    let scale = b.in_float("Scale", 1.0);
    let size = b.in_float("Size", 1.0);
    let strength = b.in_float("Strength", 1.0);
    let calc_normals = b.in_bool("Calc Normals", false);
    let flip_normals = b.in_bool("Flip Normals", false);
    let falloff = b.in_float("Falloff", 0.5);
    let output = b.in_string("Output", "Add XYZ");
    let source = b.in_string("Source", "Pos");
    let x = b.in_float("x", 0.0);
    let y = b.in_float("y", 0.0);
    let z = b.in_float("z", 0.0);
    let scroll_x = b.in_float("Scroll X", 0.0);
    let scroll_y = b.in_float("Scroll Y", 0.0);
    let scroll_z = b.in_float("Scroll Z", 0.0);
    let world_space = b.in_bool("WorldSpace", false);

    let mut m = ShaderModifier::new();
    m.add_module(ModuleDef {
        title: "Ops.Gl.ShaderEffects.PerlinAreaDeform_v4".into(),
        name: "MODULE_VERTEX_POSITION",
        priority: 6,
        src_head_vert: include_str!("../../shaders/ops/Ops.Gl.ShaderEffects.PerlinAreaDeform_v4/att_perlindeform.vert").into(),
        src_body_vert: include_str!("../../shaders/ops/Ops.Gl.ShaderEffects.PerlinAreaDeform_v4/att_perlindeform_body.vert").into(),
        ..Default::default()
    });
    let floats = [
        (size, "MOD_size"), (strength, "MOD_strength"), (scale, "MOD_scale"),
        (scroll_x, "MOD_scrollx"), (scroll_y, "MOD_scrolly"), (scroll_z, "MOD_scrollz"),
        (x, "MOD_x"), (y, "MOD_y"), (z, "MOD_z"), (falloff, "MOD_fallOff"),
    ];
    for (p, name) in floats {
        m.add_uniform(Stage::Vert, name, UniformValue::F1(b.e.num(p) as f32));
    }
    m.add_uniform(Stage::Vert, "MOD_mScale", UniformValue::F1(1.0));
    let mut op = PerlinAreaDeformV4 { next, floats, defines: [calc_normals, flip_normals, output, source, world_space], modifier: m };
    op.update_defines(b.e);
    Box::new(op)
}

impl PerlinAreaDeformV4 {
    fn update_defines(&mut self, e: &Engine) {
        let [calc_normals, flip_normals, output, source, world_space] = self.defines;
        let (output, source) = (e.get(output).as_str(), e.get(source).as_str());
        let m = &mut self.modifier;
        m.toggle_define("POS_ATTR", source == "Orig Pos");
        m.toggle_define("POS_MMATRIX", source == "Model");
        for (d, v) in [("MOD_METH_MUL_XYZ", "Mul XYZ"), ("MOD_METH_ADD_XYZ", "Add XYZ"), ("MOD_METH_ADD_Z", "Add Z"), ("MOD_METH_MUL_Z", "Mul Z"), ("MOD_METH_ADD_Y", "Add Y"), ("MOD_METH_ADD_X", "Add X"), ("MOD_METH_MULNORM", "Mul Normal"), ("MOD_METH_MULNORM_Y", "Mul Norm Y")] {
            m.toggle_define(d, output == v);
        }
        m.toggle_define("MOD_WORLDSPACE", e.bool(world_space));
        m.toggle_define("MOD_FLIP_NORMALS", e.bool(flip_normals));
        m.toggle_define("MOD_CALC_NORMALS", e.bool(calc_normals));
    }
}

impl Op for PerlinAreaDeformV4 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if let Some(&(_, name)) = self.floats.iter().find(|(f, _)| *f == p) {
            let v = f1(e, p);
            self.modifier.set_uniform(&mut e.cgl, name, v);
        } else if self.defines.contains(&p) {
            self.update_defines(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.modifier.bind(&mut e.cgl);
        e.trigger(self.next);
        self.modifier.unbind(&mut e.cgl);
    }
}
