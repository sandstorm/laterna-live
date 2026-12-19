//! The pictures of a scene, whatever makes them: a cables patch, an ISF or a Shadertoy shader. One thread drives a
//! `Source`: it renders a frame at a time into a framebuffer, offers its controls (`params`) and takes their values,
//! and publishes numbers (a cables patch's number variables). What it may use of the machine it runs on comes with it
//! when it is loaded (`Env`).

use serde_json::{json, Value as Json};

/// How a source runs, handed to it when it is loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Env {
    /// Live (a show): sound inputs open, Date.now() is the wall clock, a frame that never ends panics instead of
    /// blocking the thread that drives it, images it is given later are read in the background. Not live (a
    /// render): repeatable, with no devices and every clock from the frame time.
    pub live: bool,
    /// Math.random's seed
    pub seed: u32,
}

impl Env {
    /// The frame protocol's Math.random seed (docs/protocol.md).
    pub const PROTOCOL_SEED: u32 = 1234567;

    /// A repeatable render.
    pub const fn render(seed: u32) -> Env {
        Env { live: false, seed }
    }

    /// A show.
    pub const fn live(seed: u32) -> Env {
        Env { live: true, seed }
    }
}

/// What kind of control a parameter takes.
#[derive(Clone, Debug, PartialEq)]
pub enum ParamKind {
    /// a number; with a range: a slider
    Float { min: Option<f64>, max: Option<f64> },
    Bool,
    /// one of a few numbers, with labels (ISF "long")
    Choice { values: Vec<f64>, labels: Vec<String> },
    /// RGBA, 0..1 each
    Color,
    /// x, y
    Point { min: Option<[f64; 2]>, max: Option<[f64; 2]> },
    Text,
    /// a trigger: true for one frame (ISF "event")
    Event,
    /// an image file: its name in the source's folder (as the source names it), or "show:<path>" in the show's folder
    Image,
}

/// A control of a source: its value is JSON (a number, a bool, [r, g, b, a], [x, y], a string).
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    pub label: String,
    pub kind: ParamKind,
    pub default: Json,
}

impl Param {
    /// As JSON: {name, label, kind, default, min?, max?, values?, labels?}.
    pub fn to_json(&self) -> Json {
        let mut v = json!({"name": self.name, "label": self.label, "default": self.default});
        let kind = match &self.kind {
            ParamKind::Float { min, max } => {
                v["min"] = json!(min);
                v["max"] = json!(max);
                "float"
            }
            ParamKind::Bool => "bool",
            ParamKind::Choice { values, labels } => {
                v["values"] = json!(values);
                v["labels"] = json!(labels);
                "choice"
            }
            ParamKind::Color => "color",
            ParamKind::Point { min, max } => {
                v["min"] = json!(min);
                v["max"] = json!(max);
                "point"
            }
            ParamKind::Text => "text",
            ParamKind::Event => "event",
            ParamKind::Image => "image",
        };
        v["kind"] = json!(kind);
        v
    }
}

/// What draws a scene's pictures, driven by one thread with its GL context current.
pub trait Source {
    /// Renders the frame `time` seconds after the start into `fbo` (a GL framebuffer name of the current context, at
    /// the size it was loaded for).
    fn frame(&mut self, time: f64, fbo: u32);
    /// How strongly it hears the sound inputs from the next frame on (1: as they are, 0: silence).
    fn set_audio_level(&mut self, _level: f32) {}
    /// Its controls.
    fn params(&self) -> Vec<Param> {
        vec![]
    }
    /// A control's value (JSON as in `Param`), from the next frame on.
    fn set_param(&mut self, _name: &str, _v: &Json) {}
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

