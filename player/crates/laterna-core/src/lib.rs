//! Laterna Live's base, shared by every kind of content (laterna-cables, laterna-isf, laterna-shadertoy) and the
//! `laterna` binary: GLES3 through EGL loaded at run time (`gl`, ANGLE on macOS), the `Content` trait a live source
//! renders through (`content`), image decoding (`image`, `png`), audio input and analysis (`audio`), video decoding
//! (`video`), blending pictures (`mixer`) and packing frames for output cards (`pack`).

pub mod audio;
pub mod content;
pub mod gl;
pub mod image;
pub mod mixer;
pub mod pack;
pub mod png;
#[cfg(feature = "video")]
pub mod video;
