//! cables.gl rebuilt in Rust, without a JavaScript engine: a patch (patch.json) is loaded into an `engine::Engine`
//! whose ops (`ops`) are 1:1 ports of cables' JS ops, rendering through a CGL-like layer (`cgl`) on laterna-core's
//! GLES3. The conformance suite compares it frame by frame with the real cables runtime. `patch::Patch` is a patch as
//! Laterna Live content.

#![allow(dead_code)] // parts of the CGL port are not used by the current op set yet

// laterna-core's modules under their old paths (`crate::gl`, …), for the port's own code
use laterna_core::{audio, gl, image};
#[cfg(test)]
use laterna_core::png;
#[cfg(feature = "video")]
use laterna_core::video;

/// The text of a file under the crate's `shaders/` folder (`include_str!`), wherever the including module sits
macro_rules! shader {
    ($($part:expr),+ $(,)?) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/", $($part),+))
    };
}

pub mod anim;
pub mod cgl;
pub mod engine;
pub mod fonts;
pub mod glm;
pub mod gltf_load;
pub mod ops;
pub mod patch;
pub mod shadermod;
pub mod texture;

pub use patch::Patch;
