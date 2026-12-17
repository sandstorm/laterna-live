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
/// instTexCoords (MeshInstancer) with the TextMesh attributes attrTexOffsets / attrTexSize, and
/// attrBarycentric (wireframe copies) with attrPointSize (point clouds).
/// attrWeights / attrJoints (glTF skins) share 11 / 12 with the TextMesh attributes.
const ATTRIBUTES: [(&str, GLuint); 18] = [
    ("vPosition", 0), ("attrTexCoord", 1), ("attrVertNormal", 2), ("attrVertIndex", 3), ("attrTangent", 4), ("attrBiTangent", 5),
    ("instMat", 6), ("attrTexOffsets", 10), ("attrTexSize", 11), ("attrTexPos", 12), ("instanceIndex", 13),
    ("instColor", 10), ("instTexCoords", 11), ("attrPointSize", 14), ("attrVertColor", 15),
    ("attrBarycentric", BARYCENTRIC_SLOT),
    ("attrWeights", 11), ("attrJoints", 12),
];
/// attrBarycentric: set on the unindexed copy of a mesh drawn with a wireframe shader
const BARYCENTRIC_SLOT: GLuint = 14;

/// Attribute slot for instanced data, by cables attribute name.
pub fn attribute_slot(name: &str) -> Option<GLuint> {
    ATTRIBUTES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// Its vertex array and buffers are deleted with it (or by `dispose` before).
pub struct Mesh {
    gl: Gl,
    vao: GLuint,
    buffers: Vec<GLuint>,
    count: i32,
    indexed: bool,
    /// mesh.setNumInstances: 0 = not instanced
    pub instances: i32,
    instance_buffers: Vec<(GLuint, GLuint)>, // (slot, buffer), also extra per-vertex attributes
    /// mesh._glPrimitive (e.g. POINTS for point clouds); the shader's glPrimitive wins
    pub prim: Option<gl::GLenum>,
    /// the geometry, kept for the unindexed barycentric copy a wireframe shader draws
    source: Option<Box<Geometry>>,
    wire: std::cell::RefCell<Option<Box<Mesh>>>,
}

impl Mesh {
    /// `new CGL.Mesh`.
    pub fn new(gl: &Gl, g: &Geometry) -> Mesh {
        Mesh::with_geom(gl, g)
    }

    /// GL buffers for what cables does with `mesh.setGeom` on an existing mesh.
    pub fn with_geom(gl: &Gl, g: &Geometry) -> Mesh {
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
            Mesh { gl: *gl, vao, buffers, count: if indexed { g.indices.len() as i32 } else { n as i32 }, indexed, instances: 0, instance_buffers: vec![], prim: None, source: Some(Box::new(g.clone())), wire: Default::default() }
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
        if let Some(mut w) = self.wire.borrow_mut().take() {
            w.dispose(gl);
        }
        unsafe {
            (gl.DeleteBuffers)(self.buffers.len() as i32, self.buffers.as_ptr());
            (gl.DeleteVertexArrays)(1, &self.vao);
        }
        self.buffers.clear();
        self.instance_buffers.clear();
        self.vao = 0;
    }

    /// mesh.render with shader.wireframe: draws an unindexed copy (geom.unIndex(), which
    /// recalculates flat normals) with attrBarycentric (geom.calcBarycentric()).
    fn wireframe(&self, gl: &Gl) -> std::cell::Ref<'_, Option<Box<Mesh>>> {
        if self.wire.borrow().is_none() {
            if let Some(src) = &self.source {
                // the same CGL.Mesh draws a copy of its geometry (geom.copy(), once): no new mesh
                let g = wireframe_geometry(src);
                let mut m = Mesh::with_geom(gl, &g);
                m.source = None;
                // calcBarycentric: vertex k gets component k % 3 set
                let bary: Vec<f32> = (0..g.vertices.len()).map(|i| if i % 3 == (i / 3) % 3 { 1.0 } else { 0.0 }).collect();
                unsafe {
                    (gl.BindVertexArray)(m.vao);
                    let mut b = 0;
                    (gl.GenBuffers)(1, &mut b);
                    (gl.BindBuffer)(gl::ARRAY_BUFFER, b);
                    (gl.BufferData)(gl::ARRAY_BUFFER, (bary.len() * 4) as isize, bary.as_ptr() as *const c_void, gl::STATIC_DRAW);
                    (gl.EnableVertexAttribArray)(BARYCENTRIC_SLOT);
                    (gl.VertexAttribPointer)(BARYCENTRIC_SLOT, 3, gl::FLOAT, 0, 0, std::ptr::null());
                    (gl.BindVertexArray)(0);
                    m.buffers.push(b);
                }
                *self.wire.borrow_mut() = Some(Box::new(m));
            }
        }
        self.wire.borrow()
    }
}

impl Drop for Mesh {
    fn drop(&mut self) {
        if self.vao != 0 {
            let gl = self.gl;
            self.dispose(&gl);
        }
    }
}

/// CG.Geometry.unIndex() (+ calculateNormals on the unindexed result) for the wireframe copy.
fn wireframe_geometry(src: &Geometry) -> Geometry {
    if src.indices.is_empty() {
        return src.clone();
    }
    let n = src.vertices.len() / 3;
    let pick = |data: &[f32], size: usize| -> Vec<f32> {
        if data.len() < n * size {
            return vec![];
        }
        src.indices.iter().flat_map(|&i| data[i as usize * size..i as usize * size + size].iter().copied()).collect()
    };
    let mut g = Geometry { vertices: pick(&src.vertices, 3), tex_coords: pick(&src.tex_coords, 2), tangents: pick(&src.tangents, 3), bitangents: pick(&src.bitangents, 3), ..Default::default() };
    // calculateNormals, unindexed: one face normal per triangle, normalize(cross(v0 - v1, v0 - v2))
    for t in g.vertices.chunks_exact(9) {
        let u = [t[0] - t[3], t[1] - t[4], t[2] - t[5]];
        let v = [t[0] - t[6], t[1] - t[7], t[2] - t[8]];
        let mut nv = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let len = (nv[0] * nv[0] + nv[1] * nv[1] + nv[2] * nv[2]).sqrt();
        if len > 0.0 {
            nv = nv.map(|x| x / len);
        }
        for _ in 0..3 {
            g.normals.extend(nv);
        }
    }
    g
}

// ---------------------------------------------------------------------------------------------
// Shaders

/// CGL shader library snippets (generated from cables by tools/vendor-shaders.ts).
const SHADER_LIBS: [(&str, &str); 5] = [
    ("CGL.BLENDMODES3", include_str!("../shaders/lib/blendmodes3.glsl")),
    ("CGL.BLENDMODES", include_str!("../shaders/lib/blendmodes.glsl")),
    ("CGL.LUMINANCE", include_str!("../shaders/lib/luminance.glsl")),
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

/// CONSTANTS.BLEND_MODES
pub const BLEND_NONE: u8 = 0;
pub const BLEND_NORMAL: u8 = 1;
pub const BLEND_ADD: u8 = 2;
pub const BLEND_SUB: u8 = 3;
pub const BLEND_MUL: u8 = 4;

// ---------------------------------------------------------------------------------------------
// Context

pub struct Cgl {
    pub gl: Gl,
    /// cgl.maxTexSize: GL_MAX_TEXTURE_SIZE of this context
    pub max_tex_size: i32,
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
    depth_write_stack: Vec<bool>,
    depth_func_stack: Vec<gl::GLenum>,
    /// cgl._stackBlendMode / _stackBlendModePremul
    blend_mode_stack: Vec<(u8, bool)>,
    /// cgl._stackCullFace / _stackCullFaceFacing
    cull_stack: Vec<bool>,
    cull_facing_stack: Vec<gl::GLenum>,
    pub fonts: crate::fonts::FontDb,
    /// the character atlases of the TextMesh ops, by font
    pub(crate) atlases: std::collections::HashMap<String, std::rc::Rc<std::cell::RefCell<crate::ops::text::Atlas>>>,
    blend_stack: Vec<bool>,
    fb_stack: Vec<GLuint>,
    /// cgl.currentTextureEffect (set by ImageCompose ops while their children run)
    pub current_effect: Option<std::rc::Rc<std::cell::RefCell<crate::texture::TextureEffect>>>,
    effect_mesh: Option<Mesh>,
    empty_texture: Option<std::rc::Rc<crate::texture::Texture>>,
    /// Texture.getRandomTexture (cgl.randomTexture): created by Engine::random_texture
    pub random_texture: Option<std::rc::Rc<crate::texture::Texture>>,
    /// Texture.getTempTexture (cgl.tempTexture): created by Engine::temp_texture
    pub temp_texture: Option<std::rc::Rc<crate::texture::Texture>>,
    black_texture: Option<std::rc::Rc<crate::texture::Texture>>,
    // --- lights ---
    /// cgl.tempData.lightStack: light ops push while their children run, materials read it
    pub light_stack: Vec<Light>,
    /// cgl.tempData.pbrEnvStack: PbrEnvironmentLight pushes while its children run, PBR materials read the top
    pub pbr_env_stack: Vec<PbrEnv>,
}

/// An entry of cgl.tempData.pbrEnvStack (PbrEnvironmentLight's pbrEnv object)
#[derive(Clone)]
pub struct PbrEnv {
    pub lut: std::rc::Rc<crate::texture::Texture>,
    pub irradiance: std::rc::Rc<crate::texture::Texture>,
    pub prefiltered: std::rc::Rc<crate::texture::Texture>,
    /// texPreFilteredMipLevels
    pub mip_levels: f64,
    pub intensity: f64,
    pub parallax: bool,
    pub origin: [f32; 3],
    pub box_min: [f32; 3],
    pub box_max: [f32; 3],
}

// --- lights ---
/// A light on cgl.tempData.lightStack (CGL.Light, or AmbientLight's own Light object), as the
/// materials read it. `None` stands for a JS `undefined`/`null` field (uniform setValue ignores it).
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    /// "ambient", "point", "directional" or "spot"
    pub ty: &'static str,
    pub color: [f32; 3],
    pub specular: [f32; 3],
    pub position: Option<[f32; 3]>,
    pub intensity: f32,
    pub falloff: f32,
    pub radius: f32,
    pub cos_cone_angle: f32,
    pub cos_cone_angle_inner: Option<f32>,
    pub spot_exponent: f32,
    pub cone_point_at: [f32; 3],
    /// light.castLight (undefined on ambient lights)
    pub cast_light: Option<bool>,
}

impl Cgl {
    /// cgl.checkTextureSize: a texture side, whole, at least 1, at most `max_tex_size`.
    pub fn check_texture_size(&self, x: f64) -> i32 {
        let x = if x == 0.0 || x.is_nan() { 1.0 } else { x };
        (x.floor().min(self.max_tex_size as f64) as i32).max(1)
    }

    pub fn new(gl: Gl, width: i32, height: i32) -> Cgl {
        let mut max_tex_size = 0;
        unsafe { (gl.GetIntegerv)(gl::MAX_TEXTURE_SIZE, &mut max_tex_size) };
        let mut c = Cgl {
            gl,
            // a context that answers nothing: the size every GLES 3 driver supports at least
            max_tex_size: if max_tex_size > 0 { max_tex_size } else { 2048 },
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
            depth_write_stack: vec![],
            depth_func_stack: vec![],
            blend_mode_stack: vec![],
            cull_stack: vec![],
            cull_facing_stack: vec![],
            fonts: Default::default(),
            atlases: Default::default(),
            blend_stack: vec![],
            fb_stack: vec![],
            current_effect: None,
            effect_mesh: None,
            empty_texture: None,
            random_texture: None,
            temp_texture: None,
            black_texture: None,
            light_stack: vec![], // --- lights ---
            pbr_env_stack: vec![],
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
        self.depth_write_stack = vec![true];
        self.depth_func_stack = vec![gl::LEQUAL];
        self.blend_stack = vec![true];
        self.blend_mode_stack = vec![(BLEND_NORMAL, false)];
        self.cull_stack = vec![false];
        self.cull_facing_stack = vec![gl::BACK];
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
    pub fn set_viewport(&mut self, v: [i32; 4]) {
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
    /// cgl.pushDepthWrite: gl.depthMask
    pub fn push_depth_write(&mut self, on: bool) {
        self.depth_write_stack.push(on);
        unsafe { (self.gl.DepthMask)(on as u8) };
    }
    pub fn pop_depth_write(&mut self) {
        self.depth_write_stack.pop();
        let on = *self.depth_write_stack.last().unwrap_or(&true);
        unsafe { (self.gl.DepthMask)(on as u8) };
    }
    /// cgl.pushDepthFunc: gl.depthFunc
    pub fn push_depth_func(&mut self, f: gl::GLenum) {
        self.depth_func_stack.push(f);
        unsafe { (self.gl.DepthFunc)(f) };
    }
    pub fn pop_depth_func(&mut self) {
        self.depth_func_stack.pop();
        let f = *self.depth_func_stack.last().unwrap_or(&gl::LEQUAL);
        unsafe { (self.gl.DepthFunc)(f) };
    }
    /// cgl.pushBlendMode(BLEND_NORMAL, premultiplied)
    pub fn push_blend_mode_normal(&mut self, premultiplied: bool) {
        self.push_blend_mode(BLEND_NORMAL, premultiplied);
    }
    /// cgl.pushBlendMode(mode, premul): also pushBlend(mode != BLEND_NONE)
    pub fn push_blend_mode(&mut self, mode: u8, premultiplied: bool) {
        self.blend_mode_stack.push((mode, premultiplied));
        self.push_blend(mode != BLEND_NONE);
        self.apply_blend_mode(mode, premultiplied);
    }
    pub fn pop_blend_mode(&mut self) {
        self.blend_mode_stack.pop();
        self.pop_blend();
        if let Some(&(mode, pm)) = self.blend_mode_stack.last() {
            self.apply_blend_mode(mode, pm);
        }
    }
    /// cgl._setBlendMode (gl.blendEquation(e) / gl.blendFunc(a, b) are the separate calls with equal pairs)
    fn apply_blend_mode(&self, mode: u8, premul: bool) {
        use gl::*;
        let (eq, f) = match (mode, premul) {
            (BLEND_ADD, true) => (FUNC_ADD, [ONE, ONE, ONE, ONE]),
            (BLEND_ADD, false) => (FUNC_ADD, [SRC_ALPHA, ONE, SRC_ALPHA, ONE]),
            (BLEND_SUB, true) => (FUNC_ADD, [ZERO, ZERO, ONE_MINUS_SRC_COLOR, ONE_MINUS_SRC_ALPHA]),
            (BLEND_SUB, false) => (FUNC_ADD, [ZERO, ONE_MINUS_SRC_COLOR, ZERO, ONE_MINUS_SRC_COLOR]),
            (BLEND_MUL, true) => (FUNC_ADD, [ZERO, SRC_COLOR, ZERO, SRC_ALPHA]),
            (BLEND_MUL, false) => (FUNC_ADD, [ZERO, SRC_COLOR, ZERO, SRC_COLOR]),
            (BLEND_NORMAL, true) => (FUNC_ADD, [ONE, ONE_MINUS_SRC_ALPHA, ONE, ONE_MINUS_SRC_ALPHA]),
            (BLEND_NORMAL, false) => (FUNC_ADD, [SRC_ALPHA, ONE_MINUS_SRC_ALPHA, ONE, ONE_MINUS_SRC_ALPHA]),
            _ => return, // BLEND_NONE leaves the functions alone
        };
        unsafe {
            (self.gl.BlendEquationSeparate)(eq, eq);
            (self.gl.BlendFuncSeparate)(f[0], f[1], f[2], f[3]);
        }
    }
    /// cgl.pushCullFace
    pub fn push_cull_face(&mut self, on: bool) {
        self.cull_stack.push(on);
        unsafe { if on { (self.gl.Enable)(gl::CULL_FACE) } else { (self.gl.Disable)(gl::CULL_FACE) } }
    }
    pub fn pop_cull_face(&mut self) {
        self.cull_stack.pop();
        let on = *self.cull_stack.last().unwrap_or(&false);
        unsafe { if on { (self.gl.Enable)(gl::CULL_FACE) } else { (self.gl.Disable)(gl::CULL_FACE) } }
    }
    /// cgl.pushCullFaceFacing
    pub fn push_cull_face_facing(&mut self, face: gl::GLenum) {
        self.cull_facing_stack.push(face);
        unsafe { (self.gl.CullFace)(face) };
    }
    pub fn pop_cull_face_facing(&mut self) {
        self.cull_facing_stack.pop();
        if let Some(&f) = self.cull_facing_stack.last() {
            unsafe { (self.gl.CullFace)(f) };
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
    /// binds the framebuffer on top of the stack again (after a raw bind)
    pub fn rebind_framebuffer(&self) {
        let fb = *self.fb_stack.last().unwrap_or(&self.target_fbo);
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

    /// end of cgl.renderStart (after the next-frame callbacks): unbind all texture slots
    pub fn reset_texture_units(&self) {
        unsafe {
            for i in 0..16 {
                (self.gl.ActiveTexture)(gl::TEXTURE0 + i);
                (self.gl.BindTexture)(gl::TEXTURE_2D, 0);
            }
            (self.gl.ActiveTexture)(gl::TEXTURE0);
        }
    }

    /// CGL.Texture.getBlackTexture: 8x8 opaque black, nearest, repeat
    pub fn black_texture(&mut self) -> std::rc::Rc<crate::texture::Texture> {
        if self.black_texture.is_none() {
            use crate::texture::*;
            let px: Vec<u8> = (0..8 * 8).flat_map(|_| [0, 0, 0, 255]).collect();
            self.black_texture = Some(Texture::new(&self.gl, 8, 8, Filter::Nearest, Wrap::Repeat, PixelFormat::Rgba8, Some(&px)));
        }
        self.black_texture.clone().unwrap()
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
    /// cgl.getDefaultShader()
    pub fn default_shader(&self) -> ShaderId {
        self.simple_shader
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
        // shader.wireframe: draw the unindexed copy with barycentric coordinates
        let wire;
        let mesh = if shader.wireframe && mesh.instances == 0 {
            if mesh.wire.borrow().is_none() {
                self.state.vao = 0; // building it binds VAOs
            }
            wire = mesh.wireframe(&self.gl);
            wire.as_deref().unwrap_or(mesh)
        } else {
            mesh
        };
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

impl Drop for Cgl {
    /// The programs are shared with the other contexts of the group: they would outlive this one.
    fn drop(&mut self) {
        for (_, p) in self.programs.drain() {
            unsafe { (self.gl.DeleteProgram)(p) };
        }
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
