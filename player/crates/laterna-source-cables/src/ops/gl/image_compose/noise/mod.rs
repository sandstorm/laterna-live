//! Ops.Gl.ImageCompose.Noise.*: noise textures.

mod cellular_noise;
mod fbm_noise;
mod gabor_noise;
mod glitch_noise;
mod grain;
mod hexagon_noise;
mod layer_noise;
mod noise;
mod perlin_noise;
mod pixel_noise;
mod polka_dot_noise;
mod shardnoise;
mod simplex_noise;
mod spec_hooks;
mod triangle_noise;
mod value_noise;
mod voronoise;
mod worley_noise;

use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::effect;
use cellular_noise::CELLULAR_NOISE_V2;
use fbm_noise::FBM_NOISE_V2;
use gabor_noise::GABOR_NOISE;
use glitch_noise::{GLITCH_NOISE_V1, GLITCH_NOISE_V2};
use grain::GRAIN;
use hexagon_noise::HEXAGON_NOISE_V2;
use layer_noise::LAYER_NOISE_V3;
use noise::NOISE_V2;
use perlin_noise::PERLIN_NOISE_V2;
use pixel_noise::PIXEL_NOISE_V3;
use polka_dot_noise::POLKA_DOT_NOISE_V2;
use shardnoise::SHARDNOISE;
use simplex_noise::SIMPLEX_NOISE_V2;
use triangle_noise::TRIANGLE_NOISE_V2;
use value_noise::VALUE_NOISE_V2;
use voronoise::VORONOISE_V2;
use worley_noise::WORLEY_NOISE_V2;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.ImageCompose.Noise.CellularNoise_v2", |b| effect(b, &CELLULAR_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.FBMNoise_v2", |b| effect(b, &FBM_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.GaborNoise", |b| effect(b, &GABOR_NOISE));
    r.insert("Ops.Gl.ImageCompose.Noise.GlitchNoise_v2", |b| effect(b, &GLITCH_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.GlitchNoise", |b| effect(b, &GLITCH_NOISE_V1));
    r.insert("Ops.Gl.ImageCompose.Noise.Grain", |b| effect(b, &GRAIN));
    r.insert("Ops.Gl.ImageCompose.Noise.HexagonNoise_v2", |b| effect(b, &HEXAGON_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.LayerNoise_v3", |b| effect(b, &LAYER_NOISE_V3));
    r.insert("Ops.Gl.ImageCompose.Noise.Noise_v2", |b| effect(b, &NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.PerlinNoise_v2", |b| effect(b, &PERLIN_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.PixelNoise_v3", |b| effect(b, &PIXEL_NOISE_V3));
    r.insert("Ops.Gl.ImageCompose.Noise.PolkaDotNoise_v2", |b| effect(b, &POLKA_DOT_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.Shardnoise", |b| effect(b, &SHARDNOISE));
    r.insert("Ops.Gl.ImageCompose.Noise.SimplexNoise_v2", |b| effect(b, &SIMPLEX_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.TriangleNoise_v2", |b| effect(b, &TRIANGLE_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.ValueNoise_v2", |b| effect(b, &VALUE_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.Voronoise_v2", |b| effect(b, &VORONOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.WorleyNoise_v2", |b| effect(b, &WORLEY_NOISE_V2));
    r.insert("Ops.Gl.TextureEffects.Noise.GlitchNoise", |b| effect(b, &GLITCH_NOISE_V1));
    r.insert("Ops.Gl.TextureEffects.Noise.Noise_v2", |b| effect(b, &NOISE_V2));
}
