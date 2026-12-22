//! Pictures and sound for any audio / video program: image decoding (`image`: PNG, JPEG,
//! WebP, ICC profiles to sRGB as Chrome does), PNG and JPEG encoding (`png`, `jpeg`), text in a 5x7 pixel font (`pixelfont`), live
//! audio input shared per device (`audio`, cpal) and video file decoding on a thread of its own (`video`, FFmpeg,
//! feature `video`).

pub mod audio;
pub mod image;
pub mod jpeg;
pub mod pixelfont;
pub mod png;
#[cfg(feature = "video")]
pub mod video;
