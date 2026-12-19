//! Uniform values and the uniforms a shader holds.

use laterna_base_gl::GLint;
use super::modules::Stage;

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

pub struct Uniform {
    pub name: String,
    pub stage: Stage,
    pub value: UniformValue,
    pub(super) loc: GLint,
    pub(super) uploaded: Option<UniformValue>,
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
