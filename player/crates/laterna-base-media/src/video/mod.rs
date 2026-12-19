//! Video files: FFmpeg (ffmpeg-next, linked against the system's FFmpeg) decodes on a thread of its own; the caller
//! asks for the frame at a time on its own clock (`Video::frame_at`) and draws its picture into a texture
//! (`gl::Drawer`). `Decode::Hardware` decodes on the GPU (VideoToolbox, VAAPI) where the platform has the codec, and
//! falls back to software. Audio is not played.
//!
//! reader.rs is the caller's end, decode_thread.rs (with decoder.rs, seek.rs) the thread's; picture.rs and hw.rs are
//! what a decoded frame is, gl.rs and colour.rs how it becomes RGBA.

pub mod colour;
mod decode_thread;
mod decoder;
pub mod gl;
mod hw;
pub mod picture;
mod reader;
mod seek;

pub use gl::{Drawer, Drawn};
pub use hw::GpuPicture;
pub use picture::Picture;
pub use reader::{Decode, Frame, Video};

#[cfg(test)]
mod tests;
