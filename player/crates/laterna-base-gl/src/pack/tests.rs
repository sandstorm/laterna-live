use super::*;
use crate::{self as gl, OffscreenGlContext, RenderTarget};

/// BGRA to 2vuy on the CPU, in integer maths, for comparison
fn row_2vuy(s: &[u8], key: bool, rec601: bool) -> Vec<u8> {
    let (yr, yg, yb) = if rec601 { (16829, 33039, 6416) } else { (11966, 40254, 4064) };
    let (ur, ug, ub) = if rec601 { (-9714, -19070, 28784) } else { (-6596, -22189, 28784) };
    let (vr, vg, vb) = if rec601 { (28784, -24103, -4681) } else { (28784, -26145, -2639) };
    let mut d = vec![];
    for p in s.chunks_exact(8) {
        let (p0, p1) = (&p[..4], &p[4..]);
        if key {
            d.extend([128, (16 + (p0[3] as i32 * 219 + 127) / 255) as u8, 128, (16 + (p1[3] as i32 * 219 + 127) / 255) as u8]);
            continue;
        }
        let [b0, g0, r0] = [p0[0] as i32, p0[1] as i32, p0[2] as i32];
        let [b1, g1, r1] = [p1[0] as i32, p1[1] as i32, p1[2] as i32];
        let y0 = 16 + ((yr * r0 + yg * g0 + yb * b0 + 32768) >> 16);
        let y1 = 16 + ((yr * r1 + yg * g1 + yb * b1 + 32768) >> 16);
        let (r, g, b) = ((r0 + r1) / 2, (g0 + g1) / 2, (b0 + b1) / 2);
        let u = 128 + ((ur * r + ug * g + ub * b + 32768) >> 16);
        let v = 128 + ((vr * r + vg * g + vb * b + 32768) >> 16);
        d.extend([u as u8, y0 as u8, v as u8, y1 as u8]);
    }
    d
}

#[test]
fn packs_like_the_cpu_conversion() {
    let _gl = crate::TEST_LOCK.lock();
    let (w, h) = (64, 8);
    let hl = OffscreenGlContext::new(w, h).expect("GL");
    let g = &hl.gl;
    // a frame with every kind of value: premultiplied colours, ramps, extremes; rows top first
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for (i, p) in rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % w as usize) as u32, (i / w as usize) as u32);
        let a = ((x * 37 + y * 101) % 256) as u8;
        let c = |k: u32| ((k * 255 / 255) as u32 * a as u32 / 255) as u8;
        p.copy_from_slice(&[c((x * 13 + y * 7) % 256), c((x * 29) % 256), c((y * 61 + x) % 256), a]);
    }
    rgba[0..8].copy_from_slice(&[255, 255, 255, 255, 0, 0, 0, 0]);
    let src = RenderTarget::new(g, w, h).unwrap();
    unsafe {
        (g.BindTexture)(gl::TEXTURE_2D, src.texture);
        // GL rows bottom-up
        let flipped: Vec<u8> = rgba.chunks_exact((w * 4) as usize).rev().flatten().copied().collect();
        (g.TexSubImage2D)(gl::TEXTURE_2D, 0, 0, 0, w, h, gl::RGBA, gl::UNSIGNED_BYTE, flipped.as_ptr() as *const _);
    }
    let bgra: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
    for (format, key) in [
        (Format::Yuv422 { rec601: false }, false),
        (Format::Yuv422 { rec601: false }, true),
        (Format::Yuv422 { rec601: true }, false),
        (Format::Bgra, false),
        (Format::Bgra, true),
    ] {
        let mut p = Packer::new(g, w, h, format, key).unwrap();
        let mut got = None;
        for _ in 0..RING {
            p.push(g, src.fbo, |b, stride| got = Some((b.to_vec(), stride)));
        }
        let (got, stride) = got.expect("a frame after RING pushes");
        assert_eq!(stride, p.row_bytes());
        let want: Vec<u8> = bgra
            .chunks_exact((w * 4) as usize)
            .flat_map(|row| match format {
                Format::Yuv422 { rec601 } => row_2vuy(row, key, rec601),
                Format::Bgra if key => row.chunks_exact(4).flat_map(|q| [q[3], q[3], q[3], 255]).collect(),
                Format::Bgra => row.to_vec(),
            })
            .collect();
        assert_eq!(got.len(), want.len(), "{:?} key {}", format, key);
        let bad = got.iter().zip(&want).filter(|(a, b)| a != b).count();
        assert_eq!(bad, 0, "{:?} key {}: {} bytes differ; first row got {:?} want {:?}", format, key, bad, &got[..16], &want[..16]);
        p.delete(g);
    }
}
