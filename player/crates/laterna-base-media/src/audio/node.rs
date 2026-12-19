//! An audio input with a gain on the way, as a Web Audio node sees it.

use std::sync::Arc;

use super::input::AudioIn;

/// An audio source and the gain applied on the way (gain, volume, mute).
pub struct AudioNode {
    pub input: Option<Arc<AudioIn>>,
    pub gain: f64,
}

impl AudioNode {
    pub fn samples(&self, n: usize) -> Vec<f32> {
        match &self.input {
            Some(i) => i.latest(n).into_iter().map(|s| s * self.gain as f32).collect(),
            None => vec![0.0; n],
        }
    }
    pub fn sample_rate(&self) -> f64 {
        self.input.as_ref().map_or(48000.0, |i| i.sample_rate())
    }
}
