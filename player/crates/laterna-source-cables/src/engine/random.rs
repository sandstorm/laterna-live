//! Math.random as a seeded LCG, and the random textures of CGL.

use std::rc::Rc;
use super::graph::Engine;

/// Math.random: the LCG of the conformance protocol. Only op code draws from it (the reference page
/// gives cables' internal uuids a generator of their own, see docs/protocol.md).
pub struct Lcg(u32);

impl Lcg {
    pub fn new(seed: u32) -> Lcg {
        Lcg(seed)
    }
    pub fn next(&mut self) -> f64 {
        RANDOM_DRAWS.with(|n| n.set(n.get() + 1));
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 as f64 / 4294967296.0
    }
}

/// Seed of the generator that fills cables' random textures, fresh for each (protocol.ts RANDOM_TEXTURE_SEED).
pub const RANDOM_TEXTURE_SEED: u32 = 2345678;

thread_local! {
    static RANDOM_DRAWS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Debugging aid (CONF_TRACE_RANDOM=1): Math.random draws so far on this thread; compare with the
/// reference's trace.
pub fn random_draws() -> u64 {
    RANDOM_DRAWS.with(|n| n.get())
}

impl Engine {
    /// Texture.getRandomTexture(cgl): created on first use from 256*256*3 random draws
    /// (getDefaultTextureData "randomUInt"), nearest + repeat. The numbers come from a fresh generator
    /// of their own (RANDOM_TEXTURE_SEED, as on the reference page), not from Math.random.
    pub fn random_texture(&mut self) -> Rc<crate::texture::Texture> {
        if let Some(t) = &self.cgl.random_texture {
            return t.clone();
        }
        use crate::texture::{Filter, PixelFormat, Texture, Wrap};
        const SIZE: usize = 256;
        let mut data = vec![255u8; SIZE * SIZE * 4];
        let mut seed = RANDOM_TEXTURE_SEED;
        for px in data.chunks_exact_mut(4) {
            for c in &mut px[..3] {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                *c = (seed as f64 / 4294967296.0 * 255.0) as u8; // Uint8Array store truncates
            }
        }
        // initFromData uploads with UNPACK_FLIP_Y (textures flip by default), which WebGL applies
        // to typed arrays too: the first row drawn ends up as the top row.
        {
            let row = SIZE * 4;
            let flipped: Vec<u8> = data.chunks_exact(row).rev().flatten().copied().collect();
            data = flipped;
        }
        let t = Texture::new(&self.cgl.gl, SIZE as i32, SIZE as i32, Filter::Nearest, Wrap::Repeat, PixelFormat::Rgba8, Some(&data));
        self.cgl.random_texture = Some(t.clone());
        t
    }

    /// Math.seededRandom() (extendjs.js): LCG on Math.randomSeed; a seed of 0 is first replaced
    /// by Math.random() * 999.
    pub fn seeded_random(&mut self) -> f64 {
        if self.random_seed == 0.0 {
            self.random_seed = self.random.next() * 999.0;
        }
        self.random_seed = (self.random_seed * 9301.0 + 49297.0) % 233280.0;
        self.random_seed / 233280.0
    }
}
