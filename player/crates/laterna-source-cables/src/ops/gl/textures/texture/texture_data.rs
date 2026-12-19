//! Texture settings from port strings, and pixel data as CGL.Texture takes it.

use crate::texture::{Filter, PixelFormat, Wrap};

pub(crate) fn filter_of(s: &str, current: Filter) -> Filter {
    match s {
        "nearest" => Filter::Nearest,
        "linear" => Filter::Linear,
        "mipmap" => Filter::Mipmap,
        _ => current,
    }
}

pub(crate) fn wrap_of(s: &str, current: Wrap) -> Wrap {
    match s {
        "repeat" => Wrap::Repeat,
        "mirrored repeat" => Wrap::MirroredRepeat,
        "clamp to edge" => Wrap::ClampToEdge,
        _ => current,
    }
}

pub(crate) fn hdr_format(hdr: bool) -> PixelFormat {
    // isFloatingPointTexture: PFORMATSTR_RGBA32F
    if hdr { PixelFormat::Rgba32F } else { PixelFormat::Rgba8 }
}

/// Writing a JavaScript number into a Uint8Array (ToUint8: truncate, modulo 256).
pub(crate) fn to_u8(x: f64) -> u8 {
    if !x.is_finite() {
        return 0;
    }
    (x.trunc().rem_euclid(256.0)) as u8
}

/// texture.initFromData with flip on (the CGL.Texture default): UNPACK_FLIP_Y_WEBGL reverses rows.
pub(crate) fn flip_rows<T: Copy>(data: &[T], row: usize) -> Vec<T> {
    data.chunks(row).rev().flatten().copied().collect()
}
