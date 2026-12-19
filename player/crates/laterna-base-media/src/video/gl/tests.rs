use ffmpeg_next as ff;
use laterna_base_gl::{OffscreenGlContext, RenderTarget};

use super::*;
use crate::video::picture::{from_frame, sws_rgba, Scaler};

const W: u32 = 33;
const H: u32 = 17;

/// a frame of `format` with every sample a different value in its range (8-bit data scaled up)
fn frame(format: ff::format::Pixel, full_range: bool) -> ff::frame::Video {
    let mut f = ff::frame::Video::new(format, W, H);
    f.set_color_space(ff::color::Space::BT709);
    f.set_color_range(if full_range { ff::color::Range::JPEG } else { ff::color::Range::MPEG });
    let d = unsafe { ff::ffi::av_pix_fmt_desc_get(format.into()).as_ref().unwrap() };
    let (depth, shift) = (d.comp[0].depth as u32, d.comp[0].shift as u32);
    let mut seed = 12345u32;
    for p in 0..f.planes() {
        let rows = f.plane_height(p) as usize;
        let stride = f.stride(p);
        let data = f.data_mut(p);
        for y in 0..rows {
            for x in (0..stride).step_by(if depth + shift > 8 { 2 } else { 1 }) {
                seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
                let v8 = 16 + (seed >> 16) % 224;
                if depth + shift > 8 {
                    let v = ((v8 << (depth - 8)) | (seed & 3)) << shift;
                    data[y * stride + x..y * stride + x + 2].copy_from_slice(&(v as u16).to_le_bytes());
                } else {
                    data[y * stride + x] = v8 as u8;
                }
            }
        }
    }
    f
}

/// the shader's RGBA against swscale's, for formats it reads and one it does not
#[test]
fn shader_matches_swscale() {
    let _gl = laterna_base_gl::TEST_LOCK.lock();
    ff::init().unwrap();
    let ctx = OffscreenGlContext::new(W as i32, H as i32).unwrap();
    let g = &ctx.gl;
    let target = RenderTarget::new(g, W as i32, H as i32).unwrap();
    let mut drawer = Drawer::new(g);
    use ff::format::Pixel as P;
    for (format, full) in [(P::YUV420P, false), (P::YUV420P, true), (P::YUVJ422P, true), (P::YUV444P, false), (P::NV12, false), (P::YUV420P10LE, false), (P::P010LE, false), (P::YUVA444P10LE, false), (P::YUVA420P, false), (P::BGRA, false), (P::UYVY422, false)] {
        let f = frame(format, full);
        let want = sws_rgba(&f).unwrap();
        let picture = from_frame(f, &mut Scaler::default(), false).unwrap();
        assert_eq!(drawer.draw(&picture, target.texture, true), Ok(Drawn::Uploaded));
        let got = ctx.read_rgba_from(target.fbo);
        let worst = want.iter().zip(&got).map(|(a, b)| (*a as i32 - *b as i32).abs()).max().unwrap();
        assert!(worst <= 1, "{format:?} full range {full}: off by up to {worst} (swscale {:?}…, shader {:?}…)", &want[..8], &got[..8]);
    }
    drop(drawer);
    target.delete(g);
}
