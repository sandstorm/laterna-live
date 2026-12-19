//! `Param`: a control of a source, and its kind.

use serde::Serialize;
use serde_json::Value as Json;

use crate::ParamValue;

/// What kind of control a parameter takes. As JSON: `"kind"` and the fields of its kind.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Param {
    pub name: String,
    pub label: String,
    #[serde(flatten)]
    pub kind: ParamKind,
    pub default: ParamValue,
}

impl Param {
    /// As JSON: {name, label, kind, default, min?, max?, values?, labels?}.
    pub fn to_json(&self) -> Json {
        serde_json::to_value(self).unwrap_or(Json::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn json_by_kind() {
        let param = |kind, default| Param { name: "n".into(), label: "N".into(), kind, default }.to_json();
        let float = param(ParamKind::Float { min: Some(0.0), max: None }, ParamValue::Float(1.0));
        assert_eq!(float, json!({"name": "n", "label": "N", "kind": "float", "min": 0.0, "max": null, "default": 1.0}));
        let choice = param(ParamKind::Choice { values: vec![0.0, 1.0], labels: vec!["a".into(), "b".into()] }, ParamValue::Float(0.0));
        assert_eq!(choice, json!({"name": "n", "label": "N", "kind": "choice", "values": [0.0, 1.0], "labels": ["a", "b"], "default": 0.0}));
        assert_eq!(param(ParamKind::Color, ParamValue::Color([1.0; 4])), json!({"name": "n", "label": "N", "kind": "color", "default": [1.0, 1.0, 1.0, 1.0]}));
    }
}
