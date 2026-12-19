//! Ops.Gl.ImageCompose.*: colour and channel effects.

mod alpha;
mod brightness_contrast;
mod clamp_texture;
mod color;
mod color_balance;
mod color_channel;
mod color_map;
mod desaturate;
mod gamma_correction;
mod hue;
mod invert;
mod levels;
mod lut_map;
mod pixel_color;
mod posterize;
mod rgb_multiply;
mod rgb_to_hsv_texture;
mod vibrance;

use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::effect;
use alpha::ALPHA;
use brightness_contrast::BRIGHTNESS_CONTRAST;
use clamp_texture::CLAMP_TEXTURE_V2;
use color::COLOR_V2;
use color_balance::COLOR_BALANCE_V2;
use color_channel::COLOR_CHANNEL_V3;
use color_map::color_map_v2;
use desaturate::DESATURATE;
use gamma_correction::GAMMA_CORRECTION_V2;
use hue::HUE;
use invert::INVERT_V2;
use levels::LEVELS_V2;
use lut_map::lut_map;
use pixel_color::PIXEL_COLOR;
use posterize::POSTERIZE_V2;
use rgb_multiply::RGB_MULTIPLY;
use rgb_to_hsv_texture::RGB_TO_HSV_TEXTURE;
use vibrance::VIBRANCE;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.ImageCompose.Alpha", |b| effect(b, &ALPHA));
    r.insert("Ops.Gl.ImageCompose.BrightnessContrast", |b| effect(b, &BRIGHTNESS_CONTRAST));
    r.insert("Ops.Gl.ImageCompose.ClampTexture_v2", |b| effect(b, &CLAMP_TEXTURE_V2));
    r.insert("Ops.Gl.ImageCompose.Color_v2", |b| effect(b, &COLOR_V2));
    r.insert("Ops.Gl.ImageCompose.ColorBalance_v2", |b| effect(b, &COLOR_BALANCE_V2));
    r.insert("Ops.Gl.ImageCompose.ColorChannel_v3", |b| effect(b, &COLOR_CHANNEL_V3));
    r.insert("Ops.Gl.ImageCompose.ColorMap_v2", color_map_v2);
    r.insert("Ops.Gl.ImageCompose.Desaturate", |b| effect(b, &DESATURATE));
    r.insert("Ops.Gl.ImageCompose.GammaCorrection_v2", |b| effect(b, &GAMMA_CORRECTION_V2));
    r.insert("Ops.Gl.ImageCompose.Hue", |b| effect(b, &HUE));
    r.insert("Ops.Gl.ImageCompose.Invert_v2", |b| effect(b, &INVERT_V2));
    r.insert("Ops.Gl.ImageCompose.Levels_v2", |b| effect(b, &LEVELS_V2));
    r.insert("Ops.Gl.ImageCompose.LUTMap", lut_map);
    r.insert("Ops.Gl.ImageCompose.PixelColor", |b| effect(b, &PIXEL_COLOR));
    r.insert("Ops.Gl.ImageCompose.Posterize_v2", |b| effect(b, &POSTERIZE_V2));
    r.insert("Ops.Gl.ImageCompose.RgbMultiply", |b| effect(b, &RGB_MULTIPLY));
    r.insert("Ops.Gl.ImageCompose.RgbToHsvTexture", |b| effect(b, &RGB_TO_HSV_TEXTURE));
    r.insert("Ops.Gl.ImageCompose.Vibrance", |b| effect(b, &VIBRANCE));
    r.insert("Ops.Gl.TextureEffects.BrightnessContrast", |b| effect(b, &BRIGHTNESS_CONTRAST));
    r.insert("Ops.Gl.TextureEffects.Hue", |b| effect(b, &HUE));
}
