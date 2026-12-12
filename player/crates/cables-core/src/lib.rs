//! cables.gl rebuilt in Rust, without a JavaScript engine: a patch (patch.json) is loaded into an `engine::Engine`
//! whose ops (`ops`) are 1:1 ports of cables' JS ops, rendering through a CGL-like layer (`cgl`) on GLES3 (`gl`,
//! EGL + GLES loaded at run time, ANGLE on macOS). The conformance suite compares it frame by frame with the real
//! cables runtime.
//!
//! The players and the live switcher (the `cables-native` binary) build on this crate.

#![allow(dead_code)] // parts of the CGL port are not used by the current op set yet

pub mod anim;
pub mod audio;
pub mod cgl;
pub mod content;
pub mod engine;
pub mod fonts;
pub mod gl;
pub mod glm;
pub mod gltf_load;
pub mod image;
pub mod mixer;
pub mod ops;
pub mod pack;
pub mod png;
pub mod shadermod;
pub mod texture;
#[cfg(feature = "video")]
pub mod video;
