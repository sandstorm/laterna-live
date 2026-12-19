//! CGL.Shader: sources, modules, defines, uniforms and textures; programs compiled once per source
//! pair and shared between contexts (`ProgramCache`); the context's shader stack.

use super::*;
use laterna_base_gl::{self as gl, Gl, GLint, GLuint};
use crate::glm::{self, Mat4};
use std::ffi::CString;

/// CGL shader library snippets (generated from cables by tools/vendor-shaders.ts).
const SHADER_LIBS: [(&str, &str); 5] = [
    ("CGL.BLENDMODES3", shader!("lib/blendmodes3.glsl")),
    ("CGL.BLENDMODES", shader!("lib/blendmodes.glsl")),
    ("CGL.LUMINANCE", shader!("lib/luminance.glsl")),
    // cgl_shader_lib.js "CGL.RANDOM_TEX" (the texture is bound to unit 7 by the ops that use it)
    ("CGL.RANDOM_TEX", "\nUNI sampler2D CGLRNDTEX;\nfloat cgl_random(vec2 co)\n{\n    return texture(CGLRNDTEX,co*5711.0).r;\n}\nvec3 cgl_random3(vec2 co)\n{\n    return texture(CGLRNDTEX,co*5711.0).rgb;\n}"),
    // cgl_shader_lib.js "CGL.RANDOM_OLD"
    ("CGL.RANDOM_OLD", "\nfloat cgl_random(vec2 co)\n{\n    return fract(sin(dot(co.xy ,vec2(12.9898,4.1414))) * 432758.5453);\n}\nvec3 cgl_random3(vec2 co)\n{\n    return vec3( cgl_random(co),cgl_random(co+0.5711),cgl_random(co+1.5711));\n}"),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Stage {
    Frag,
    Vert,
    /// `new CGL.Uniform(shader, ...)` without a shader type: set and uploaded, but never
    /// declared by the shader (the source declares it, e.g. `UNI float minR,maxR;`)
    Undeclared,
    /// addUniformBoth: declared in both stages
    Both,
}

#[derive(Clone)]
pub struct Attribute {
    pub ty: &'static str,
    pub name: &'static str,
    pub name_frag: Option<&'static str>,
}

#[derive(Clone, PartialEq)]
pub enum UniformValue {
    F1(f32),
    F2([f32; 2]),
    F3([f32; 3]),
    F4([f32; 4]),
    /// sampler2D: texture unit
    Tex(i32),
    Bool(bool),
    I1(i32),
    /// "2i": ivec2
    I2([i32; 2]),
    /// "f[]": float array (declared by the shader source itself)
    FArr(Vec<f32>),
    /// "m4[]": mat4 array, 16 floats each (declared by the shader source itself)
    M4Arr(Vec<f32>),
}

/// A shader module (CGL.Shader.addModule): code injected at a {{MODULE_*}} slot, with `MOD_`
/// and `{{mod}}` replaced by the module group's prefix. See shadermod.rs.
#[derive(Clone, Default)]
pub struct ShaderModule {
    pub title: String,
    /// the slot, e.g. "MODULE_VERTEX_POSITION"
    pub name: String,
    pub priority: i32,
    pub prefix: String,
    pub src_head_vert: String,
    pub src_body_vert: String,
    pub src_head_frag: String,
    pub src_body_frag: String,
}

pub struct Uniform {
    pub name: String,
    pub stage: Stage,
    pub value: UniformValue,
    loc: GLint,
    uploaded: Option<UniformValue>,
}

/// Mirrors CGL.Shader: sources with {{MODULE_*}} placeholders, defines, generated uniforms.
pub struct Shader {
    pub name: String,
    vert: String,
    frag: String,
    modules: Vec<String>,
    attributes: Vec<Attribute>,
    defines: Vec<(String, String)>,
    pub uniforms: Vec<Uniform>,
    /// shader.glPrimitive: overrides the mesh primitive when set (PointMaterial: POINTS)
    pub prim: Option<gl::GLenum>,
    /// bumped on every compile (shader.lastCompile)
    pub compile_count: u64,
    program: Option<GLuint>,
    needs_compile: bool,
    locs: [GLint; 4], // projMatrix, viewMatrix, modelMatrix, normalMatrix
    loc_mv: GLint,    // mvMatrix (deprecated, used when there is no viewMatrix uniform)
    /// Matrix state counters last uploaded (like CGL's getProjectionMatrixStateCount).
    p_state: u64,
    v_state: u64,
    loc_cam_pos: GLint,
    pub compile_error: Option<String>,
    // --- materials: modules, texture stack, wireframe ---
    /// injected modules (shader._modules), in insertion order
    mods: Vec<ShaderModule>,
    /// shader.pushTexture stack: (uniform name, texture); bound to units 0.. on bind
    textures: Vec<(String, std::rc::Rc<crate::texture::Texture>)>,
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

/// shader.materialPropUniforms (GltfScene_v5 GltfMaterial.bind)
#[derive(Clone, Default)]
pub struct MatPropUniforms {
    pub diffuse_color: Option<&'static str>,
    pub pbr_metalness: Option<&'static str>,
    pub pbr_roughness: Option<&'static str>,
    pub diffuse_texture: Option<&'static str>,
    pub metal_roughness_texture: Option<&'static str>,
    pub occlusion_texture: Option<&'static str>,
    pub lightmap_texture: Option<&'static str>,
    pub normal_texture: Option<&'static str>,
    pub emission_texture: Option<&'static str>,
    pub emissive_color: Option<&'static str>,
    pub emissive_strength: Option<&'static str>,
    pub unlit: Option<&'static str>,
    pub tex_transform: Option<&'static str>,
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

    fn glsl_type(v: &UniformValue) -> &'static str {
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

    /// Final GLSL ES 3.00 sources, assembled like CGL.Shader.compile().
    pub fn assemble(&self) -> (String, String) {
        let nl = "\n";
        let header = |stage: &str| {
            format!("#version 300 es\n// \n// {} shader {}\n// \nprecision highp float;\nprecision highp sampler2D;\n\n#define WEBGL2\n#define texture2D texture\n#define UNI uniform\n#define IN in\n#define OUT out\n", stage, self.name)
        };
        let mut vs = header("vertex");
        let mut fs = header("fragment") + "{{DRAWBUFFER}}\n";
        vs += "\n// active mods: --------------- \n";
        fs += "\n// active mods: --------------- \n// no mods used...\n// no mods used...\n";

        let mut defines = String::new();
        if !self.defines.is_empty() {
            defines += "\n// cgl generated\n";
            for (k, v) in &self.defines {
                defines += &format!("#define {} {}{}", k, v, nl);
            }
        }
        // compile(): hasTextureUniforms() adds HAS_TEXTURES (some ops also define it themselves)
        if self.uniforms.iter().any(|u| matches!(u.value, UniformValue::Tex(_))) && !self.has_define("HAS_TEXTURES") {
            defines += "#define HAS_TEXTURES\n";
        }
        let mut uni_v = String::from("\n// cgl generated\n");
        let mut uni_f = String::from("\n// cgl generated\n");
        for (i, u) in self.uniforms.iter().enumerate().filter(|(_, u)| u.stage != Stage::Undeclared) {
            // compile() drops all but the last uniform of a name
            if self.uniforms[i + 1..].iter().any(|o| o.name == u.name) {
                continue;
            }
            let decl = format!("UNI {} {}", Self::glsl_type(&u.value), u.name);
            let raw = format!("uniform {} {}", Self::glsl_type(&u.value), u.name);
            if u.stage != Stage::Vert && !self.frag.contains(&decl) && !self.frag.contains(&raw) {
                uni_f += &format!("{};\n", decl);
            }
            if u.stage != Stage::Frag && !self.vert.contains(&decl) && !self.vert.contains(&raw) {
                uni_v += &format!("{};\n", decl);
            }
        }
        vs = vs + &defines + &uni_v + "\n// -- \n" + &self.vert;
        fs = fs + &defines + &uni_f + "\n// -- \n" + &self.frag;

        // Attributes go into the head, the frag-forwarding assignment into the first module slot.
        let (mut head_v, mut head_f, mut first_body) = (String::new(), String::new(), String::new());
        for a in &self.attributes {
            head_v += &format!("#define ATTRIB_{}\nIN {} {};\n", a.name, a.ty, a.name);
            if let Some(nf) = a.name_frag {
                head_v += &format!("#define ATTRIB_{}\nOUT {} {};\n", nf, a.ty, nf);
                first_body += &format!("\n{}={};", nf, a.name);
                head_f += &format!("#define ATTRIB_{}\nIN {} {};\n", nf, a.ty, nf);
            }
        }
        // modules sorted by priority (stable, like Array.sort), injected slot by slot
        let mut mods: Vec<&ShaderModule> = self.mods.iter().collect();
        mods.sort_by_key(|m| m.priority);
        for (i, slot) in self.modules.iter().enumerate() {
            let mut body_v = if i == 0 { first_body.clone() } else { String::new() };
            let mut body_f = String::new();
            for (j, m) in mods.iter().enumerate().filter(|(_, m)| &m.name == slot) {
                let head = format!("\n//---- MOD: group:{}: idx:{} - prfx:{} - {} ------\n", m.prefix.trim_start_matches("mod").trim_end_matches('_'), j, m.prefix, m.title);
                head_v += &head;
                head_f += &head;
                let title = format!("\n\n//---- MOD: {} / {} ------\n", m.title, m.priority);
                body_v += &title;
                body_f += &title;
                head_v += &m.src_head_vert;
                head_f += &m.src_head_frag;
                body_v += &m.src_body_vert;
                body_f += &m.src_body_frag;
                head_v += "\n//---- end mod ------\n";
                head_f += "\n//---- end mod ------\n";
                body_v += "\n//---- end mod ------\n";
                body_f += "\n//---- end mod ------\n";
                for s in [&mut body_v, &mut body_f, &mut head_v, &mut head_f] {
                    *s = s.replace("{{mod}}", &m.prefix).replace("MOD_", &m.prefix);
                }
            }
            vs = vs.replacen(&format!("{{{{{}}}}}", slot), &body_v, 1);
            fs = fs.replacen(&format!("{{{{{}}}}}", slot), &body_f, 1);
        }
        vs = vs.replacen("{{MODULES_HEAD}}", &head_v, 1);
        fs = fs.replacen("{{MODULES_HEAD}}", &head_f, 1);
        // shader libs ({{CGL.BLENDMODES3}} etc.), as Shader._addLibs
        for (id, src) in SHADER_LIBS {
            vs = vs.replacen(&format!("{{{{{}}}}}", id), src, 1);
            fs = fs.replacen(&format!("{{{{{}}}}}", id), src, 1);
        }
        fs = fs.replacen("{{DRAWBUFFER}}", "out vec4 outColor;\n#define gl_FragColor outColor\n", 1);
        (vs, fs)
    }

    fn compile(&mut self, gl: &Gl, cache: &mut ProgramCache) {
        self.compile_count += 1;
        let (vs, fs) = self.assemble();
        // Many ops build identical shaders (e.g. one BasicMaterial per object). Like the
        // browser's program cache, link each distinct source pair only once.
        if let Some(&p) = cache.get(&(vs.clone(), fs.clone())) {
            self.program = Some(p);
            self.lookup_locations(gl, p);
            self.needs_compile = false;
            return;
        }
        gl::let_others();
        unsafe {
            let compile = |kind, src: &str| -> Result<GLuint, String> {
                let s = (gl.CreateShader)(kind);
                let c = CString::new(src).map_err(|e| e.to_string())?;
                (gl.ShaderSource)(s, 1, &c.as_ptr(), std::ptr::null());
                (gl.CompileShader)(s);
                let mut ok = 0;
                (gl.GetShaderiv)(s, gl::COMPILE_STATUS, &mut ok);
                if ok == 0 {
                    let mut log = vec![0u8; 4096];
                    let mut len = 0;
                    (gl.GetShaderInfoLog)(s, 4096, &mut len, log.as_mut_ptr() as *mut _);
                    (gl.DeleteShader)(s);
                    return Err(String::from_utf8_lossy(&log[..len as usize]).into_owned());
                }
                Ok(s)
            };
            let result = compile(gl::VERTEX_SHADER, &vs).and_then(|v| match compile(gl::FRAGMENT_SHADER, &fs) {
                Ok(f) => Ok((v, f)),
                Err(e) => {
                    (gl.DeleteShader)(v);
                    Err(e)
                }
            });
            let (v, f) = match result {
                Ok(x) => x,
                Err(e) => {
                    self.compile_error = Some(format!("shader {}: {}", self.name, e));
                    self.needs_compile = false;
                    return;
                }
            };
            let p = (gl.CreateProgram)();
            (gl.AttachShader)(p, v);
            (gl.AttachShader)(p, f);
            for (a, slot) in ATTRIBUTES.iter() {
                let c = CString::new(*a).unwrap();
                (gl.BindAttribLocation)(p, *slot, c.as_ptr());
            }
            (gl.LinkProgram)(p);
            let mut ok = 0;
            (gl.GetProgramiv)(p, gl::LINK_STATUS, &mut ok);
            if ok == 0 {
                let mut log = vec![0u8; 4096];
                let mut len = 0;
                (gl.GetProgramInfoLog)(p, 4096, &mut len, log.as_mut_ptr() as *mut _);
                self.compile_error = Some(format!("shader {} link: {}", self.name, String::from_utf8_lossy(&log[..len as usize])));
            }
            (gl.DeleteShader)(v);
            (gl.DeleteShader)(f);
            cache.insert((vs, fs), p);
            self.program = Some(p);
            self.lookup_locations(gl, p);
            self.needs_compile = false;
        }
    }

    fn lookup_locations(&mut self, gl: &Gl, p: GLuint) {
        let loc = |n: &str| unsafe { (gl.GetUniformLocation)(p, CString::new(n).unwrap().as_ptr()) };
        self.locs = [loc("projMatrix"), loc("viewMatrix"), loc("modelMatrix"), loc("normalMatrix")];
        self.loc_cam_pos = loc("camPos");
        self.loc_mv = loc("mvMatrix");
        for u in &mut self.uniforms {
            u.loc = loc(&u.name);
            u.uploaded = None;
        }
        self.p_state = u64::MAX;
        self.v_state = u64::MAX;
    }

    /// shader.bind(): program, changed uniforms, matrices. Like CGL, the projection and view
    /// matrices are only uploaded when their state counter changed; the model matrix always.
    pub(super) fn bind(&mut self, id: ShaderId, gl: &Gl, st: &mut GlState, cache: &mut ProgramCache, p: &Mat4, v: &Mat4, m: &Mat4) -> bool {
        if self.needs_compile {
            self.compile(gl, cache);
        }
        let Some(prog) = self.program else { return false };
        // Programs are shared between shaders with identical source, so uniform values on the
        // program may belong to another shader: re-upload everything when the owner changes.
        if st.uniform_owner.get(&prog) != Some(&id) {
            st.uniform_owner.insert(prog, id);
            for u in &mut self.uniforms {
                u.uploaded = None;
            }
            self.p_state = u64::MAX;
            self.v_state = u64::MAX;
        }
        unsafe {
            if st.program != prog {
                (gl.UseProgram)(prog);
                st.program = prog;
            }
            for u in &mut self.uniforms {
                if u.loc < 0 || u.uploaded.as_ref() == Some(&u.value) {
                    continue;
                }
                match &u.value {
                    UniformValue::F1(x) => (gl.Uniform1f)(u.loc, *x),
                    UniformValue::F2(c) => (gl.Uniform2f)(u.loc, c[0], c[1]),
                    UniformValue::F3(c) => (gl.Uniform3f)(u.loc, c[0], c[1], c[2]),
                    UniformValue::F4(c) => (gl.Uniform4f)(u.loc, c[0], c[1], c[2], c[3]),
                    UniformValue::Tex(i) | UniformValue::I1(i) => (gl.Uniform1i)(u.loc, *i),
                    UniformValue::Bool(b) => (gl.Uniform1i)(u.loc, *b as i32),
                    UniformValue::I2(c) => (gl.Uniform2i)(u.loc, c[0], c[1]),
                    UniformValue::FArr(v) => {
                        if !v.is_empty() {
                            (gl.Uniform1fv)(u.loc, v.len() as i32, v.as_ptr())
                        }
                    }
                    UniformValue::M4Arr(v) => {
                        if v.len() >= 16 {
                            (gl.UniformMatrix4fv)(u.loc, (v.len() / 16) as i32, 0, v.as_ptr())
                        }
                    }
                }
                u.uploaded = Some(u.value.clone());
            }
            if self.locs[0] >= 0 && self.p_state != st.p_state {
                (gl.UniformMatrix4fv)(self.locs[0], 1, 0, p.as_ptr());
                self.p_state = st.p_state;
            }
            if self.locs[1] >= 0 && self.v_state != st.v_state {
                (gl.UniformMatrix4fv)(self.locs[1], 1, 0, v.as_ptr());
                self.v_state = st.v_state;
            }
            if self.locs[2] >= 0 {
                (gl.UniformMatrix4fv)(self.locs[2], 1, 0, m.as_ptr());
            }
            if self.locs[1] < 0 && self.loc_mv >= 0 {
                let mv = glm::multiply(v, m);
                (gl.UniformMatrix4fv)(self.loc_mv, 1, 0, mv.as_ptr());
            }
            if self.locs[3] >= 0 {
                let n = glm::transpose(&glm::invert(m).unwrap_or(glm::identity()));
                (gl.UniformMatrix4fv)(self.locs[3], 1, 0, n.as_ptr());
            }
            if self.loc_cam_pos >= 0 {
                let inv = glm::invert(v).unwrap_or(glm::identity());
                (gl.Uniform3f)(self.loc_cam_pos, inv[12], inv[13], inv[14]);
            }
            // _bindTextures: unit i for stack entry i. The sampler value is only set here, so
            // (as in cables) it is uploaded with the next bind.
            for (i, (name, tex)) in self.textures.iter().enumerate() {
                if let Some(u) = self.uniforms.iter_mut().find(|u| &u.name == name) {
                    u.value = UniformValue::Tex(i as i32);
                }
                (gl.ActiveTexture)(gl::TEXTURE0 + i as u32);
                (gl.BindTexture)(tex.target, tex.tex);
            }
        }
        true
    }
}

pub type ProgramCache = std::collections::HashMap<(String, String), GLuint>;

impl Cgl {
    pub fn add_shader(&mut self, s: Shader) -> ShaderId {
        self.shaders.push(s);
        self.shaders.len() - 1
    }

    pub fn push_shader(&mut self, s: ShaderId) {
        self.shader_stack.push(s);
    }
    pub fn pop_shader(&mut self) {
        self.shader_stack.pop();
    }
    /// cgl.getDefaultShader()
    pub fn default_shader(&self) -> ShaderId {
        self.simple_shader
    }
    pub fn current_shader(&self) -> ShaderId {
        *self.shader_stack.last().unwrap_or(&self.simple_shader)
    }
}

// ---------------------------------------------------------------------------------------------
// Shader modules (shader.addModule); CGL.ShaderModifier is in shadermod.rs

impl Cgl {
    /// shader.compile() outside of a draw (ShaderModifier compiles the original before copying)
    pub fn compile_shader(&mut self, id: ShaderId) {
        let s = &mut self.shaders[id];
        s.compile(&self.gl, &mut self.programs);
        if let Some(e) = s.compile_error.take() {
            self.errors.push(e);
        }
    }
}
