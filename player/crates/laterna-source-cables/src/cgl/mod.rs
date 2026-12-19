//! Native counterpart of cables' CGL: render state, matrix stacks, shaders and meshes.
//! Behaviour follows src/corelibs/cg + cgl in the cables repository.
//!
//! `Cgl` (context.rs) is the context; its methods are spread over the modules by concern: `shader` (shaders and
//! the shader stack), `stacks` (state and matrix stacks), `frame` (frame start and end, clearing), `textures`,
//! `effects` (texture effects), `draw`.

mod context;
mod draw;
mod effects;
mod frame;
mod geometry;
mod lights;
mod mesh;
mod shader;
mod stacks;
mod textures;

pub use context::Cgl;
pub use lights::{Light, PbrEnv};

pub use geometry::*;
pub use mesh::*;
pub use shader::*;
pub use stacks::*;
