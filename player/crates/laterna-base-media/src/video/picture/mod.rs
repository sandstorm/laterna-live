//! A decoded picture as it comes from the decoder: YUV planes (or RGBA) in memory, or a frame still in the GPU
//! decoder's memory. Turning it into RGBA is the shader's job (`gl::Drawer`); swscale converts on the CPU only
//! formats the shader does not read (packed 4:2:2, palettes, big-endian, …). layout.rs: how the planes are read.

mod layout;
mod scaler;

use ffmpeg_next as ff;

pub use layout::{Kind, Layout};
pub(crate) use scaler::Scaler;

use crate::video::colour::Colour;
use crate::video::hw::GpuPicture;


/// A decoded picture
pub enum Picture {
    /// planes in memory, as the decoder made them (or RGBA from swscale)
    Memory(MemoryPicture),
    /// still in the GPU decoder's memory (hardware decoding)
    Gpu(GpuPicture),
}

impl Picture {
    pub fn width(&self) -> usize {
        match self {
            Picture::Memory(m) => m.width,
            Picture::Gpu(g) => g.width(),
        }
    }

    pub fn height(&self) -> usize {
        match self {
            Picture::Memory(m) => m.height,
            Picture::Gpu(g) => g.height(),
        }
    }

    /// the GPU decoded it (it may have been copied to memory since)
    pub fn decoded_on_gpu(&self) -> bool {
        match self {
            Picture::Memory(m) => m.from_gpu,
            Picture::Gpu(_) => true,
        }
    }
}

/// Planes in memory: the decoder's own buffers, kept alive by the frame
pub struct MemoryPicture {
    frame: ff::frame::Video,
    pub(crate) layout: Layout,
    pub(crate) width: usize,
    pub(crate) height: usize,
    from_gpu: bool,
}

/// One plane's bytes: `height` rows of `stride` bytes, the first row the top of the picture
pub struct PlaneBytes<'a> {
    pub data: &'a [u8],
    pub stride: usize,
}

impl MemoryPicture {
    pub fn layout(&self) -> Layout {
        self.layout
    }

    pub fn plane(&self, i: usize) -> PlaneBytes<'_> {
        PlaneBytes { data: self.frame.data(i), stride: self.frame.stride(i) }
    }
}


/// A decoded frame in memory as a picture: its planes as they are, or RGBA through swscale
pub(crate) fn from_frame(frame: ff::frame::Video, scaler: &mut Scaler, from_gpu: bool) -> Result<Picture, String> {
    let colour = Colour::of(&frame);
    let (width, height) = (frame.width() as usize, frame.height() as usize);
    let (frame, layout) = match Layout::of(frame.format(), colour) {
        Some(layout) => (frame, layout),
        None => (scaler.rgba(&frame, colour)?, Layout::of(ff::format::Pixel::RGBA, colour).unwrap()),
    };
    Ok(Picture::Memory(MemoryPicture { frame, layout, width, height, from_gpu }))
}

/// RGBA8 rows (top first) of a frame by swscale, with the frame's matrix and range
#[cfg(test)]
pub(crate) fn sws_rgba(frame: &ff::frame::Video) -> Result<Vec<u8>, String> {
    let out = Scaler::default().rgba(frame, Colour::of(frame))?;
    let (w, h, stride) = (frame.width() as usize, frame.height() as usize, out.stride(0));
    Ok((0..h).flat_map(|y| out.data(0)[y * stride..y * stride + w * 4].to_vec()).collect())
}
