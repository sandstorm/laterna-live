//! What a live source shows, whatever made it: a cables patch (laterna-content-cables), an ISF or a Shadertoy shader
//! (laterna-content-isf, laterna-content-shadertoy). The switcher's source thread drives one `Content`: it renders a frame at a time
//! into a framebuffer, offers its controls (`params`, the switcher's SEL strip) and takes their values, and publishes
//! numbers (a cables patch's variables, e.g. `outSeconds` for a key's out animation).

use serde_json::{json, Value as Json};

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
    /// an image file: its name in the patch's folder (as the patch has it), or "show:<path>" in the show's folder
    Image,
}

/// A control of a content: its value is JSON (a number, a bool, [r, g, b, a], [x, y], a string).
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    pub label: String,
    pub kind: ParamKind,
    pub default: Json,
}

impl Param {
    /// For the web page: {name, label, kind, default, min?, max?, values?, labels?}.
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

/// A source's picture maker, driven by one thread with its GL context current.
pub trait Content {
    /// Renders the frame `time` seconds after the start into `fbo` (a GL framebuffer name of the current context, at
    /// the size it was loaded for).
    fn frame(&mut self, time: f64, fbo: u32);
    /// It runs live (called once it has loaded): a frame that never ends (a Repeat with a huge count) panics instead of
    /// holding up the show, and images it is given from now on are read in the background.
    fn set_live(&mut self) {}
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

