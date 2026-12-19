//! Ops.Gl.Shader.BasicMaterial (v1, _v2, _v3).

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;

// Ops.Gl.Shader.BasicMaterial_v2 -----------------------------------------------------------------

struct BasicMaterialV2 {
    trigger: PortId,
    rgba: [PortId; 4],
    texture: PortId,
    colorize: PortId,
    opacity: PortId,
    mask_source: PortId,
    alpha_tc: PortId,
    discard: PortId,
    repeat_offset: [PortId; 4],
    billboard: PortId,
    shader: ShaderId,
}

pub fn basic_material_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let trigger = b.out_trigger("trigger");
    b.out_object("shader");
    let mut s = Shader::new("basicmaterialnew", shader!("ops/Ops.Gl.Shader.BasicMaterial_v2/att_basicmaterial.vert"), shader!("ops/Ops.Gl.Shader.BasicMaterial_v2/att_basicmaterial.frag"));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    // default colour: Math.random() for r, g, b in port order
    let (r, g, bl) = (b.random(), b.random(), b.random());
    let rgba = [b.in_float("r", r), b.in_float("g", g), b.in_float("b", bl), b.in_float("a", 1.0)];
    s.add_uniform(Stage::Undeclared, "color", UniformValue::F4([0.0; 4]));
    let texture = b.in_texture("texture");
    let colorize = b.in_bool("colorizeTexture", false);
    let opacity = b.in_texture("textureOpacity");
    let mask_source = b.in_string("Alpha Mask Source", "Luminance");
    let alpha_tc = b.in_bool("Opacity TexCoords Transform", false);
    let discard = b.in_bool("Discard Transparent Pixels", false);
    let repeat_offset = [b.in_float("diffuseRepeatX", 1.0), b.in_float("diffuseRepeatY", 1.0), b.in_float("Tex Offset X", 0.0), b.in_float("Tex Offset Y", 0.0)];
    for name in ["diffuseRepeatX", "diffuseRepeatY", "texOffsetX", "texOffsetY"] {
        s.add_uniform(Stage::Undeclared, name, UniformValue::F1(0.0));
    }
    let billboard = b.in_bool("billboard", false);
    let shader = b.e.cgl.add_shader(s);
    Box::new(BasicMaterialV2 { trigger, rgba, texture, colorize, opacity, mask_source, alpha_tc, discard, repeat_offset, billboard, shader })
}

impl Op for BasicMaterialV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let c = self.rgba.map(|p| e.num(p) as f32);
        let t = self.repeat_offset.map(|p| e.num(p) as f32);
        let (tex, opac) = (e.texture(self.texture), e.texture(self.opacity));
        let mask = e.get(self.mask_source).as_str();
        let defines = [
            ("HAS_TEXTURE_DIFFUSE", tex.is_some()),
            ("HAS_TEXTURE_OPACITY", opac.is_some()),
            ("ALPHA_MASK_ALPHA", mask == "A"),
            ("ALPHA_MASK_LUMI", mask == "Luminance"),
            ("ALPHA_MASK_R", mask == "R"),
            ("ALPHA_MASK_G", mask == "G"),
            ("ALPHA_MASK_B", mask == "B"),
            ("COLORIZE_TEXTURE", e.bool(self.colorize)),
            ("DISCARDTRANS", e.bool(self.discard)),
            ("TRANSFORMALPHATEXCOORDS", e.bool(self.alpha_tc)),
            ("BILLBOARD", e.bool(self.billboard)),
        ];
        let s = &mut e.cgl.shaders[self.shader];
        s.set_uniform("color", UniformValue::F4(c));
        for (name, v) in [("diffuseRepeatX", t[0]), ("diffuseRepeatY", t[1]), ("texOffsetX", t[2]), ("texOffsetY", t[3])] {
            s.set_uniform(name, UniformValue::F1(v));
        }
        for (d, on) in defines {
            s.toggle_define(d, on);
        }
        // texture uniforms exist while a texture is set (updateDiffuseTexture / updateOpacity)
        for (name, slot, on) in [("texDiffuse", 0, tex.is_some()), ("texOpacity", 1, opac.is_some())] {
            let has = s.uniforms.iter().any(|u| u.name == name);
            if on && !has {
                s.add_uniform(Stage::Undeclared, name, UniformValue::Tex(slot));
            } else if !on && has {
                s.remove_uniform(name);
            }
        }
        s.pop_textures();
        if let Some(t) = tex {
            s.push_texture("texDiffuse", t);
        }
        if let Some(t) = opac {
            s.push_texture("texOpacity", t);
        }
        e.cgl.push_shader(self.shader);
        e.trigger(self.trigger);
        e.cgl.pop_shader();
    }
}

// Ops.Gl.Shader.BasicMaterial_v3 -----------------------------------------------------------------

struct BasicMaterialV3 {
    trigger: PortId,
    rgba: [PortId; 4],
    repeat_offset: [PortId; 4],
    texture: PortId,
    colorize: PortId,
    vertex_colors: PortId,
    opacity: PortId,
    mask_source: PortId,
    alpha_tc: PortId,
    discard: PortId,
    crop: PortId,
    billboard: PortId,
    shader: ShaderId,
}

pub fn basic_material_v3(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let trigger = b.out_trigger("trigger");
    b.out_object("shader");
    let mut s = Shader::new("basicmaterial", shader!("ops/Ops.Gl.Shader.BasicMaterial_v3/att_basicmaterial.vert"), shader!("ops/Ops.Gl.Shader.BasicMaterial_v3/att_basicmaterial.frag"));
    s.add_attribute("vec3", "vPosition", None);
    s.add_attribute("vec2", "attrTexCoord", None);
    s.add_attribute("vec3", "attrVertNormal", Some("norm"));
    s.add_attribute("float", "attrVertIndex", None);
    // The default colour is Math.random(), drawn in port order like the JavaScript op.
    let (r, g, bl) = (b.random(), b.random(), b.random());
    let rgba = [b.in_float("r", r), b.in_float("g", g), b.in_float("b", bl), b.in_float("a", 1.0)];
    s.add_uniform(Stage::Frag, "color", UniformValue::F4([0.0; 4]));
    s.gltf_props = [Some("color"), None, None];
    // materialPropUniforms (diffuseTexture is texDiffuse while a texture is linked; only a pushed one is replaced)
    s.mat_props = Some(crate::cgl::MatPropUniforms { diffuse_color: Some("color"), tex_transform: Some("texTransform"), diffuse_texture: Some("texDiffuse"), ..Default::default() });
    let texture = b.in_texture("texture");
    let colorize = b.in_bool("colorizeTexture", false);
    let vertex_colors = b.in_bool("Vertex Colors", false);
    let opacity = b.in_texture("textureOpacity");
    let mask_source = b.in_string("Alpha Mask Source", "Luminance");
    let alpha_tc = b.in_bool("Opacity TexCoords Transform", false);
    let discard = b.in_bool("Discard Transparent Pixels", false);
    let repeat_offset = [b.in_float("diffuseRepeatX", 1.0), b.in_float("diffuseRepeatY", 1.0), b.in_float("Tex Offset X", 0.0), b.in_float("Tex Offset Y", 0.0)];
    let crop = b.in_bool("Crop TexCoords", false);
    s.add_uniform(Stage::Frag, "texTransform", UniformValue::F4([1.0, 1.0, 0.0, 0.0]));
    let billboard = b.in_bool("billboard", false);
    // updateDefines() with default port values: only the luminance alpha mask is on.
    s.toggle_define("ALPHA_MASK_LUMI", true);
    let shader = b.e.cgl.add_shader(s);
    Box::new(BasicMaterialV3 { trigger, rgba, repeat_offset, texture, colorize, vertex_colors, opacity, mask_source, alpha_tc, discard, crop, billboard, shader })
}

impl Op for BasicMaterialV3 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let c = self.rgba.map(|p| e.num(p) as f32);
        let t = self.repeat_offset.map(|p| e.num(p) as f32);
        let (tex, opac) = (e.texture(self.texture), e.texture(self.opacity));
        let mask = e.get(self.mask_source).as_str();
        // updateDiffuseTexture / updateOpacity / updateDefines
        let defines = [
            ("HAS_TEXTURE_DIFFUSE", tex.is_some()),
            ("HAS_TEXTURE_OPACITY", opac.is_some()),
            ("VERTEX_COLORS", e.bool(self.vertex_colors)),
            ("CROP_TEXCOORDS", e.bool(self.crop)),
            ("COLORIZE_TEXTURE", e.bool(self.colorize)),
            ("TRANSFORMALPHATEXCOORDS", e.bool(self.alpha_tc)),
            ("DISCARDTRANS", e.bool(self.discard)),
            ("BILLBOARD", e.bool(self.billboard)),
            ("ALPHA_MASK_ALPHA", mask == "A"),
            ("ALPHA_MASK_IALPHA", mask == "1-A"),
            ("ALPHA_MASK_IR", mask == "1-R"),
            ("ALPHA_MASK_LUMI", mask == "Luminance"),
            ("ALPHA_MASK_R", mask == "R"),
            ("ALPHA_MASK_G", mask == "G"),
            ("ALPHA_MASK_B", mask == "B"),
        ];
        let s = &mut e.cgl.shaders[self.shader];
        s.set_uniform("color", UniformValue::F4(c));
        s.set_uniform("texTransform", UniformValue::F4(t));
        for (d, on) in defines {
            s.toggle_define(d, on);
        }
        // texture uniforms exist while a texture is set
        for (name, on) in [("texDiffuse", tex.is_some()), ("texOpacity", opac.is_some())] {
            let has = s.uniforms.iter().any(|u| u.name == name);
            if on && !has {
                s.add_uniform(Stage::Undeclared, name, UniformValue::Tex(0));
            } else if !on && has {
                s.remove_uniform(name);
            }
        }
        s.pop_textures();
        if let Some(t) = tex {
            s.push_texture("texDiffuse", t);
        }
        if let Some(t) = opac {
            s.push_texture("texOpacity", t);
        }
        e.cgl.push_shader(self.shader);
        e.trigger(self.trigger);
        e.cgl.pop_shader();
    }
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.Shader.BasicMaterial (v1)

struct BasicMaterialV1 {
    trigger: PortId,
    rgba: [PortId; 4],
    texture: PortId,
    opacity: PortId,
    colorize: PortId,
    billboard: PortId,
    alpha_tc: PortId,
    repeat_offset: [PortId; 4],
    shader: ShaderId,
}

pub fn basic_material_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let trigger = b.out_trigger("trigger");
    b.out_object("shader");
    let mut s = Shader::new("BasicMaterial", shader!("ops/Ops.Gl.Shader.BasicMaterial/att_shader.vert"), shader!("ops/Ops.Gl.Shader.BasicMaterial/att_shader.frag"));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    // default colour: Math.random() for r, g, b in port order
    let (r, g, bl) = (b.random(), b.random(), b.random());
    let rgba = [b.in_float("r", r), b.in_float("g", g), b.in_float("b", bl), b.in_float("a", 1.0)];
    for name in ["a", "b", "r", "g"] {
        s.add_uniform(Stage::Undeclared, name, UniformValue::F1(0.0));
    }
    let texture = b.in_texture("texture");
    let opacity = b.in_texture("textureOpacity");
    let colorize = b.in_bool("colorizeTexture", false);
    let billboard = b.in_bool("billboard", false);
    let alpha_tc = b.in_bool("Opacity TexCoords Transform", false);
    b.in_bool("preMultiplied alpha", false);
    let repeat_offset = [b.in_float("diffuseRepeatX", 1.0), b.in_float("diffuseRepeatY", 1.0), b.in_float("Tex Offset X", 0.0), b.in_float("Tex Offset Y", 0.0)];
    s.define("TEXTURE_REPEAT", "");
    for name in ["diffuseRepeatX", "diffuseRepeatY", "texOffsetX", "texOffsetY"] {
        s.add_uniform(Stage::Undeclared, name, UniformValue::F1(0.0));
    }
    let shader = b.e.cgl.add_shader(s);
    Box::new(BasicMaterialV1 { trigger, rgba, texture, opacity, colorize, billboard, alpha_tc, repeat_offset, shader })
}

impl Op for BasicMaterialV1 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let [r, g, b, a] = self.rgba.map(|p| e.num(p) as f32);
        let t = self.repeat_offset.map(|p| e.num(p) as f32);
        let (tex, opac) = (e.texture(self.texture), e.texture(self.opacity));
        let defines = [
            ("HAS_TEXTURE_DIFFUSE", tex.is_some()),
            ("HAS_TEXTURE_OPACITY", opac.is_some()),
            // CGL.Shader defines HAS_TEXTURES while the shader has sampler uniforms (texDiffuse / texOpacity)
            ("HAS_TEXTURES", tex.is_some() || opac.is_some()),
            ("COLORIZE_TEXTURE", e.bool(self.colorize)),
            ("BILLBOARD", e.bool(self.billboard)),
            ("TRANSFORMALPHATEXCOORDS", e.bool(self.alpha_tc)),
        ];
        let s = &mut e.cgl.shaders[self.shader];
        for (name, v) in [("r", r), ("g", g), ("b", b), ("a", a), ("diffuseRepeatX", t[0]), ("diffuseRepeatY", t[1]), ("texOffsetX", t[2]), ("texOffsetY", t[3])] {
            s.set_uniform(name, UniformValue::F1(v));
        }
        for (d, on) in defines {
            s.toggle_define(d, on);
        }
        e.cgl.push_shader(self.shader);
        // shader.bindTextures()
        if let Some(t) = &tex {
            e.cgl.set_texture(0, t.tex);
        }
        if let Some(t) = &opac {
            e.cgl.set_texture(1, t.tex);
        }
        e.trigger(self.trigger);
        e.cgl.pop_shader();
    }
}

pub(crate) fn f1(e: &Engine, p: PortId) -> UniformValue {
    UniformValue::F1(e.num(p) as f32)
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Shader.BasicMaterial_v2", basic_material_v2);
    r.insert("Ops.Gl.Shader.BasicMaterial_v3", basic_material_v3);
    r.insert("Ops.Gl.Shader.BasicMaterial", basic_material_v1);
}
