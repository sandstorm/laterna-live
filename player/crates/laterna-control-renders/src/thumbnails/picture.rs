//! A small, opaque copy of a rendered frame, and how much there is to see in it.

/// about this wide
const WIDTH: u32 = 320;
/// behind what is transparent
const BACKDROP: [u32; 3] = [0x1c, 0x1f, 0x2b];

pub type Picture = (u32, u32, Vec<u8>);

/// About WIDTH wide (the mean of each block), opaque. `px`: premultiplied RGBA.
pub fn small(w: u32, h: u32, px: &[u8]) -> Picture {
    let k = (w / WIDTH).max(1);
    let (sw, sh) = (w / k, h / k);
    let mut out = Vec::with_capacity((sw * sh * 4) as usize);
    for y in 0..sh {
        for x in 0..sw {
            let mut sum = [0u32; 4];
            for by in 0..k {
                for bx in 0..k {
                    let i = (((y * k + by) * w + x * k + bx) * 4) as usize;
                    (0..4).for_each(|c| sum[c] += px[i + c] as u32);
                }
            }
            let [r, g, b, a] = sum.map(|s| s / (k * k));
            for (c, v) in [r, g, b].into_iter().enumerate() {
                out.push((v + BACKDROP[c] * (255 - a) / 255).min(255) as u8);
            }
            out.push(255);
        }
    }
    (sw, sh, out)
}

/// How much there is to see: the spread of the brightness.
pub fn contrast((_, _, px): &Picture) -> f64 {
    let l: Vec<f64> = px.chunks_exact(4).map(|p| (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0).collect();
    let mean = l.iter().sum::<f64>() / l.len().max(1) as f64;
    // an even colour that is not black is a picture too
    let spread = (l.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / l.len().max(1) as f64).sqrt();
    spread.max(if mean > 45.0 { 3.0 } else { 0.0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures() {
        let half: Vec<u8> = (0..640 * 4).flat_map(|i| if i % 640 < 320 { [255, 255, 255, 255] } else { [0, 0, 0, 0] }).collect();
        let p = small(640, 4, &half);
        assert_eq!((p.0, p.1, &p.2[..4], &p.2[319 * 4..320 * 4]), (320, 2, &[255, 255, 255, 255][..], &[0x1c, 0x1f, 0x2b, 255][..]));
        assert!(contrast(&p) > 50.0);
        let even = |v: u8| small(4, 4, &[v, v, v, 255].repeat(16));
        assert!(contrast(&even(0)) < 2.0 && contrast(&small(4, 4, &[0; 64])) < 2.0, "black, or nothing at all");
        assert!(contrast(&even(120)) > 2.0);
    }
}
