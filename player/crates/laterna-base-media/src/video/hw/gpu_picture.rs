//! A frame in the GPU decoder's memory, and its planes as the GPU can bind them (`Surface`).

#[cfg(target_os = "macos")]
use std::ffi::c_void;
use std::sync::Arc;

#[cfg(target_os = "linux")]
use ff::ffi::AVPixelFormat;
use ffmpeg_next as ff;

use super::hardware::download;
#[cfg(target_os = "linux")]
use super::linux::surface;
#[cfg(target_os = "macos")]
use super::macos::surface;
use crate::video::colour::Colour;
use crate::video::picture::{Kind, Layout, Picture, Scaler};

/// A frame in the GPU decoder's memory. Cloning shares it; the decoder reuses the memory once every clone is gone.
#[derive(Clone)]
pub struct GpuPicture(pub(super) Arc<GpuFrame>);

pub(super) struct GpuFrame {
    pub(super) frame: ff::frame::Video,
    /// Linux: the frame mapped as DRM PRIME (dma-buf file descriptors), holding a reference to `frame`
    #[cfg(target_os = "linux")]
    pub(super) drm: ff::frame::Video,
    pub(super) colour: Colour,
}

impl GpuFrame {
    #[cfg(not(target_os = "linux"))]
    pub(super) fn new(frame: ff::frame::Video) -> Result<GpuFrame, ff::frame::Video> {
        Ok(GpuFrame { colour: Colour::of(&frame), frame })
    }

    #[cfg(target_os = "linux")]
    pub(super) fn new(frame: ff::frame::Video) -> Result<GpuFrame, ff::frame::Video> {
        let mut drm = ff::frame::Video::empty();
        unsafe {
            (*drm.as_mut_ptr()).format = AVPixelFormat::AV_PIX_FMT_DRM_PRIME as i32;
            if ff::ffi::av_hwframe_map(drm.as_mut_ptr(), frame.as_ptr(), ff::ffi::AV_HWFRAME_MAP_READ as i32) < 0 {
                return Err(frame);
            }
        }
        Ok(GpuFrame { colour: Colour::of(&frame), frame, drm })
    }
}

impl GpuPicture {
    pub fn width(&self) -> usize {
        self.0.frame.width() as usize
    }

    pub fn height(&self) -> usize {
        self.0.frame.height() as usize
    }

    /// The frame copied to memory (when its memory cannot be bound as textures)
    pub fn download(&self) -> Result<Picture, String> {
        download(&self.0.frame, &mut Scaler::default())
    }

    /// the frame's planes as the GPU can bind them, and how to read them; None: a format the shader does not read
    pub(crate) fn surface(&self) -> Option<(Surface, Layout)> {
        surface(&self.0)
    }
}

/// The memory of a hardware frame, plane by plane
pub(crate) enum Surface {
    /// an IOSurface (retained by the frame), its id, and per plane: texels wide and high, GL format and type
    #[cfg(target_os = "macos")]
    IoSurface { surface: *mut c_void, id: u32, planes: Vec<(i32, i32, u32, u32)> },
    /// dma-buf planes (file descriptors owned by the frame)
    #[cfg(target_os = "linux")]
    DmaBuf(Vec<laterna_base_gl::external::DmaBufPlane>),
}

pub(super) fn semi_planar(bytes: u8, colour: Colour) -> Layout {
    // 2 bytes: P010, its 10 bits in the top of 16
    let scale = if bytes == 2 { 1.0 / 256.0 } else { 1.0 };
    Layout { kind: Kind::SemiPlanar, alpha: false, chroma_shift: (1, 1), bytes, scale, colour }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn surface(_: &GpuFrame) -> Option<(Surface, Layout)> {
    None
}
