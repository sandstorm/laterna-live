//! CGL.Shader: sources, modules, defines, uniforms and textures; programs compiled once per source
//! pair and shared between contexts (`ProgramCache`); the context's shader stack.

mod assemble;
mod definition;
mod modules;
mod program;
mod shader_stack;
mod uniforms;

pub use definition::{Shader, ShaderHandle, ShaderId};
pub use modules::{Attribute, ShaderModule, Stage};
pub use program::ProgramCache;
pub use uniforms::{MatPropUniforms, Uniform, UniformValue};

