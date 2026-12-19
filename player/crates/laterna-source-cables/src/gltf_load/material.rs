//! glTF materials: GltfMaterial from the JSON, and binding it to the current shader while a mesh is drawn.

use super::*;
use crate::cgl::{Cgl, UniformValue};
use std::rc::Rc;

impl Gltf {
    pub(super) fn white(&mut self, cgl: &Cgl) -> Rc<crate::texture::Texture> {
        self.white_tex.get_or_insert_with(|| color_texture(cgl, [255, 255, 255, 1])).clone()
    }

    pub(super) fn neutral_normal(&mut self, cgl: &Cgl) -> Rc<crate::texture::Texture> {
        self.normal_tex.get_or_insert_with(|| color_texture(cgl, [128, 128, 255, 1])).clone()
    }

    pub(super) fn mat_tex(&mut self, cgl: &mut Cgl, img: Option<usize>, fallback_normal: bool) -> Rc<crate::texture::Texture> {
        if let Some(t) = img.and_then(|i| self.textures.get(i).cloned().flatten()) {
            return t;
        }
        if img.is_some() {
            // a GltfTexture whose image did not load keeps its empty texture
            return cgl.empty_texture();
        }
        if fallback_normal { self.neutral_normal(cgl) } else { self.white(cgl) }
    }

    /// GltfMaterial.bind(cgl, currentShader)
    pub(super) fn bind_material(&mut self, cgl: &mut Cgl, mi: usize, cur: crate::cgl::ShaderId) {
        let Some(mp) = cgl.shaders[cur].mat_props.clone() else { return };
        let (use_tex, gl_states) = (self.use_mat_tex_props, self.set_gl_states);
        {
            let s = &mut cgl.shaders[cur];
            let m = &mut self.materials[mi];
            if let Some(u) = mp.emissive_color {
                if let Some(UniformValue::F3(v)) = s.uniform_value(u) {
                    m.orig_emissive = Some(*v);
                }
                s.set_uniform(u, UniformValue::F3(m.emissive));
            }
            if let Some(u) = mp.emissive_strength {
                if let Some(UniformValue::F1(v)) = s.uniform_value(u) {
                    m.orig_emissive_strength = Some(*v);
                }
                s.set_uniform(u, UniformValue::F1(m.emissive_strength));
            }
            if let Some(u) = mp.unlit {
                s.set_uniform(u, UniformValue::F1(m.unlit));
            }
            if let Some(u) = mp.diffuse_color {
                if let Some(UniformValue::F4(v)) = s.uniform_value(u) {
                    m.orig_diffuse = Some(*v);
                }
                s.set_uniform(u, UniformValue::F4(m.diffuse));
            }
            let mr_valid = mp.metal_roughness_texture.is_some_and(|u| s.uniform_valid_loc(u));
            if !mr_valid {
                if let Some(u) = mp.pbr_metalness {
                    if let Some(UniformValue::F1(v)) = s.uniform_value(u) {
                        m.orig_metal = Some(*v);
                    }
                    s.set_uniform(u, UniformValue::F1(m.metal));
                }
                if let Some(u) = mp.pbr_roughness {
                    if let Some(UniformValue::F1(v)) = s.uniform_value(u) {
                        m.orig_rough = Some(*v);
                    }
                    s.set_uniform(u, UniformValue::F1(m.rough));
                }
            }
        }
        if !use_tex {
            return;
        }
        let (blend, double_sided, which_face) = {
            let m = &self.materials[mi];
            (m.alpha_blend, m.double_sided, m.which_face)
        };
        cgl.push_depth_test(true);
        cgl.push_depth_write(!(gl_states && blend));
        self.materials[mi].pushed_depth = true;
        if gl_states {
            cgl.push_cull_face(!double_sided);
            self.materials[mi].pushed_cull = true;
            if which_face != 0 {
                cgl.push_cull_face_facing(which_face);
                self.materials[mi].pushed_cull_facing = true;
            }
        }
        let tex = self.materials[mi].tex;
        let valid = |cgl: &Cgl, u: Option<&'static str>| u.filter(|u| cgl.shaders[cur].uniform_valid_loc(u));
        if let Some(u) = mp.tex_transform {
            let t = self.materials[mi].tex_transform;
            cgl.shaders[cur].set_uniform(u, UniformValue::F4(t));
        }
        if let Some(u) = valid(cgl, mp.diffuse_texture) {
            let t = self.mat_tex(cgl, tex[0], false);
            cgl.shaders[cur].set_uniform_texture(u, t);
        }
        if let Some(u) = valid(cgl, mp.metal_roughness_texture) {
            let (rough, metal) = (self.materials[mi].rough, self.materials[mi].metal);
            let has = tex[1].is_some();
            let t = self.mat_tex(cgl, tex[1], false);
            let s = &mut cgl.shaders[cur];
            for (pu, v) in [(mp.pbr_roughness, if has { 1.0 } else { rough }), (mp.pbr_metalness, if has { 1.0 } else { metal })] {
                if let Some(pu) = pu {
                    s.set_uniform(pu, UniformValue::F1(v));
                }
            }
            s.set_uniform_texture(u, t);
        }
        if let Some(u) = valid(cgl, mp.occlusion_texture) {
            let t = self.mat_tex(cgl, tex[2], false);
            cgl.shaders[cur].set_uniform_texture(u, t);
        }
        if let Some(u) = valid(cgl, mp.lightmap_texture) {
            let t = self.mat_tex(cgl, tex[3], false);
            cgl.shaders[cur].set_uniform_texture(u, t);
        }
        if mp.emissive_color.is_some() {
            if let Some(u) = valid(cgl, mp.emission_texture) {
                let t = self.mat_tex(cgl, tex[5], false);
                cgl.shaders[cur].set_uniform_texture(u, t);
            }
        }
        if let Some(u) = valid(cgl, mp.normal_texture) {
            let t = self.mat_tex(cgl, tex[4], true);
            cgl.shaders[cur].set_uniform_texture(u, t);
        }
    }

    /// GltfMaterial.unbind(cgl, currentShader): restores through the v4 uniforms (uniformColorDiffuse ..)
    pub(super) fn unbind_material(&mut self, cgl: &mut Cgl, mi: usize, cur: crate::cgl::ShaderId) {
        if self.materials[mi].pushed_depth {
            cgl.pop_depth_test();
            cgl.pop_depth_write();
            self.materials[mi].pushed_depth = false;
        }
        let [diff_u, metal_u, rough_u] = cgl.shaders[cur].gltf_props;
        {
            let m = &self.materials[mi];
            let s = &mut cgl.shaders[cur];
            if let (Some(u), Some(o)) = (diff_u, m.orig_diffuse) {
                s.set_uniform(u, UniformValue::F4(o));
            }
            if let (Some(u), Some(o)) = (metal_u, m.orig_metal) {
                s.set_uniform(u, UniformValue::F1(o));
            }
            if let (Some(u), Some(o)) = (rough_u, m.orig_rough) {
                s.set_uniform(u, UniformValue::F1(o));
            }
        }
        // currentShader.materialPropUniforms.emissiveColor throws without materialPropUniforms
        if let Some(mp) = cgl.shaders[cur].mat_props.clone() {
            let (oe, oes) = (self.materials[mi].orig_emissive, self.materials[mi].orig_emissive_strength);
            let s = &mut cgl.shaders[cur];
            if let (Some(u), Some(o)) = (mp.emissive_color, oe) {
                s.set_uniform(u, UniformValue::F3(o));
            }
            if let (Some(u), Some(o)) = (mp.emissive_strength, oes) {
                s.set_uniform(u, UniformValue::F1(o));
            }
            if let Some(u) = mp.normal_texture {
                let t = self.neutral_normal(cgl);
                cgl.shaders[cur].set_uniform_texture(u, t);
            }
            for u in [mp.occlusion_texture, mp.diffuse_texture, mp.metal_roughness_texture].into_iter().flatten() {
                let t = self.white(cgl);
                cgl.shaders[cur].set_uniform_texture(u, t);
            }
        }
        let m = &mut self.materials[mi];
        if m.pushed_cull {
            cgl.pop_cull_face();
            m.pushed_cull = false;
        }
        if m.pushed_cull_facing {
            cgl.pop_cull_face_facing();
            m.pushed_cull_facing = false;
        }
    }
}

/// CGL.Texture.getColorTexture(cgl, r, g, b, a): 8x8 of the given bytes (alpha always 255), nearest, clamp (initFromData
/// with FILTER_NEAREST forces nearest + clamp)
pub(super) fn color_texture(cgl: &Cgl, c: [u8; 4]) -> Rc<crate::texture::Texture> {
    use crate::texture::{Filter, PixelFormat, Texture, Wrap};
    let data: Vec<u8> = (0..64).flat_map(|_| [c[0], c[1], c[2], 255]).collect();
    Texture::new(&cgl.gl, 8, 8, Filter::Nearest, Wrap::ClampToEdge, PixelFormat::Rgba8, Some(&data))
}

impl GltfMaterial {
    /// new GltfMaterial(gltf, json): factors, and the images of its textures (gltf.textures[source] is
    /// created by the first material using it, with the sampler of a baseColorTexture)
    pub(super) fn new(g: &mut Gltf, raw: &serde_json::Value, j: &serde_json::Value, set_gl_states: bool) -> GltfMaterial {
        use crate::texture::{Filter, Wrap};
        let f = |v: Option<&serde_json::Value>| v.and_then(|x| x.as_f64()).map(|x| x as f32);
        let mut m = GltfMaterial {
            diffuse: [1.0; 4],
            metal: 0.0,
            rough: 1.0,
            unlit: 0.0,
            emissive: [0.0; 3],
            emissive_strength: 1.0,
            tex_transform: [1.0, 1.0, 0.0, 0.0],
            double_sided: j.get("doubleSided").and_then(|v| v.as_bool()).unwrap_or(false),
            alpha_blend: j.get("alphaMode").and_then(|v| v.as_str()) == Some("BLEND"),
            tex: [None; 6],
            which_face: 0,
            orig_diffuse: None,
            orig_metal: None,
            orig_rough: None,
            orig_emissive: None,
            orig_emissive_strength: None,
            pushed_depth: false,
            pushed_cull: false,
            pushed_cull_facing: false,
        };
        let ext = j.get("extensions");
        if ext.and_then(|e| e.get("KHR_materials_unlit")).is_some() {
            m.unlit = 1.0;
        }
        if let Some(e) = j.get("emissiveFactor").and_then(|v| v.as_array()) {
            let c = |i: usize| e.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
            m.emissive = [c(0), c(1), c(2)];
        }
        if let Some(s) = f(ext.and_then(|e| e.get("KHR_materials_emissive_strength")).and_then(|e| e.get("emissiveStrength"))) {
            m.emissive_strength = s;
        }
        let textures = raw.get("textures").and_then(|t| t.as_array()).cloned().unwrap_or_default();
        let samplers = raw.get("samplers").and_then(|t| t.as_array()).cloned().unwrap_or_default();
        let tex_for = |g: &mut Gltf, info: &serde_json::Value, with_sampler: bool| -> Option<usize> {
            let ti = info.get("index")?.as_u64()? as usize;
            let mut t = textures.get(ti)?;
            if let Some(b) = t.get("extensions").and_then(|e| e.get("KHR_texture_basisu")) {
                t = b;
            }
            let src = t.get("source")?.as_u64()? as usize;
            if g.texture_requests.len() <= src {
                g.texture_requests.resize(src + 1, None);
            }
            if g.texture_requests[src].is_none() {
                let (mut filter, mut wrap) = (Filter::Mipmap, Wrap::Repeat);
                let sampler = if with_sampler { t.get("sampler").and_then(|s| s.as_u64()).and_then(|s| samplers.get(s as usize)) } else { None };
                if let Some(s) = sampler {
                    match s.get("minFilter").and_then(|v| v.as_u64()) {
                        Some(9984) | Some(9728) => filter = Filter::Nearest,
                        Some(9729) => filter = Filter::Linear,
                        _ => {}
                    }
                    match s.get("wrapS").and_then(|v| v.as_u64()) {
                        // WRAP_CLAMP is undefined in CGL: the texture keeps GL's default (repeat)
                        Some(33071) | Some(10497) => wrap = Wrap::Repeat,
                        Some(33648) => wrap = Wrap::MirroredRepeat,
                        _ => {}
                    }
                }
                g.texture_requests[src] = Some(TextureRequest { filter, wrap });
            }
            Some(src)
        };
        if let Some(lm) = ext.and_then(|e| e.get("CABLES_materials_lightmap")).and_then(|l| l.get("lightMapTexture")) {
            m.tex[3] = tex_for(g, lm, false);
        }
        if let Some(pbr) = j.get("pbrMetallicRoughness") {
            if let Some(c) = pbr.get("baseColorFactor").and_then(|v| v.as_array()) {
                let c = |i: usize| c.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
                m.diffuse = [c(0), c(1), c(2), c(3)];
            }
            m.metal = if pbr.get("metallicFactor").is_some() { f(pbr.get("metallicFactor")).unwrap_or(0.0) } else { 1.0 };
            if let Some(r) = f(pbr.get("roughnessFactor")) {
                m.rough = r;
            }
            if let Some(bt) = pbr.get("baseColorTexture") {
                m.tex[0] = tex_for(g, bt, true);
                if let Some(tt) = bt.get("extensions").and_then(|e| e.get("KHR_texture_transform")) {
                    let v = |k: &str, i: usize| tt.get(k).and_then(|a| a.get(i)).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
                    m.tex_transform = [v("scale", 0), v("scale", 1), v("offset", 0), v("offset", 1)];
                }
            }
            if let Some(mr) = pbr.get("metallicRoughnessTexture") {
                m.tex[1] = tex_for(g, mr, false);
            }
        }
        if let Some(t) = j.get("normalTexture") {
            m.tex[4] = tex_for(g, t, false);
        }
        if let Some(t) = j.get("emissiveTexture") {
            m.tex[5] = tex_for(g, t, false);
        }
        if let Some(t) = j.get("occlusionTexture") {
            m.tex[2] = tex_for(g, t, false);
        }
        if set_gl_states {
            // CULL_MODES[CULL_BACK] = gl.BACK; CULL_MODES[CULL_NONE] is no face
            m.which_face = if m.double_sided { 0 } else { laterna_base_gl::BACK };
        }
        m
    }
}
