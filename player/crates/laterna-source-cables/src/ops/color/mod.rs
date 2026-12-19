//! Ops.Color.*: colour conversion and palettes.

mod color_palettes;
mod hex_digits;
mod hex_to_rgb;
mod hsb_to_rgb;
mod palettes;

use crate::ops::Registry;
use color_palettes::color_palettes;
use hex_to_rgb::hex_to_rgb_v2;
use hsb_to_rgb::hsb_to_rgb;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Color.ColorPalettes", color_palettes);
    r.insert("Ops.Color.HexToRGB_v2", hex_to_rgb_v2);
    r.insert("Ops.Color.HSBtoRGB", hsb_to_rgb);
}
