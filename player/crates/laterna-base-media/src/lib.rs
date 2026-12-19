//! Pictures and sound for any audio / video program, knowing nothing of shows: image decoding (`image`: PNG, JPEG,
//! WebP, ICC profiles to sRGB as Chrome does), PNG encoding (`png`), live audio input shared per device (`audio`,
//! cpal) and video file decoding on a thread of its own (`video`, FFmpeg, feature `video`).

pub mod audio;
pub mod image;
pub mod png;
#[cfg(feature = "video")]
pub mod video;
