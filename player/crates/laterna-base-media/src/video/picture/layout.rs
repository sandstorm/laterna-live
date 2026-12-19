//! How a picture's samples lie in its planes (`Layout`), and which FFmpeg pixel formats the shader reads as they are:
//! planar or semi-planar YUV of one depth (8 to 16 bits, little endian), with or without alpha, and RGBA / BGRA.

use ffmpeg_next as ff;

use crate::video::colour::Colour;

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
        let n = d.nb_components as usize;
        if d.flags & UNSUPPORTED as u64 != 0 || !(n == 3 || n == 4) {
            return None;
        }
        let c = &d.comp[..n];
        let (depth, shift) = (c[0].depth, c[0].shift);
        if c.iter().any(|k| k.depth != depth || k.shift != shift) || depth + shift > 16 {
            return None;
        }
        let bytes = if depth + shift > 8 { 2 } else { 1 };
        let alpha = n == 4;
        let kind = if is_planar(c, bytes, alpha) {
            Kind::Planar
        } else if is_semi_planar(c, bytes, alpha) {
            Kind::SemiPlanar
        } else {
            return None;
        };
        let scale = 1.0 / (1u32 << (depth + shift).saturating_sub(8)) as f32;
        let chroma_shift = (d.log2_chroma_w, d.log2_chroma_h);
        Some(Layout { kind, alpha, chroma_shift, bytes: bytes as u8, scale, colour })
    }
}

/// Pixel format flags of formats the shader does not read
const UNSUPPORTED: i32 = ff::ffi::AV_PIX_FMT_FLAG_BE
    | ff::ffi::AV_PIX_FMT_FLAG_PAL
    | ff::ffi::AV_PIX_FMT_FLAG_BITSTREAM
    | ff::ffi::AV_PIX_FMT_FLAG_HWACCEL
    | ff::ffi::AV_PIX_FMT_FLAG_RGB
    | ff::ffi::AV_PIX_FMT_FLAG_BAYER
    | ff::ffi::AV_PIX_FMT_FLAG_FLOAT
    | ff::ffi::AV_PIX_FMT_FLAG_XYZ;

/// The component alone in `plane`, one sample after the other
fn own_plane(k: &ff::ffi::AVComponentDescriptor, plane: i32, bytes: i32) -> bool {
    k.plane == plane && k.step == bytes && k.offset == 0
}

/// Y, U, V (and A) each in a plane of its own
fn is_planar(c: &[ff::ffi::AVComponentDescriptor], bytes: i32, alpha: bool) -> bool {
    own_plane(&c[0], 0, bytes)
        && own_plane(&c[1], 1, bytes)
        && own_plane(&c[2], 2, bytes)
        && (!alpha || own_plane(&c[3], 3, bytes))
}

/// Y in a plane, U then V interleaved in the second (not V then U: NV21 is swscale's), A in the third
fn is_semi_planar(c: &[ff::ffi::AVComponentDescriptor], bytes: i32, alpha: bool) -> bool {
    let (u, v) = (&c[1], &c[2]);
    let interleaved = u.plane == 1 && v.plane == 1 && u.step == 2 * bytes && v.step == 2 * bytes;
    let u_then_v = u.offset == 0 && v.offset == bytes;
    own_plane(&c[0], 0, bytes) && interleaved && u_then_v && (!alpha || own_plane(&c[3], 2, bytes))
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
