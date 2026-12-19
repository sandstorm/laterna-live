//! Hardware decoding through FFmpeg's hwaccels (VideoToolbox on macOS, VAAPI on Linux), and what a frame the GPU
//! decoded is underneath. Every FFmpeg hwaccel call and the CoreVideo calls are in this folder.
//!
//! hardware.rs sets a decoder up and turns its frames into pictures; gpu_picture.rs is a frame kept in the GPU's
//! memory; macos.rs (an IOSurface) and linux.rs (dma-buf planes) say how its planes can be bound.

mod gpu_picture;
mod hardware;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

pub use gpu_picture::GpuPicture;
pub(crate) use gpu_picture::Surface;
pub(crate) use hardware::Hardware;
#[cfg(target_os = "macos")]
pub(crate) use macos::Retained;
