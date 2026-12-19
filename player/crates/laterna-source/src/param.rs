//! `Param`: a control of a source, and its kind.

use serde_json::{json, Value as Json};

use crate::ParamValue;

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

/// A control of a source; its values are `ParamValue`s that `fit` its kind.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    pub label: String,
    pub kind: ParamKind,
    pub default: ParamValue,
}

impl Param {
    /// As JSON: {name, label, kind, default, min?, max?, values?, labels?}.
    pub fn to_json(&self) -> Json {
        let mut v = json!({"name": self.name, "label": self.label, "default": self.default.to_json()});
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
