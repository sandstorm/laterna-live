//! The pictures of a scene, whatever makes them: a cables patch, an ISF or a Shadertoy shader. One thread drives a
//! `Source`: it renders a frame at a time into a framebuffer, offers its controls (`params`) and takes their values,
//! and publishes numbers (a cables patch's number variables). What it may use of the machine it runs on comes with it
//! when it is loaded (`Env`).

mod param;
mod value;

pub use param::{Param, ParamKind};
pub use value::ParamValue;

/// How fast a scene's spectrums follow the sound: seconds to come up (`attack`) and to go down (`release`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundFollow {
    pub attack: f64,
    pub release: f64,
}

/// How a source runs, handed to it when it is loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Env {
    /// Live (a show): sound inputs open, Date.now() is the wall clock, a frame that never ends panics instead of
    /// blocking the thread that drives it, images it is given later are read in the background. Not live (a
    /// render): repeatable, with no devices and every clock from the frame time.
    pub live: bool,
    /// Math.random's seed
    pub seed: u32,
    /// Its sound inputs open (live, or a render that hears a sound file: `laterna-render --sound`); else they are silent.
    pub sound_inputs: bool,
}

impl Env {
    /// The frame protocol's Math.random seed (docs/protocol.md).
    pub const PROTOCOL_SEED: u32 = 1234567;

    /// A repeatable render.
    pub const fn render(seed: u32) -> Env {
        Env { live: false, seed, sound_inputs: false }
    }

    /// A repeatable render that hears the sound inputs (which the renderer feeds itself).
    pub const fn with_sound_inputs(self) -> Env {
        Env { sound_inputs: true, ..self }
    }

    /// A show.
    pub const fn live(seed: u32) -> Env {
        Env { live: true, seed, sound_inputs: true }
    }
}

/// What draws a scene's pictures, driven by one thread with its GL context current.
pub trait Source {
    /// Renders the frame `time` seconds after the start into `fbo` (a GL framebuffer name of the current context, at
    /// the size it was loaded for).
    fn frame(&mut self, time: f64, fbo: u32);
    /// How strongly it hears the sound inputs from the next frame on (1: as they are, 0: silence).
    fn set_audio_level(&mut self, _level: f32) {}
    /// How its spectrums follow the sound from the next frame on: up within `attack`, down within `release` seconds (the show's one
    /// setting for all scenes). None (a render): as the analyser gives them.
    fn set_sound_follow(&mut self, _follow: Option<SoundFollow>) {}
    /// Its controls.
    fn params(&self) -> Vec<Param> {
        vec![]
    }
    /// A control's value, from the next frame on.
    fn set_param(&mut self, _name: &str, _v: &ParamValue) {}
    /// A number it publishes (a cables patch: its number variables).
    fn number(&self, _name: &str) -> Option<f64> {
        None
    }
    /// Log lines since the last call.
    fn take_log(&mut self) -> Vec<String> {
        vec![]
    }
    /// What it can't do, if anything ("unsupported: …").
    fn note(&self) -> Option<String> {
        None
    }
}
