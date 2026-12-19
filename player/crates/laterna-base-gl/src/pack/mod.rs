//! Packs a frame on the GPU into the bytes an output card takes, and reads it back asynchronously.
//!
//! An SDI card wants 8-bit YUV 4:2:2 ("2vuy": Cb Y0 Cr Y1, half the bytes of RGBA) or BGRA (its keyers), rows top
//! first; a key output wants the alpha as grey. Converting that on the CPU costs a pass over every pixel per
//! output and frame on the render thread; here a shader writes the exact bytes into an RGBA8 target (one texel =
//! four output bytes), so the CPU only copies memory. The YUV maths are 16-bit fixed-point integer maths
//! (limited range, Rec. 709; Rec. 601 for SD), the same bytes as the CPU conversion in the tests.
//!
//! `Packer` (packer.rs) runs the shader (shader.rs) with the GL state it changes saved and restored (saved_state.rs);
//! `Readback` (readback.rs) hands the bytes out a few frames later without waiting for the GPU.

mod packer;
mod readback;
mod saved_state;
mod shader;

pub use packer::Packer;
pub use readback::{Readback, RING};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Format {
    Bgra,
    /// 8-bit YUV 4:2:2, "2vuy"
    Yuv422 { rec601: bool },
}

#[cfg(test)]
mod tests;
