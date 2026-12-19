//! A decoded picture as it comes from the decoder: YUV planes (or RGBA) in memory, or a frame still in the GPU
//! decoder's memory. Turning it into RGBA is the shader's job (`gl::Drawer`); swscale converts on the CPU only
//! formats the shader does not read (packed 4:2:2, palettes, big-endian, …).

use ffmpeg_next as ff;

use super::colour::Colour;
use super::hw::GpuPicture;

/// How the samples of a picture lie in its planes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Y, U, V each in a plane of its own (then A, when `alpha`)
    Planar,
    /// Y in one plane, U and V interleaved in the second (NV12, P010; then A, when `alpha`)
    SemiPlanar,
    /// one plane of RGBA texels
    Rgba,
    /// one plane of BGRA texels
    Bgra,
}

/// What the shader needs to know to read a picture's planes
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub kind: Kind,
    pub alpha: bool,
    /// log2 of the chroma subsampling, horizontally and vertically (4:2:0: (1, 1))
    pub chroma_shift: (u8, u8),
    /// bytes a sample: 1, or 2 (little endian, more than 8 bits)
    pub bytes: u8,
    /// a stored sample × `scale` = its value in 8-bit units (10 bit: 1/4; P010, 10 bits in the top of 16: 1/256)
    pub scale: f32,
    pub colour: Colour,
}

impl Layout {
    /// samples (texels) wide and high of plane `i` of a `w`×`h` picture
    pub fn plane_size(&self, i: usize, w: usize, h: usize) -> (usize, usize) {
        let chroma = match self.kind {
            Kind::Planar => i == 1 || i == 2,
            Kind::SemiPlanar => i == 1,
            Kind::Rgba | Kind::Bgra => false,
        };
        if chroma {
            (-((-(w as isize)) >> self.chroma_shift.0) as usize, -((-(h as isize)) >> self.chroma_shift.1) as usize)
        } else {
            (w, h)
        }
    }

    /// how many planes it has
    pub fn planes(&self) -> usize {
        match self.kind {
            Kind::Planar => 3 + self.alpha as usize,
            Kind::SemiPlanar => 2 + self.alpha as usize,
            Kind::Rgba | Kind::Bgra => 1,
        }
    }

    /// samples per texel of plane `i` (2: interleaved U and V; 4: RGBA)
    pub fn components(&self, i: usize) -> usize {
        match self.kind {
            Kind::SemiPlanar if i == 1 => 2,
            Kind::Rgba | Kind::Bgra => 4,
            _ => 1,
        }
    }

    /// The layout the shader reads for an FFmpeg pixel format, None for formats only swscale reads.
    pub(crate) fn of(format: ff::format::Pixel, colour: Colour) -> Option<Layout> {
        use ff::ffi::*;
        let rgb = |kind| Some(Layout { kind, alpha: true, chroma_shift: (0, 0), bytes: 1, scale: 1.0, colour });
        match format {
            ff::format::Pixel::RGBA => return rgb(Kind::Rgba),
            ff::format::Pixel::BGRA => return rgb(Kind::Bgra),
            _ => {}
        }
        let d = unsafe { av_pix_fmt_desc_get(format.into()).as_ref()? };
        let unsupported = AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PAL | AV_PIX_FMT_FLAG_BITSTREAM | AV_PIX_FMT_FLAG_HWACCEL | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BAYER | AV_PIX_FMT_FLAG_FLOAT | AV_PIX_FMT_FLAG_XYZ;
        let n = d.nb_components as usize;
        if d.flags & unsupported as u64 != 0 || !(n == 3 || n == 4) {
            return None;
        }
        let c = &d.comp[..n];
        let (depth, shift) = (c[0].depth, c[0].shift);
        if c.iter().any(|k| k.depth != depth || k.shift != shift) || depth + shift > 16 {
            return None;
        }
        let bytes = if depth + shift > 8 { 2 } else { 1 };
        let alpha = n == 4;
        let own_plane = |k: &AVComponentDescriptor, plane| k.plane == plane && k.step == bytes && k.offset == 0;
        let kind = if own_plane(&c[0], 0) && own_plane(&c[1], 1) && own_plane(&c[2], 2) && (!alpha || own_plane(&c[3], 3)) {
            Kind::Planar
        } else if own_plane(&c[0], 0) && c[1].plane == 1 && c[2].plane == 1 && c[1].step == 2 * bytes && c[2].step == 2 * bytes && c[1].offset == 0 && c[2].offset == bytes && (!alpha || own_plane(&c[3], 2)) {
            Kind::SemiPlanar
        } else {
            return None;
        };
        let scale = 1.0 / (1u32 << (depth + shift).saturating_sub(8)) as f32;
        Some(Layout { kind, alpha, chroma_shift: (d.log2_chroma_w, d.log2_chroma_h), bytes: bytes as u8, scale, colour })
    }
}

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

/// swscale to RGBA for the formats the shader does not read, made again when the format or size changes
#[derive(Default)]
pub(crate) struct Scaler(Option<((ff::format::Pixel, u32, u32, Colour), ff::software::scaling::Context)>);

impl Scaler {
    fn rgba(&mut self, frame: &ff::frame::Video, colour: Colour) -> Result<ff::frame::Video, String> {
        let key = (frame.format(), frame.width(), frame.height(), colour);
        if self.0.as_ref().map(|s| s.0) != Some(key) {
            let (w, h) = (frame.width(), frame.height());
            use ff::software::scaling::Flags;
            let mut ctx = ff::software::scaling::Context::get(frame.format(), w, h, ff::format::Pixel::RGBA, w, h, Flags::BILINEAR | Flags::ACCURATE_RND | Flags::FULL_CHR_H_INT)
                .map_err(|e| e.to_string())?;
            unsafe {
                let coefs = ff::ffi::sws_getCoefficients(colour.sws_colorspace());
                let dst = ff::ffi::sws_getCoefficients(ff::ffi::SWS_CS_DEFAULT as i32);
                ff::ffi::sws_setColorspaceDetails(ctx.as_mut_ptr(), coefs, colour.full_range as i32, dst, 1, 0, 1 << 16, 1 << 16);
            }
            self.0 = Some((key, ctx));
        }
        let mut out = ff::frame::Video::empty();
        self.0.as_mut().unwrap().1.run(frame, &mut out).map_err(|e| e.to_string())?;
        Ok(out)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::colour::Matrix;

    #[test]
    fn layouts_of_common_formats() {
        let c = Colour { matrix: Matrix::Bt709, full_range: false };
        let l = |f| Layout::of(f, c).map(|l| (l.kind, l.alpha, l.chroma_shift, l.bytes, l.scale));
        use ff::format::Pixel as P;
        assert_eq!(l(P::YUV420P), Some((Kind::Planar, false, (1, 1), 1, 1.0)));
        assert_eq!(l(P::YUVA444P10LE), Some((Kind::Planar, true, (0, 0), 2, 0.25)));
        assert_eq!(l(P::NV12), Some((Kind::SemiPlanar, false, (1, 1), 1, 1.0)));
        assert_eq!(l(P::P010LE), Some((Kind::SemiPlanar, false, (1, 1), 2, 1.0 / 256.0)));
        assert_eq!(l(P::YUV422P10LE), Some((Kind::Planar, false, (1, 0), 2, 0.25)));
        assert_eq!(l(P::BGRA), Some((Kind::Bgra, true, (0, 0), 1, 1.0)));
        // swscale's: packed, swapped chroma, big endian
        assert_eq!(l(P::UYVY422), None);
        assert_eq!(l(P::NV21), None);
        assert_eq!(l(P::YUV420P10BE), None);
    }

    #[test]
    fn chroma_planes_round_up() {
        let c = Colour { matrix: Matrix::Bt709, full_range: false };
        let l = Layout::of(ff::format::Pixel::YUV420P, c).unwrap();
        assert_eq!(l.plane_size(0, 5, 3), (5, 3));
        assert_eq!(l.plane_size(1, 5, 3), (3, 2));
    }
}
