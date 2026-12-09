//! Native counterpart of cables' CGL: render state, matrix stacks, shaders and meshes.
//! Behaviour follows src/corelibs/cg + cgl in the cables repository.

use crate::gl::{self, Gl, GLint, GLuint};
use crate::glm::{self, Mat4, Vec3};
use std::ffi::{c_void, CString};

// ---------------------------------------------------------------------------------------------
// Geometry and meshes

/// Same fields as CG.Geometry (flat arrays).
#[derive(Default, Clone)]
pub struct Geometry {
    pub vertices: Vec<f32>,
    pub tex_coords: Vec<f32>,
    pub normals: Vec<f32>,
    pub tangents: Vec<f32>,
    pub bitangents: Vec<f32>,
    pub indices: Vec<u32>,
}

impl Geometry {
    /// CG.Geometry.buildFromFaces: one vertex per face corner, indices in order.
    pub fn from_faces(faces: &[[f32; 3]]) -> Geometry {
        let mut g = Geometry::default();
        for (i, f) in faces.iter().enumerate() {
            g.vertices.extend_from_slice(f);
            g.indices.push(i as u32);
        }
        g
    }

    /// CG.Geometry.mapTexCoords2d: planar mapping of x/y into 0..1 over the bounding box.
    pub fn map_tex_coords_2d(&mut self) {
        let n = self.vertices.len() / 3;
        let (mut minx, mut miny, mut maxx, mut maxy) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for i in 0..n {
            minx = minx.min(self.vertices[i * 3]);
            maxx = maxx.max(self.vertices[i * 3]);
            miny = miny.min(self.vertices[i * 3 + 1]);
            maxy = maxy.max(self.vertices[i * 3 + 1]);
        }
        self.tex_coords = Vec::with_capacity(n * 2);
        for i in 0..n {
            self.tex_coords.push((self.vertices[i * 3] - minx) / (maxx - minx));
            self.tex_coords.push(1.0 - (self.vertices[i * 3 + 1] - miny) / (maxy - miny));
        }
    }
}

/// Fixed attribute slots, bound by name before linking each program.
/// instMat is a mat4 and takes slots 6..9.
/// GLES has 16 slots, so attributes that never meet in one program share a slot: instColor /
/// instTexCoords (MeshInstancer) with the TextMesh attributes attrTexOffsets / attrTexSize.
const ATTRIBUTES: [(&str, GLuint); 15] = [
    ("vPosition", 0), ("attrTexCoord", 1), ("attrVertNormal", 2), ("attrVertIndex", 3), ("attrTangent", 4), ("attrBiTangent", 5),
    ("instMat", 6), ("attrTexOffsets", 10), ("attrTexSize", 11), ("attrTexPos", 12), ("instanceIndex", 13),
    ("instColor", 10), ("instTexCoords", 11), ("attrPointSize", 14), ("attrVertColor", 15),
];

/// Attribute slot for instanced data, by cables attribute name.
pub fn attribute_slot(name: &str) -> Option<GLuint> {
    ATTRIBUTES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

pub struct Mesh {
    vao: GLuint,
    buffers: Vec<GLuint>,
    count: i32,
    indexed: bool,
    /// mesh.setNumInstances: 0 = not instanced
    pub instances: i32,
    instance_buffers: Vec<(GLuint, GLuint)>, // (slot, buffer), also extra per-vertex attributes
    /// mesh._glPrimitive (e.g. POINTS for point clouds); the shader's glPrimitive wins
    pub prim: Option<gl::GLenum>,
}

impl Mesh {
    pub fn new(gl: &Gl, g: &Geometry) -> Mesh {
        let mut vao = 0;
        let mut buffers = Vec::new();
        let n = g.vertices.len() / 3;
        let vertex_index: Vec<f32> = (0..n).map(|i| i as f32).collect();
        unsafe {
            (gl.GenVertexArrays)(1, &mut vao);
            (gl.BindVertexArray)(vao);
            let attrs: [(&[f32], i32); 6] = [(&g.vertices, 3), (&g.tex_coords, 2), (&g.normals, 3), (&vertex_index, 1), (&g.tangents, 3), (&g.bitangents, 3)];
            for (slot, (data, size)) in attrs.iter().enumerate() {
                if data.len() < n * *size as usize || n == 0 {
                    (gl.DisableVertexAttribArray)(slot as GLuint);
                    continue;
                }
                let mut b = 0;
                (gl.GenBuffers)(1, &mut b);
                (gl.BindBuffer)(gl::ARRAY_BUFFER, b);
                (gl.BufferData)(gl::ARRAY_BUFFER, (data.len() * 4) as isize, data.as_ptr() as *const c_void, gl::STATIC_DRAW);
                (gl.EnableVertexAttribArray)(slot as GLuint);
                (gl.VertexAttribPointer)(slot as GLuint, *size, gl::FLOAT, 0, 0, std::ptr::null());
                buffers.push(b);
            }
            let indexed = !g.indices.is_empty();
            if indexed {
                let mut b = 0;
                (gl.GenBuffers)(1, &mut b);
                (gl.BindBuffer)(gl::ELEMENT_ARRAY_BUFFER, b);
                (gl.BufferData)(gl::ELEMENT_ARRAY_BUFFER, (g.indices.len() * 4) as isize, g.indices.as_ptr() as *const c_void, gl::STATIC_DRAW);
                buffers.push(b);
            }
            (gl.BindVertexArray)(0);
            Mesh { vao, buffers, count: if indexed { g.indices.len() as i32 } else { n as i32 }, indexed, instances: 0, instance_buffers: vec![], prim: None }
        }
    }

    /// mesh.setAttribute(name, data, itemSize, {instanced: true}); itemSize 16 = mat4
    pub fn set_instanced(&mut self, gl: &Gl, slot: GLuint, data: &[f32], item_size: i32) {
        self.attribute(gl, slot, data, item_size, 1);
    }

    /// mesh.setAttribute(name, data, itemSize) for a per-vertex attribute outside the geometry
    /// basics (vertex colours, point sizes). Empty data disables the slot (the shader then reads
    /// the default attribute value, as when cables has no such attribute).
    pub fn set_vertex_attribute(&mut self, gl: &Gl, slot: GLuint, data: &[f32], item_size: i32) {
        if data.is_empty() {
            unsafe {
                (gl.BindVertexArray)(self.vao);
                (gl.DisableVertexAttribArray)(slot);
                (gl.BindVertexArray)(0);
            }
            return;
        }
        self.attribute(gl, slot, data, item_size, 0);
    }

    /// Number of indices (indexed) or vertices drawn: mesh.setNumIndices / setNumVertices
    pub fn count(&self) -> i32 {
        self.count
    }
    pub fn set_count(&mut self, n: i32) {
        self.count = n.max(0);
    }
    pub fn indexed(&self) -> bool {
        self.indexed
    }

    fn attribute(&mut self, gl: &Gl, slot: GLuint, data: &[f32], item_size: i32, divisor: GLuint) {
        unsafe {
            (gl.BindVertexArray)(self.vao);
            let buf = match self.instance_buffers.iter().find(|(s, _)| *s == slot) {
                Some((_, b)) => *b,
                None => {
                    let mut b = 0;
                    (gl.GenBuffers)(1, &mut b);
                    self.instance_buffers.push((slot, b));
                    self.buffers.push(b);
                    b
                }
            };
            (gl.BindBuffer)(gl::ARRAY_BUFFER, buf);
            (gl.BufferData)(gl::ARRAY_BUFFER, (data.len() * 4) as isize, data.as_ptr() as *const c_void, gl::STATIC_DRAW);
            let columns = if item_size == 16 { 4 } else { 1 };
            let size = if item_size == 16 { 4 } else { item_size };
            for c in 0..columns {
                let s = slot + c as GLuint;
                (gl.EnableVertexAttribArray)(s);
                (gl.VertexAttribPointer)(s, size, gl::FLOAT, 0, item_size * 4, (c * 16) as *const c_void);
                (gl.VertexAttribDivisor)(s, divisor);
            }
            (gl.BindVertexArray)(0);
        }
    }

    pub fn dispose(&mut self, gl: &Gl) {
        unsafe {
            (gl.DeleteBuffers)(self.buffers.len() as i32, self.buffers.as_ptr());
            (gl.DeleteVertexArrays)(1, &self.vao);
        }
        self.buffers.clear();
    }
}

// ---------------------------------------------------------------------------------------------
// Shaders

/// CGL shader library snippets (generated from cables by tools/vendor-shaders.ts).
const SHADER_LIBS: [(&str, &str); 3] = [
    ("CGL.BLENDMODES3", include_str!("../shaders/lib/blendmodes3.glsl")),
    ("CGL.BLENDMODES", include_str!("../shaders/lib/blendmodes.glsl")),
    ("CGL.LUMINANCE", include_str!("../shaders/lib/luminance.glsl")),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Stage {
    Frag,
    Vert,
    /// `new CGL.Uniform(shader, ...)` without a shader type: set and uploaded, but never
    /// declared by the shader (the source declares it, e.g. `UNI float minR,maxR;`)
    Undeclared,
}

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
    /// shader modules added by ops (CGL.ShaderModifier / shader.addModule)
    mods: Vec<ShaderModule>,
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
}

pub type ShaderId = usize;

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
            mods: vec![],
            compile_count: 0,
            program: None,
            needs_compile: true,
            locs: [-1; 4],
            loc_mv: -1,
            p_state: u64::MAX,
            v_state: u64::MAX,
            loc_cam_pos: -1,
            compile_error: None,
        }
    }

    pub fn add_attribute(&mut self, ty: &'static str, name: &'static str, name_frag: Option<&'static str>) {
        self.attributes.push(Attribute { ty, name, name_frag });
        self.needs_compile = true;
    }

    pub fn add_uniform(&mut self, stage: Stage, name: &str, value: UniformValue) {
        self.uniforms.push(Uniform { name: name.into(), stage, value, loc: -1, uploaded: None });
        self.needs_compile = true;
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
            self.needs_compile = true;
        } else if !on && has {
            self.defines.retain(|(n, _)| n != name);
            self.needs_compile = true;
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
        }
    }

    /// shader.define(name, value): adds or replaces
    pub fn define(&mut self, name: &str, value: &str) {
        if let Some(d) = self.defines.iter_mut().find(|(n, _)| n == name) {
            if d.1 != value {
                d.1 = value.into();
                self.needs_compile = true;
            }
        } else {
            self.defines.push((name.into(), value.into()));
            self.needs_compile = true;
        }
    }

    /// shader.addModule(mod): the module's prefix must already be set
    pub fn add_module(&mut self, m: ShaderModule) {
        self.mods.push(m);
        self.needs_compile = true;
    }

    /// shader.removeModule for every module with this prefix (one module group)
    pub fn remove_modules(&mut self, prefix: &str) {
        let n = self.mods.len();
        self.mods.retain(|m| m.prefix != prefix);
        if self.mods.len() != n {
            self.needs_compile = true;
        }
    }

    pub fn has_define(&self, name: &str) -> bool {
        self.defines.iter().any(|(n, _)| n == name)
    }

    pub fn remove_uniform(&mut self, name: &str) {
        let n = self.uniforms.len();
        self.uniforms.retain(|u| u.name != name);
        if self.uniforms.len() != n {
            self.needs_compile = true;
        }
    }

    pub fn needs_compile(&self) -> bool {
        self.needs_compile
    }

    /// shader.copy(): same sources, modules, defines, attributes, uniforms (with values), primitive
    pub fn copy(&self) -> Shader {
        let mut s = Shader::new(&format!("{} copy", self.name), &self.vert, &self.frag);
        s.modules = self.modules.clone();
        s.mods = self.mods.clone();
        s.defines = self.defines.clone();
        s.attributes = self.attributes.iter().map(|a| Attribute { ty: a.ty, name: a.name, name_frag: a.name_frag }).collect();
        s.uniforms = self.uniforms.iter().map(|u| Uniform { name: u.name.clone(), stage: u.stage, value: u.value.clone(), loc: -1, uploaded: None }).collect();
        s.prim = self.prim;
        s
    }

    pub fn set_modules(&mut self, modules: &[&str]) {
        self.modules = modules.iter().map(|m| m.to_string()).collect();
        self.needs_compile = true;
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
        let mut uni_v = String::from("\n// cgl generated\n");
        let mut uni_f = String::from("\n// cgl generated\n");
        for u in self.uniforms.iter().filter(|u| u.stage != Stage::Undeclared) {
            let decl = format!("UNI {} {}", Self::glsl_type(&u.value), u.name);
            let src = if u.stage == Stage::Frag { &self.frag } else { &self.vert };
            if !src.contains(&decl) && !src.contains(&format!("uniform {} {}", Self::glsl_type(&u.value), u.name)) {
                if u.stage == Stage::Frag { uni_f += &format!("{};\n", decl) } else { uni_v += &format!("{};\n", decl) }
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
        // modules (shader.addModule), sorted by priority, MOD_ / {{mod}} replaced by the prefix
        let mut mods: Vec<&ShaderModule> = self.mods.iter().collect();
        mods.sort_by_key(|m| m.priority);
        for (i, m) in self.modules.iter().enumerate() {
            let mut body_v = if i == 0 { first_body.clone() } else { String::new() };
            let mut body_f = String::new();
            for md in mods.iter().filter(|md| &md.name == m) {
                let p = |src: &str| src.replace("{{mod}}", &md.prefix).replace("MOD_", &md.prefix);
                head_v += &p(&format!("\n{}\n", md.head_vert));
                head_f += &p(&format!("\n{}\n", md.head_frag));
                body_v += &p(&format!("\n{}\n", md.body_vert));
                body_f += &p(&format!("\n{}\n", md.body_frag));
            }
            vs = vs.replacen(&format!("{{{{{}}}}}", m), &body_v, 1);
            fs = fs.replacen(&format!("{{{{{}}}}}", m), &body_f, 1);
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
        unsafe {
            let compile = |kind, src: &str| -> Result<GLuint, String> {
                let s = (gl.CreateShader)(kind);
                let c = CString::new(src).unwrap();
                (gl.ShaderSource)(s, 1, &c.as_ptr(), std::ptr::null());
                (gl.CompileShader)(s);
                let mut ok = 0;
                (gl.GetShaderiv)(s, gl::COMPILE_STATUS, &mut ok);
                if ok == 0 {
                    let mut log = vec![0u8; 4096];
                    let mut len = 0;
                    (gl.GetShaderInfoLog)(s, 4096, &mut len, log.as_mut_ptr() as *mut _);
                    return Err(String::from_utf8_lossy(&log[..len as usize]).into_owned());
                }
                Ok(s)
            };
            let result = compile(gl::VERTEX_SHADER, &vs).and_then(|v| compile(gl::FRAGMENT_SHADER, &fs).map(|f| (v, f)));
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
    fn bind(&mut self, id: ShaderId, gl: &Gl, st: &mut GlState, cache: &mut ProgramCache, p: &Mat4, v: &Mat4, m: &Mat4) -> bool {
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
                match u.value {
                    UniformValue::F1(x) => (gl.Uniform1f)(u.loc, x),
                    UniformValue::F2(c) => (gl.Uniform2f)(u.loc, c[0], c[1]),
                    UniformValue::F3(c) => (gl.Uniform3f)(u.loc, c[0], c[1], c[2]),
                    UniformValue::F4(c) => (gl.Uniform4f)(u.loc, c[0], c[1], c[2], c[3]),
                    UniformValue::Tex(i) | UniformValue::I1(i) => (gl.Uniform1i)(u.loc, i),
                    UniformValue::Bool(b) => (gl.Uniform1i)(u.loc, b as i32),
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
        }
        true
    }
}

pub type ProgramCache = std::collections::HashMap<(String, String), GLuint>;

/// GL state the context tracks to skip redundant calls.
#[derive(Default)]
pub struct GlState {
    pub program: GLuint,
    pub vao: GLuint,
    /// Bumped whenever the projection / view matrix changes.
    pub p_state: u64,
    pub v_state: u64,
    /// Which shader last uploaded uniforms to each program.
    pub uniform_owner: std::collections::HashMap<GLuint, ShaderId>,
}

// ---------------------------------------------------------------------------------------------
// Context

pub struct Cgl {
    pub gl: Gl,
    pub width: f32,
    pub height: f32,
    pub p_matrix: Mat4,
    pub v_matrix: Mat4,
    pub m_matrix: Mat4,
    p_stack: Vec<Mat4>,
    v_stack: Vec<Mat4>,
    m_stack: Vec<Mat4>,
    pub shaders: Vec<Shader>,
    shader_stack: Vec<ShaderId>,
    simple_shader: ShaderId,
    pub errors: Vec<String>,
    pub state: GlState,
    pub programs: ProgramCache,
    /// Framebuffer the patch renders into (the screen, or a mixer layer's texture).
    pub target_fbo: GLuint,
    /// Benchmark diagnostic: run the graph and matrix work but issue no draw calls.
    pub skip_draws: bool,
    /// cgl.viewPort and its stack
    pub viewport: [i32; 4],
    viewport_stack: Vec<[i32; 4]>,
    depth_test_stack: Vec<bool>,
    blend_mode_stack: Vec<bool>,
    pub fonts: crate::fonts::FontDb,
    blend_stack: Vec<bool>,
    fb_stack: Vec<GLuint>,
    /// cgl.currentTextureEffect (set by ImageCompose ops while their children run)
    pub current_effect: Option<std::rc::Rc<std::cell::RefCell<crate::texture::TextureEffect>>>,
    effect_mesh: Option<Mesh>,
    empty_texture: Option<std::rc::Rc<crate::texture::Texture>>,
}

impl Cgl {
    pub fn new(gl: Gl, width: i32, height: i32) -> Cgl {
        let mut c = Cgl {
            gl,
            width: width as f32,
            height: height as f32,
            p_matrix: glm::identity(),
            v_matrix: glm::identity(),
            m_matrix: glm::identity(),
            p_stack: vec![],
            v_stack: vec![],
            m_stack: vec![],
            shaders: vec![],
            shader_stack: vec![],
            simple_shader: 0,
            errors: vec![],
            state: GlState::default(),
            programs: ProgramCache::new(),
            target_fbo: 0,
            skip_draws: false,
            viewport: [0, 0, width, height],
            viewport_stack: vec![],
            depth_test_stack: vec![],
            blend_mode_stack: vec![],
            fonts: Default::default(),
            blend_stack: vec![],
            fb_stack: vec![],
            current_effect: None,
            effect_mesh: None,
            empty_texture: None,
        };
        let default_frag = "\nIN vec2 texCoord;\n{{MODULES_HEAD}}\nvoid main()\n{\n    vec4 col=vec4(0.5,0.5,0.5,1.0);\n    {{MODULE_COLOR}}\n    outColor = col;\n}";
        c.simple_shader = c.add_shader(Shader::new("simpleshader", include_str!("../shaders/default.vert"), default_frag));
        c
    }

    pub fn add_shader(&mut self, s: Shader) -> ShaderId {
        self.shaders.push(s);
        self.shaders.len() - 1
    }

    /// cgl.renderStart (MainLoop): default GL state, viewport, matrix stacks, simple shader.
    pub fn render_start(&mut self) {
        let gl = &self.gl;
        // Another patch (mixer layer) may have used the context in between.
        self.state.program = 0;
        self.state.vao = 0;
        self.state.p_state += 1;
        self.state.v_state += 1;
        unsafe {
            (gl.BindFramebuffer)(gl::FRAMEBUFFER, self.target_fbo);
            (gl.Enable)(gl::DEPTH_TEST);
            (gl.DepthMask)(1);
            (gl.DepthFunc)(gl::LEQUAL);
            (gl.CullFace)(gl::BACK);
            (gl.Disable)(gl::CULL_FACE);
            (gl.Viewport)(0, 0, self.width as i32, self.height as i32);
            // BLEND_NORMAL, not premultiplied
            (gl.Enable)(gl::BLEND);
            (gl.BlendEquationSeparate)(gl::FUNC_ADD, gl::FUNC_ADD);
            (gl.BlendFuncSeparate)(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA, gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
        }
        // cables passes 45 straight to mat4.perspective, which takes radians.
        self.p_matrix = glm::perspective(45.0, self.width as f64 / self.height as f64, 0.1, 1000.0);
        self.m_matrix = glm::translate(&glm::identity(), [0.0, 0.0, 0.0]);
        self.v_matrix = glm::translate(&glm::identity(), [0.0, 0.0, -2.0]);
        self.p_stack.clear();
        self.m_stack.clear();
        self.v_stack.clear();
        self.shader_stack.clear();
        self.shader_stack.push(self.simple_shader);
        self.viewport = [0, 0, self.width as i32, self.height as i32];
        self.viewport_stack.clear();
        self.depth_test_stack = vec![true];
        self.blend_stack = vec![true];
        self.blend_mode_stack = vec![false];
        self.fb_stack = vec![self.target_fbo];
        self.current_effect = None;
    }

    // -- state stacks (cgl.pushViewPort, pushDepthTest, pushBlend, pushGlFrameBuffer) ----------

    pub fn push_viewport(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.viewport_stack.push(self.viewport);
        self.set_viewport([x, y, w, h]);
    }
    pub fn pop_viewport(&mut self) {
        if let Some(v) = self.viewport_stack.pop() {
            self.set_viewport(v);
        }
    }
    fn set_viewport(&mut self, v: [i32; 4]) {
        self.viewport = v;
        unsafe { (self.gl.Viewport)(v[0], v[1], v[2], v[3]) };
    }
    pub fn push_depth_test(&mut self, on: bool) {
        self.depth_test_stack.push(on);
        unsafe { if on { (self.gl.Enable)(gl::DEPTH_TEST) } else { (self.gl.Disable)(gl::DEPTH_TEST) } }
    }
    pub fn pop_depth_test(&mut self) {
        self.depth_test_stack.pop();
        let on = *self.depth_test_stack.last().unwrap_or(&true);
        unsafe { if on { (self.gl.Enable)(gl::DEPTH_TEST) } else { (self.gl.Disable)(gl::DEPTH_TEST) } }
    }
    /// cgl.pushBlendMode(BLEND_NORMAL, premultiplied)
    pub fn push_blend_mode_normal(&mut self, premultiplied: bool) {
        self.blend_mode_stack.push(premultiplied);
        self.apply_blend_mode(premultiplied);
        self.push_blend(true);
    }
    pub fn pop_blend_mode(&mut self) {
        self.blend_mode_stack.pop();
        self.pop_blend();
        let pm = *self.blend_mode_stack.last().unwrap_or(&false);
        self.apply_blend_mode(pm);
    }
    fn apply_blend_mode(&self, premultiplied: bool) {
        unsafe {
            (self.gl.BlendEquationSeparate)(gl::FUNC_ADD, gl::FUNC_ADD);
            if premultiplied {
                (self.gl.BlendFuncSeparate)(gl::ONE, gl::ONE_MINUS_SRC_ALPHA, gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
            } else {
                (self.gl.BlendFuncSeparate)(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA, gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
            }
        }
    }
    pub fn push_blend(&mut self, on: bool) {
        self.blend_stack.push(on);
        unsafe { if on { (self.gl.Enable)(gl::BLEND) } else { (self.gl.Disable)(gl::BLEND) } }
    }
    pub fn pop_blend(&mut self) {
        self.blend_stack.pop();
        let on = *self.blend_stack.last().unwrap_or(&false);
        unsafe { if on { (self.gl.Enable)(gl::BLEND) } else { (self.gl.Disable)(gl::BLEND) } }
    }
    pub fn push_framebuffer(&mut self, fb: GLuint) {
        self.fb_stack.push(fb);
        unsafe { (self.gl.BindFramebuffer)(gl::FRAMEBUFFER, fb) };
    }
    /// Pops and binds the framebuffer below (cgl.popGlFrameBuffer + bindFramebuffer).
    pub fn pop_framebuffer(&mut self) {
        self.fb_stack.pop();
        let fb = *self.fb_stack.last().unwrap_or(&self.target_fbo);
        unsafe { (self.gl.BindFramebuffer)(gl::FRAMEBUFFER, fb) };
    }
    pub fn set_projection(&mut self, p: Mat4) {
        self.p_matrix = p;
        self.state.p_state += 1;
    }
    pub fn set_view(&mut self, v: Mat4) {
        self.v_matrix = v;
        self.state.v_state += 1;
    }

    /// cgl.setTexture(slot, tex)
    pub fn set_texture(&self, slot: u32, tex: GLuint) {
        unsafe {
            (self.gl.ActiveTexture)(gl::TEXTURE0 + slot);
            (self.gl.BindTexture)(gl::TEXTURE_2D, tex);
        }
    }

    /// CGL.Texture.getEmptyTexture: 8x8 transparent black, nearest, repeat
    pub fn empty_texture(&mut self) -> std::rc::Rc<crate::texture::Texture> {
        if self.empty_texture.is_none() {
            use crate::texture::*;
            self.empty_texture = Some(Texture::new(&self.gl, 8, 8, Filter::Nearest, Wrap::Repeat, PixelFormat::Rgba8, Some(&[0u8; 8 * 8 * 4])));
        }
        self.empty_texture.clone().unwrap()
    }

    // -- texture effects ------------------------------------------------------------------------

    /// TextureEffect.continueEffect (called by startEffect)
    pub fn effect_begin(&mut self, target_w: i32, target_h: i32) {
        self.push_depth_test(false);
        self.push_model_matrix();
        self.push_p_matrix();
        self.push_viewport(0, 0, target_w, target_h);
        self.set_projection(glm::perspective(45.0, target_w as f64 / target_h as f64, 0.1, 1100.0));
        self.push_p_matrix();
        self.set_projection(glm::identity());
        self.push_view_matrix();
        self.set_view(glm::identity());
        self.push_model_matrix();
        self.m_matrix = glm::identity();
    }

    /// TextureEffect.endEffect
    pub fn effect_end(&mut self) {
        self.pop_depth_test();
        self.pop_model_matrix();
        self.pop_p_matrix();
        self.pop_model_matrix();
        self.pop_view_matrix();
        self.pop_p_matrix();
        self.pop_viewport();
    }

    /// currentTextureEffect.bind(): render into the effect's current target
    pub fn effect_bind(&mut self) {
        let fb = self.current_effect.as_ref().map(|e| e.borrow().bind_target_fb());
        if let Some(fb) = fb {
            self.push_framebuffer(fb);
        }
    }

    /// currentTextureEffect.finish(): full-screen pass with the current shader, then swap
    pub fn effect_finish(&mut self) {
        if self.effect_mesh.is_none() {
            // MESHES.getSimpleRect
            let g = Geometry {
                vertices: vec![1.0, 1.0, 0.0, -1.0, 1.0, 0.0, 1.0, -1.0, 0.0, -1.0, -1.0, 0.0],
                tex_coords: vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0],
                normals: vec![0.0; 12],
                indices: vec![0, 1, 2, 2, 1, 3],
                ..Default::default()
            };
            self.effect_mesh = Some(Mesh::new(&self.gl, &g));
            self.state.vao = 0;
        }
        let mesh = self.effect_mesh.take().unwrap();
        self.draw(&mesh);
        self.effect_mesh = Some(mesh);
        self.pop_framebuffer();
        if let Some(e) = &self.current_effect {
            e.borrow_mut().after_pass();
        }
    }

    pub fn render_end(&mut self) {
        self.shader_stack.clear();
    }

    pub fn push_model_matrix(&mut self) {
        self.m_stack.push(self.m_matrix);
    }
    pub fn set_model(&mut self, m: Mat4) {
        self.m_matrix = m;
    }
    pub fn pop_model_matrix(&mut self) {
        if let Some(m) = self.m_stack.pop() {
            self.m_matrix = m;
        }
    }
    pub fn push_view_matrix(&mut self) {
        self.v_stack.push(self.v_matrix);
    }
    pub fn pop_view_matrix(&mut self) {
        if let Some(m) = self.v_stack.pop() {
            self.v_matrix = m;
            self.state.v_state += 1;
        }
    }
    pub fn push_p_matrix(&mut self) {
        self.p_stack.push(self.p_matrix);
    }
    pub fn pop_p_matrix(&mut self) {
        if let Some(m) = self.p_stack.pop() {
            self.p_matrix = m;
            self.state.p_state += 1;
        }
    }
    pub fn transform_model(&mut self, t: &Mat4) {
        self.m_matrix = glm::multiply(&self.m_matrix, t);
    }
    pub fn scale_model(&mut self, v: Vec3) {
        self.m_matrix = glm::scale(&self.m_matrix, v);
    }

    pub fn push_shader(&mut self, s: ShaderId) {
        self.shader_stack.push(s);
    }
    pub fn pop_shader(&mut self) {
        self.shader_stack.pop();
    }
    pub fn current_shader(&self) -> ShaderId {
        *self.shader_stack.last().unwrap_or(&self.simple_shader)
    }

    pub fn clear(&self, r: f32, g: f32, b: f32, a: f32, depth: bool) {
        unsafe {
            (self.gl.ClearColor)(r, g, b, a);
            (self.gl.Clear)(gl::COLOR_BUFFER_BIT | if depth { gl::DEPTH_BUFFER_BIT } else { 0 });
        }
    }

    /// mesh.render(cgl.getShader())
    pub fn draw(&mut self, mesh: &Mesh) {
        if self.skip_draws {
            return;
        }
        let id = self.current_shader();
        let (p, v, m) = (self.p_matrix, self.v_matrix, self.m_matrix);
        let shader = &mut self.shaders[id];
        let ok = shader.bind(id, &self.gl, &mut self.state, &mut self.programs, &p, &v, &m);
        if let Some(e) = shader.compile_error.take() {
            self.errors.push(e);
        }
        if !ok {
            return;
        }
        let prim = shader.prim.or(mesh.prim).unwrap_or(gl::TRIANGLES);
        unsafe {
            if self.state.vao != mesh.vao {
                (self.gl.BindVertexArray)(mesh.vao);
                self.state.vao = mesh.vao;
            }
            if mesh.instances > 0 && mesh.indexed {
                (self.gl.DrawElementsInstanced)(prim, mesh.count, gl::UNSIGNED_INT, std::ptr::null(), mesh.instances);
            } else if mesh.instances > 0 {
                (self.gl.DrawArraysInstanced)(prim, 0, mesh.count, mesh.instances);
            } else if mesh.indexed {
                (self.gl.DrawElements)(prim, mesh.count, gl::UNSIGNED_INT, std::ptr::null());
            } else {
                (self.gl.DrawArrays)(prim, 0, mesh.count);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Shader modules (shader.addModule, CGL.ShaderModifier)

/// A shader module: code an op injects into another op's shader at a {{MODULE_*}} slot.
#[derive(Clone, Default)]
pub struct ShaderModule {
    /// slot, e.g. "MODULE_VERTEX_POSITION"
    pub name: String,
    pub priority: i32,
    pub head_vert: String,
    pub body_vert: String,
    pub head_frag: String,
    pub body_frag: String,
    /// "mod<group>_": replaces MOD_ and {{mod}} in the sources
    pub prefix: String,
}

/// A new module group prefix (cables: "mod" + simpleId() + "_"); only names, never pixels, depend on it.
pub fn module_prefix() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    format!("mod{}_", NEXT.fetch_add(1, Ordering::Relaxed))
}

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

/// CGL.ShaderModifier: binds a copy of the current shader with the modifier's modules, defines
/// and uniforms added; the copy is remade whenever the original recompiles.
#[derive(Default)]
pub struct ShaderModifier {
    mods: Vec<ShaderModule>,
    prefix: String,
    defines: Vec<(String, bool)>,
    /// (stage, prefixed name, value)
    uniforms: Vec<(Stage, String, UniformValue)>,
    /// original shader -> (copy, original's compile_count when copied)
    copies: std::collections::HashMap<ShaderId, (ShaderId, u64)>,
    bound: bool,
}

impl ShaderModifier {
    pub fn new() -> ShaderModifier {
        ShaderModifier { prefix: module_prefix(), ..Default::default() }
    }
    /// mod.addModule: all modules of one modifier share a group (prefix)
    pub fn add_module(&mut self, mut m: ShaderModule) {
        m.prefix = self.prefix.clone();
        self.mods.push(m);
        self.copies.clear();
    }
    /// mod.toggleDefine / mod.define
    pub fn toggle_define(&mut self, name: &str, on: bool) {
        match self.defines.iter_mut().find(|(n, _)| n == name) {
            Some(d) => d.1 = on,
            None => self.defines.push((name.into(), on)),
        }
    }
    /// mod.getPrefixedName
    pub fn prefixed(&self, name: &str) -> String {
        name.replace("MOD_", &self.prefix)
    }
    /// mod.addUniformVert / addUniformFrag (name with MOD_)
    pub fn add_uniform(&mut self, stage: Stage, name: &str, value: UniformValue) {
        let n = self.prefixed(name);
        self.uniforms.push((stage, n, value));
    }
    /// mod.setUniformValue (name with MOD_)
    pub fn set_uniform(&mut self, name: &str, value: UniformValue) {
        let n = self.prefixed(name);
        if let Some(u) = self.uniforms.iter_mut().find(|u| u.1 == n) {
            u.2 = value;
        }
    }

    /// mod.bind(): pushes the modified copy of the current shader
    pub fn bind(&mut self, cgl: &mut Cgl) -> ShaderId {
        let orig = cgl.current_shader();
        let stale = match self.copies.get(&orig) {
            None => true,
            Some(&(_, cc)) => cc != cgl.shaders[orig].compile_count || cgl.shaders[orig].needs_compile,
        };
        if stale {
            if cgl.shaders[orig].needs_compile {
                cgl.compile_shader(orig);
            }
            let mut s = cgl.shaders[orig].copy();
            for m in &self.mods {
                s.add_module(m.clone());
            }
            for (stage, name, v) in &self.uniforms {
                if !s.uniforms.iter().any(|u| &u.name == name) {
                    s.add_uniform(*stage, name, v.clone());
                }
            }
            let id = match self.copies.get(&orig) {
                Some(&(c, _)) => {
                    cgl.shaders[c] = s;
                    c
                }
                None => cgl.add_shader(s),
            };
            self.copies.insert(orig, (id, cgl.shaders[orig].compile_count));
        }
        let id = self.copies[&orig].0;
        let values: Vec<(String, UniformValue)> = cgl.shaders[orig].uniforms.iter().map(|u| (u.name.clone(), u.value.clone())).collect();
        let s = &mut cgl.shaders[id];
        for (name, on) in &self.defines {
            s.toggle_define(name, *on);
        }
        for (_, name, v) in &self.uniforms {
            s.set_uniform(name, v.clone());
        }
        for (name, v) in values {
            s.set_uniform(&name, v);
        }
        cgl.push_shader(id);
        self.bound = true;
        id
    }

    /// mod.unbind()
    pub fn unbind(&mut self, cgl: &mut Cgl) {
        if self.bound {
            cgl.pop_shader();
        }
        self.bound = false;
    }
}
