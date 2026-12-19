//! Image decoding via the zune crates (zune-png, zune-jpeg) and image-webp. The format comes from the
//! file content, as in the browser (exports ship WebP files named .jpg).
//! Output is RGBA8, top row first, straight alpha (what the browser hands WebGL with
//! premultiplyAlpha "none" and imageOrientation "none").

use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_core::result::DecodingResult;

pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

pub fn decode(bytes: &[u8]) -> Result<Rgba, String> {
    if bytes.starts_with(&[137, 80, 78, 71]) {
        png(bytes)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        jpeg(bytes)
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        webp(bytes)
    } else {
        Err("unsupported image format (PNG, JPEG and WebP are supported)".into())
    }
}

fn jpeg(bytes: &[u8]) -> Result<Rgba, String> {
    let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), opts);
    let mut data = d.decode().map_err(|e| format!("jpeg: {:?}", e))?;
    let info = d.info().ok_or("jpeg: no header")?;
    if let Some(icc) = d.icc_profile() {
        to_srgb(&icc, &mut data);
    }
    Ok(Rgba { width: info.width as u32, height: info.height as u32, data })
}

fn png(bytes: &[u8]) -> Result<Rgba, String> {
    let opts = DecoderOptions::default().png_set_strip_to_8bit(true).png_set_add_alpha_channel(true);
    let mut d = zune_png::PngDecoder::new_with_options(ZCursor::new(bytes), opts);
    let pixels = match d.decode().map_err(|e| format!("png: {:?}", e))? {
        DecodingResult::U8(v) => v,
        DecodingResult::U16(v) => v.iter().map(|x| (x >> 8) as u8).collect(),
        _ => return Err("png: unsupported sample type".into()),
    };
    let (w, h) = d.dimensions().ok_or("png: no header")?;
    let cs = d.colorspace().ok_or("png: no colorspace")?;
    let icc = d.info().and_then(|i| i.icc_profile.clone());
    let n = w * h;
    let data = match cs {
        ColorSpace::RGBA => pixels,
        ColorSpace::RGB => pixels.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        ColorSpace::LumaA => pixels.chunks(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        ColorSpace::Luma => pixels.iter().flat_map(|&l| [l, l, l, 255]).collect(),
        other => return Err(format!("png: unsupported colorspace {:?}", other)),
    };
    if data.len() != n * 4 {
        return Err(format!("png: unexpected buffer size {} for {}x{}", data.len(), w, h));
    }
    let mut data = data;
    if let (Some(icc), ColorSpace::RGB | ColorSpace::RGBA) = (icc, cs) {
        to_srgb(&icc, &mut data);
    }
    Ok(Rgba { width: w as u32, height: h as u32, data })
}

/// Chrome decodes images into sRGB (WebGL's UNPACK_COLORSPACE_CONVERSION is BROWSER_DEFAULT_WEBGL), so
/// RGBA8 pixels with an embedded RGB profile (macOS screenshots carry Display P3) are converted. Profiles that
/// map to sRGB anyway are left alone, so their pixels stay exact. Unreadable profiles are ignored.
fn to_srgb(icc: &[u8], rgba: &mut [u8]) {
    use moxcms::{ColorProfile, DataColorSpace, Layout, RenderingIntent, TransformOptions};
    let Ok(src) = ColorProfile::new_from_slice(icc) else { return };
    if src.color_space != DataColorSpace::Rgb {
        return;
    }
    let dst = ColorProfile::new_srgb();
    let opts = TransformOptions { rendering_intent: RenderingIntent::RelativeColorimetric, ..Default::default() };
    let Ok(t) = src.create_transform_8bit(Layout::Rgba, &dst, Layout::Rgba, opts) else { return };
    // an sRGB-equivalent profile: every probe colour (a 6×6×6 cube of RGB) comes back within 1
    let level = |n: u32| (n % 6 * 51) as u8;
    let probe: Vec<u8> = (0..216u32).flat_map(|i| [level(i), level(i / 6), level(i / 36), 255]).collect();
    let mut out = vec![0u8; probe.len()];
    if t.transform(&probe, &mut out).is_err() || probe.iter().zip(&out).all(|(a, b)| a.abs_diff(*b) <= 1) {
        return;
    }
    let mut dst_px = vec![0u8; rgba.len()];
    if t.transform(rgba, &mut dst_px).is_ok() {
        rgba.copy_from_slice(&dst_px);
    }
}

fn webp(bytes: &[u8]) -> Result<Rgba, String> {
    let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).map_err(|e| format!("webp: {e}"))?;
    let (w, h) = d.dimensions();
    let mut buf = vec![0u8; d.output_buffer_size().ok_or("webp: image too large")?];
    d.read_image(&mut buf).map_err(|e| format!("webp: {e}"))?;
    let data = if d.has_alpha() { buf } else { buf.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect() };
    Ok(Rgba { width: w, height: h, data })
}

#[cfg(test)]
mod tests {
    #[test]
    fn webp_named_jpg_from_the_corpus() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../.corpus/vihanpereraux_Phobia-Live-WebGL-Poster/assets/gradient.jpg");
        let Ok(bytes) = std::fs::read(path) else { return }; // corpus not fetched
        let img = super::decode(&bytes).unwrap();
        assert_eq!((img.width, img.height), (600, 337));
        assert_eq!(img.data.len(), 600 * 337 * 4);
        assert!(img.data.chunks(4).all(|p| p[3] == 255));
    }
}
