//! `Shader`: what CGL.Shader holds (sources, modules, uniforms, defines, attributes) and how ops change it.

use laterna_base_gl::{self as gl, GLint, GLuint};
use super::modules::{Attribute, ShaderModule, Stage};
use super::uniforms::{MatPropUniforms, Uniform, UniformValue};

/// Mirrors CGL.Shader: sources with {{MODULE_*}} placeholders, defines, generated uniforms.
pub struct Shader {
    pub name: String,
    pub(super) vert: String,
    pub(super) frag: String,
    pub(super) modules: Vec<String>,
    pub(super) attributes: Vec<Attribute>,
    pub(super) defines: Vec<(String, String)>,
    pub uniforms: Vec<Uniform>,
    /// shader.glPrimitive: overrides the mesh primitive when set (PointMaterial: POINTS)
    pub prim: Option<gl::GLenum>,
    /// bumped on every compile (shader.lastCompile)
    pub compile_count: u64,
    pub(super) program: Option<GLuint>,
    pub(super) needs_compile: bool,
    pub(super) locs: [GLint; 4], // projMatrix, viewMatrix, modelMatrix, normalMatrix
    pub(super) loc_mv: GLint,    // mvMatrix (deprecated, used when there is no viewMatrix uniform)
    /// Matrix state counters last uploaded (like CGL's getProjectionMatrixStateCount).
    pub(super) p_state: u64,
    pub(super) v_state: u64,
    pub(super) loc_cam_pos: GLint,
    pub compile_error: Option<String>,
    // --- materials: modules, texture stack, wireframe ---
    /// injected modules (shader._modules), in insertion order
    pub(super) mods: Vec<ShaderModule>,
    /// shader.pushTexture stack: (uniform name, texture); bound to units 0.. on bind
    pub(super) textures: Vec<(String, std::rc::Rc<crate::texture::Texture>)>,
    /// shader.wireframe: meshes draw an unindexed copy with attrBarycentric
    pub wireframe: bool,
    /// bumped on every change that needs a recompile (stands in for shader.lastCompile)
    pub version: u64,
    /// shader.uniformColorDiffuse / uniformPbrMetalness / uniformPbrRoughness: the uniforms GltfScene_v4's
    /// "Use Material Properties" overrides (set by the material ops that define them)
    pub gltf_props: [Option<&'static str>; 3],
    /// shader.materialPropUniforms: the uniforms GltfScene_v5's materials bind (by uniform name)
    pub mat_props: Option<MatPropUniforms>,
}

pub type ShaderId = usize;

/// A shader as an object port value (material ops' "Shader" outputs, GltfSetMaterial)
pub struct ShaderHandle(pub ShaderId);

impl Shader {
    pub fn new(name: &str, vert: &str, frag: &str) -> Shader {
        Shader {
            name: name.into(),
            vert: vert.into(),
            frag: frag.into(),
            // CglShader's default module list
            modules: ["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_NORMAL", "MODULE_BEGIN_FRAG", "MODULE_VERTEX_MODELVIEW"].map(String::from).to_vec(),
            attributes: vec![],
            defines: vec![],
            uniforms: vec![],
            prim: None,
            compile_count: 0,
            program: None,
            needs_compile: true,
            locs: [-1; 4],
            loc_mv: -1,
            p_state: u64::MAX,
            v_state: u64::MAX,
            loc_cam_pos: -1,
            compile_error: None,
            mods: vec![],
            textures: vec![],
            wireframe: false,
            version: 0,
            gltf_props: [None; 3],
            mat_props: None,
        }
    }

    // --- materials: shader copies, modules, texture stack ------------------------------------
    /// setWhyCompile: the next bind recompiles
    fn set_why_compile(&mut self) {
        self.needs_compile = true;
        self.version += 1;
    }

    /// shader.copy(): same sources, modules, defines, attributes and uniforms (values copied)
    pub fn copy(&self) -> Shader {
        let mut s = Shader::new(&format!("{} copy", self.name), &self.vert, &self.frag);
        s.modules = self.modules.clone();
        s.mods = self.mods.clone();
        s.defines = self.defines.clone();
        s.attributes = self.attributes.clone();
        s.prim = self.prim;
        s.wireframe = self.wireframe;
        for u in &self.uniforms {
            s.add_uniform(u.stage, &u.name, u.value.clone());
        }
        // materialPropUniforms are copied (uniformColorDiffuse and friends are not)
        s.mat_props = self.mat_props.clone();
        s
    }

    /// shader.addModule(mod): prefix already resolved by the caller (ShaderModifier)
    pub fn add_module(&mut self, m: ShaderModule) {
        self.mods.push(m);
        self.set_why_compile();
    }

    pub fn has_uniform(&self, name: &str) -> bool {
        self.uniforms.iter().any(|u| u.name == name)
    }

    pub fn uniform_value(&self, name: &str) -> Option<&UniformValue> {
        self.uniforms.iter().find(|u| u.name == name).map(|u| &u.value)
    }

    /// shader.removeUniform(name)
    pub fn remove_uniform(&mut self, name: &str) {
        self.uniforms.retain(|u| u.name != name);
        self.set_why_compile();
    }

    pub fn has_define(&self, name: &str) -> bool {
        self.defines.iter().any(|(n, _)| n == name)
    }

    /// shader.pushTexture(uniform, tex): bound to unit <stack index> when the shader binds
    pub fn push_texture(&mut self, uniform: &str, tex: std::rc::Rc<crate::texture::Texture>) {
        self.textures.push((uniform.into(), tex));
    }

    /// shader.setUniformTexture(uni, tex): replaces the texture pushed for that uniform (nothing when none was)
    pub fn set_uniform_texture(&mut self, uniform: &str, tex: std::rc::Rc<crate::texture::Texture>) {
        if let Some(t) = self.textures.iter_mut().find(|(n, _)| n == uniform) {
            t.1 = tex;
        }
    }

    /// uniform.isValidLoc(): the uniform is active in the compiled program
    pub fn uniform_valid_loc(&self, name: &str) -> bool {
        self.program.is_some() && !self.needs_compile && self.uniforms.iter().any(|u| u.name == name && u.loc >= 0)
    }

    /// shader.popTextures()
    pub fn pop_textures(&mut self) {
        self.textures.clear();
    }

    /// the texture stack, as copyUniformValues copies it into a modified copy
    pub fn texture_stack(&self) -> Vec<(String, std::rc::Rc<crate::texture::Texture>)> {
        self.textures.clone()
    }

    pub fn add_attribute(&mut self, ty: &'static str, name: &'static str, name_frag: Option<&'static str>) {
        self.attributes.push(Attribute { ty, name, name_frag });
        self.set_why_compile();
    }

    pub fn add_uniform(&mut self, stage: Stage, name: &str, value: UniformValue) {
        self.uniforms.push(Uniform { name: name.into(), stage, value, loc: -1, uploaded: None });
        self.set_why_compile();
    }

    pub fn set_uniform(&mut self, name: &str, value: UniformValue) {
        if let Some(u) = self.uniforms.iter_mut().find(|u| u.name == name) {
            u.value = value;
        }
    }

    pub fn toggle_define(&mut self, name: &str, on: bool) {
        let has = self.defines.iter().any(|(n, _)| n == name);
        if on && !has {
            self.defines.push((name.into(), String::new()));
            self.set_why_compile();
        } else if !on && has {
            self.defines.retain(|(n, _)| n != name);
            self.set_why_compile();
        }
    }

    pub(super) fn glsl_type(v: &UniformValue) -> &'static str {
        match v {
            UniformValue::F1(_) => "float",
            UniformValue::F2(_) => "vec2",
            UniformValue::F3(_) => "vec3",
            UniformValue::F4(_) => "vec4",
            UniformValue::Tex(_) => "sampler2D",
            UniformValue::Bool(_) => "bool",
            UniformValue::I1(_) => "int",
            UniformValue::I2(_) => "ivec2",
            UniformValue::FArr(_) => "float",
            UniformValue::M4Arr(_) => "mat4",
        }
    }

    /// shader.define(name, value): adds or replaces
    pub fn define(&mut self, name: &str, value: &str) {
        if let Some(d) = self.defines.iter_mut().find(|(n, _)| n == name) {
            if d.1 != value {
                d.1 = value.into();
                self.set_why_compile();
            }
        } else {
            self.defines.push((name.into(), value.into()));
            self.set_why_compile();
        }
    }

    /// shader.removeModule for every module with this prefix (one module group)
    pub fn remove_modules(&mut self, prefix: &str) {
        let n = self.mods.len();
        self.mods.retain(|m| m.prefix != prefix);
        if self.mods.len() != n {
            self.set_why_compile();
        }
    }

    pub fn needs_compile(&self) -> bool {
        self.needs_compile
    }

    pub fn set_modules(&mut self, modules: &[&str]) {
        self.modules = modules.iter().map(|m| m.to_string()).collect();
        self.set_why_compile();
    }

    // --- lights ---
    /// shader.setSource(vert, frag): new sources, recompiled on the next bind
    pub fn set_source(&mut self, vert: &str, frag: &str) {
        self.vert = vert.into();
        self.frag = frag.into();
        self.set_why_compile();
    }

    /// `new CGL.Uniform(shader, type, name, value)` for a name that may already exist: the
    /// newest uniform of a name is the one that ends up on the program, so this replaces the value.
    pub fn set_or_add_uniform(&mut self, name: &str, value: UniformValue) {
        if self.has_uniform(name) {
            self.set_uniform(name, value);
        } else {
            self.add_uniform(Stage::Undeclared, name, value);
        }
    }
}
