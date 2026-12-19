//! ISF (Interactive Shader Format, Vidvox; used by VDMX, HeavyM, …) shaders as live sources. A shader folder holds
//! `<name>.fs` (and optionally `<name>.vs`) plus the images it imports. `doc` reads the JSON header, `glsl` makes
//! the GLSL ES program, `Isf` draws it (load.rs, frame.rs); `params` lists its controls. What is supported: README.

mod audio;
mod date;
pub mod doc;
mod frame;
pub mod glsl;
mod isf;
mod load;
mod params;
mod target;
mod texture;
mod uniforms;
#[cfg(test)]
mod tests;

pub use isf::Isf;
pub use params::{file_params, params};
