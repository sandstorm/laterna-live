//! The inputs as controls (`Param`s) and their values before any is set.

use std::path::Path;

use laterna_source::{Param, ParamKind, ParamValue};
use serde_json::Value as Json;

use crate::doc::{self, Doc, Kind};

/// An input's value before any is set: DEFAULT (or IDENTITY) if it fits, else what its type starts at.
pub(crate) fn default_of(i: &doc::Input) -> ParamValue {
    let given = ParamValue::from_json(&i.default).ok();
    match (i.kind, given) {
        (Kind::Event | Kind::Bool, Some(v)) if v.as_f64().is_some() => ParamValue::Bool(v.as_f64() != Some(0.0)),
        (_, Some(v)) if v.fits(&kind_of(i)) => v,
        (Kind::Event | Kind::Bool, _) => ParamValue::Bool(false),
        (Kind::Long, _) => ParamValue::Float(i.values.first().copied().unwrap_or(0.0)),
        (Kind::Float, _) => ParamValue::Float(i.min.as_f64().unwrap_or(0.0)),
        (Kind::Point2D, _) => ParamValue::Point([0.0, 0.0]),
        _ => ParamValue::Color([0.0, 0.0, 0.0, 1.0]),
    }
}

/// The control an input is (not an image or audio input).
fn kind_of(i: &doc::Input) -> ParamKind {
    let pt = |v: &Json| Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?]);
    match i.kind {
        Kind::Event => ParamKind::Event,
        Kind::Bool => ParamKind::Bool,
        Kind::Long => ParamKind::Choice { values: i.values.clone(), labels: choice_labels(i) },
        Kind::Float => ParamKind::Float { min: i.min.as_f64().or(Some(0.0)), max: i.max.as_f64().or(Some(1.0)) },
        Kind::Point2D => ParamKind::Point { min: pt(&i.min), max: pt(&i.max) },
        _ => ParamKind::Color,
    }
}

/// The controls of a document: its inputs but images and audio.
pub fn params(doc: &Doc) -> Vec<Param> {
    doc.inputs
        .iter()
        .filter(|i| !i.is_image())
        .map(|i| Param {
            name: i.name.clone(),
            label: i.label.clone().unwrap_or_else(|| i.name.clone()),
            kind: kind_of(i),
            default: default_of(i),
        })
        .collect()
}

/// A long input's LABELS, or its VALUES as text when they do not match up.
fn choice_labels(i: &doc::Input) -> Vec<String> {
    if i.labels.len() == i.values.len() {
        i.labels.clone()
    } else {
        i.values.iter().map(|v| v.to_string()).collect()
    }
}

/// The controls of the shader in `fs_path` (no GL needed).
pub fn file_params(fs_path: &Path) -> Result<Vec<Param>, String> {
    let src = std::fs::read_to_string(fs_path).map_err(|e| format!("{}: {}", fs_path.display(), e))?;
    Ok(params(&doc::parse(&src)?))
}
