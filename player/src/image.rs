//! Image decoding via the zune crates (zune-png, zune-jpeg).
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
    } else {
        Err("unsupported image format (PNG and JPEG are supported)".into())
    }
}

fn jpeg(bytes: &[u8]) -> Result<Rgba, String> {
    let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), opts);
    let data = d.decode().map_err(|e| format!("jpeg: {:?}", e))?;
    let info = d.info().ok_or("jpeg: no header")?;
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
    Ok(Rgba { width: w as u32, height: h as u32, data })
}
