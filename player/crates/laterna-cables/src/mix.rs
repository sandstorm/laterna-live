//! Cross-dissolve between patches (`laterna mix`): each layer is a full patch engine rendering into its own
//! offscreen texture; laterna-core's `Mixer` stacks the layer textures on the output framebuffer, each with an opacity.

use crate::engine::Engine;
use crate::gl::{Gl, GLuint};
use laterna_core::mixer::{Curve, Mixer, RenderTarget};

pub struct Layer {
    pub engine: Engine,
    pub target: RenderTarget,
    /// Patch-clock frame counter of this layer (its own time starts when it first renders).
    pub frames: u64,
    /// its weight in the mix (0: hidden and paused)
    pub opacity: f32,
}

/// Patch layers and the mixer that blends them.
pub struct Mix {
    pub mixer: Mixer,
    pub layers: Vec<Layer>,
}

impl Mix {
    pub fn new(g: &Gl) -> Result<Mix, String> {
        Ok(Mix { mixer: Mixer::new(g)?, layers: vec![] })
    }

    pub fn add_layer(&mut self, mut engine: Engine, width: i32, height: i32) -> Result<usize, String> {
        let target = RenderTarget::new(&engine.cgl.gl, width, height)?;
        engine.cgl.target_fbo = target.fbo;
        self.layers.push(Layer { engine, target, frames: 0, opacity: 0.0 });
        Ok(self.layers.len() - 1)
    }

    /// Renders every visible layer one frame further, then mixes them into `out_fbo` as the switcher mixes its
    /// program (`weighted_sum`: each layer * its opacity, alpha included).
    pub fn frame(&mut self, g: &Gl, clock_base: f64, fps: f64, out_fbo: GLuint, width: i32, height: i32) {
        for layer in &mut self.layers {
            if layer.opacity <= 0.0 {
                continue; // hidden layers are paused (and keep their place in time)
            }
            layer.frames += 1;
            layer.engine.frame(clock_base + layer.frames as f64 / fps);
        }
        let weights: Vec<(GLuint, f32)> = self.layers.iter().map(|l| (l.target.texture, l.opacity)).collect();
        self.mixer.weighted_sum(g, out_fbo, width, height, &weights);
    }
}

/// A scheduled cross-dissolve from `from` to `to`, in output-clock seconds.
pub struct Crossfade {
    pub from: usize,
    pub to: usize,
    pub start: f64,
    pub duration: f64,
    pub curve: Curve,
}

impl Crossfade {
    /// Sets the layers' weights for output time `t` (seconds since the mix started): `from` * (1 - p) + `to` * p,
    /// as the switcher's AUTO.
    pub fn apply(&self, mix: &mut Mix, t: f64) {
        let p = if self.duration <= 0.0 { if t >= self.start { 1.0 } else { 0.0 } } else { (t - self.start) / self.duration };
        let o = self.curve.apply(p) as f32;
        mix.layers[self.from].opacity = 1.0 - o;
        mix.layers[self.to].opacity = o;
    }
}
