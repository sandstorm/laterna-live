//! Shader stages, modules (shader.addModule) and attributes.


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
