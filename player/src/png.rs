//! PNG output for frames (zune-png encoder).

use zune_core::bit_depth::BitDepth;
use zune_core::colorspace::ColorSpace;
use zune_core::options::EncoderOptions;

pub fn encode_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let opts = EncoderOptions::new(width as usize, height as usize, ColorSpace::RGBA, BitDepth::Eight);
    let mut out = Vec::new();
    zune_png::PngEncoder::new(rgba, opts).encode(&mut out).expect("png encode");
    out
}
