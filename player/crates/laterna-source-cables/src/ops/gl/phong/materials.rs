//! Ops.Gl.Phong.PhongMaterial_* and LambertMaterial*.

use crate::cgl::{Light, Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::glm;

// =============================================================================================
// Ops.Gl.Phong.PhongMaterial_v7

const PHONG_VERT: &str = shader!("ops/Ops.Gl.Phong.PhongMaterial_v7/att_phong.vert");

const PHONG_FRAG: &str = shader!("ops/Ops.Gl.Phong.PhongMaterial_v7/att_phong.frag");

const SNIPPET_HEAD: &str = shader!("ops/Ops.Gl.Phong.PhongMaterial_v7/att_snippet_head.frag");

fn phong_snippet(ty: &str) -> &'static str {
    match ty {
        "spot" => shader!("ops/Ops.Gl.Phong.PhongMaterial_v7/att_snippet_body_spot.frag"),
        "ambient" => shader!("ops/Ops.Gl.Phong.PhongMaterial_v7/att_snippet_body_ambient.frag"),
        "directional" => shader!("ops/Ops.Gl.Phong.PhongMaterial_v7/att_snippet_body_directional.frag"),
        _ => shader!("ops/Ops.Gl.Phong.PhongMaterial_v7/att_snippet_body_point.frag"),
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
                body += &shader!("ops/Ops.Gl.Phong.PhongMaterial_v6/att_snippet_body_ambient.frag").replace("{{LIGHT_INDEX}}", &i.to_string());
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

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Phong.LambertMaterial_v2", lambert_material_v2);
    r.insert("Ops.Gl.Phong.LambertMaterial", lambert_material);
    r.insert("Ops.Gl.Phong.PhongMaterial_v6", phong_material_v6);
    r.insert("Ops.Gl.Phong.PhongMaterial_v7", phong_material_v7);
}
