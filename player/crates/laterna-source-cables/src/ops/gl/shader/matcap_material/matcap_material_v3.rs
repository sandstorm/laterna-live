//! =============================================================================================
//! Ops.Gl.Shader.MatCapMaterial_v3

use std::rc::Rc;
use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::shader::basic_material::f1;
use crate::texture::{Texture, Wrap};
use super::default_matcap::default_matcap;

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

    let mut s = Shader::new("MatCapMaterialNew3", shader!("ops/Ops.Gl.Shader.MatCapMaterial_v3/att_matcap.vert"), shader!("ops/Ops.Gl.Shader.MatCapMaterial_v3/att_matcap.frag"));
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
