//! YUV to RGB with the numbers swscale uses (`sws_getCoefficients`, `ff_yuv2rgb_c_init_tables`): the shader and
//! the CPU reference below compute the same `YuvToRgb`, so a frame looks as it did when swscale converted it.

use ffmpeg_next as ff;

/// The stream's YUV matrix
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matrix {
    Bt601,
    Bt709,
    Bt2020,
    Smpte240m,
}

/// How a picture's YUV values mean colours: the matrix, and full range (0..255) or limited (Y 16..235, UV 16..240)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colour {
    pub matrix: Matrix,
    pub full_range: bool,
}

/// rgb = rows · (yuv − offset), all in 8-bit units (0..255)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct YuvToRgb {
    pub rows: [[f32; 3]; 3],
    pub offset: [f32; 3],
}

impl Colour {
    /// The frame's tags; untagged: BT.709 from 720 lines up, BT.601 below (as Chrome guesses)
    pub(crate) fn of(frame: &ff::frame::Video) -> Colour {
        use ff::color::{Range, Space};
        let matrix = match frame.color_space() {
            Space::BT709 => Matrix::Bt709,
            Space::BT2020NCL | Space::BT2020CL => Matrix::Bt2020,
            Space::SMPTE240M => Matrix::Smpte240m,
            Space::BT470BG | Space::SMPTE170M | Space::FCC => Matrix::Bt601,
            _ if frame.height() >= 720 => Matrix::Bt709,
            _ => Matrix::Bt601,
        };
        use ff::format::Pixel::{YUVJ420P, YUVJ422P, YUVJ444P};
        let jpeg_format = matches!(frame.format(), YUVJ420P | YUVJ422P | YUVJ444P);
        Colour { matrix, full_range: frame.color_range() == Range::JPEG || jpeg_format }
    }

    /// swscale's colorspace constant (SWS_CS_*)
    pub(crate) fn sws_colorspace(&self) -> i32 {
        (match self.matrix {
            Matrix::Bt601 => ff::ffi::SWS_CS_ITU601,
            Matrix::Bt709 => ff::ffi::SWS_CS_ITU709,
            Matrix::Bt2020 => ff::ffi::SWS_CS_BT2020,
            Matrix::Smpte240m => ff::ffi::SWS_CS_SMPTE240M,
        }) as i32
    }

    /// The conversion swscale does for this colour (its integer coefficients, 16.16 fixed point)
    pub fn to_rgb(&self) -> YuvToRgb {
        // [crv, cbu, cgu, cgv]: for limited-range chroma
        let t = unsafe { std::slice::from_raw_parts(ff::ffi::sws_getCoefficients(self.sws_colorspace()), 4) };
        let k = |v: i32| v as f32 / 65536.0;
        let (mut crv, mut cbu, mut cgu, mut cgv) = (k(t[0]), k(t[1]), k(t[2]), k(t[3]));
        let (cy, oy) = if self.full_range {
            let s = 224.0 / 255.0;
            crv *= s;
            cbu *= s;
            cgu *= s;
            cgv *= s;
            (1.0, 0.0)
        } else {
            (255.0 / 219.0, 16.0)
        };
        YuvToRgb { rows: [[cy, 0.0, crv], [cy, -cgu, -cgv], [cy, cbu, 0.0]], offset: [oy, 128.0, 128.0] }
    }
}

impl YuvToRgb {
    /// RGB 0..1 (clamped) of one Y, U, V in 8-bit units: what the shader computes for a texel
    pub fn rgb(&self, yuv: [f32; 3]) -> [f32; 3] {
        let d = [yuv[0] - self.offset[0], yuv[1] - self.offset[1], yuv[2] - self.offset[2]];
        self.rows.map(|r| ((r[0] * d[0] + r[1] * d[1] + r[2] * d[2]) / 255.0).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::picture::sws_rgba;

    /// A 4:4:4 frame of the given YUV triples (one per pixel, a single row), converted by swscale, against `rgb`.
    fn compare(format: ff::format::Pixel, colour: Colour, pixels: &[[u16; 3]], depth: u32) {
        ff::init().unwrap();
        let w = pixels.len() as u32;
        let mut frame = ff::frame::Video::new(format, w, 2);
        frame.set_color_space(match colour.matrix {
            Matrix::Bt601 => ff::color::Space::BT470BG,
            Matrix::Bt709 => ff::color::Space::BT709,
            Matrix::Bt2020 => ff::color::Space::BT2020NCL,
            Matrix::Smpte240m => ff::color::Space::SMPTE240M,
        });
        frame.set_color_range(if colour.full_range { ff::color::Range::JPEG } else { ff::color::Range::MPEG });
        let bytes = if depth > 8 { 2 } else { 1 };
        for plane in 0..3 {
            let stride = frame.stride(plane);
            let data = frame.data_mut(plane);
            for row in 0..2 {
                for (x, p) in pixels.iter().enumerate() {
                    let at = row * stride + x * bytes;
                    data[at..at + bytes].copy_from_slice(&p[plane].to_le_bytes()[..bytes]);
                }
            }
        }
        let rgba = sws_rgba(&frame).unwrap();
        let m = colour.to_rgb();
        let unit = 2f32.powi(depth as i32 - 8);
        for (x, p) in pixels.iter().enumerate() {
            let want = m.rgb(p.map(|v| v as f32 / unit)).map(|c| (c * 255.0).round());
            let got = &rgba[x * 4..x * 4 + 3];
            for c in 0..3 {
                assert!((want[c] - got[c] as f32).abs() <= 1.0, "{format:?} {colour:?} yuv {p:?}: swscale {got:?}, ours {want:?}");
            }
        }
    }

    const SAMPLES: [[u16; 3]; 8] = [[16, 128, 128], [235, 128, 128], [81, 90, 240], [145, 54, 34], [41, 240, 110], [128, 160, 100], [0, 0, 0], [235, 240, 16]];

    #[test]
    fn same_colours_as_swscale_8_bit() {
        for matrix in [Matrix::Bt601, Matrix::Bt709, Matrix::Bt2020] {
            for full_range in [false, true] {
                compare(ff::format::Pixel::YUV444P, Colour { matrix, full_range }, &SAMPLES, 8);
            }
        }
    }

    #[test]
    fn same_colours_as_swscale_10_bit() {
        let samples = SAMPLES.map(|p| p.map(|v| v * 4 + 2));
        compare(ff::format::Pixel::YUV444P10LE, Colour { matrix: Matrix::Bt709, full_range: false }, &samples, 10);
    }
}
