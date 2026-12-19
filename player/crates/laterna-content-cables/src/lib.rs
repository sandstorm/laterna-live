//! cables.gl rebuilt in Rust, without a JavaScript engine: a patch (patch.json) is loaded into an `engine::Engine`
//! whose ops (`ops`) are 1:1 ports of cables' JS ops, rendering through a CGL-like layer (`cgl`) on laterna-base-gl's
//! GLES3. The conformance suite compares it frame by frame with the real cables runtime. `patch::Patch` is a patch as
//! Laterna Live content.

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
