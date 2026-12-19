//! The connectors the user identified, remembered per card and configuration.

use std::path::Path;

use super::card::Device;
use super::model::usable;

pub(super) fn memory_key(devices: &[Device]) -> String {
    let mut names: Vec<&str> = devices.iter().filter(|d| usable(d)).map(|d| d.name.as_str()).collect();
    names.sort();
    format!("{}|{}|{}", devices[0].model, devices[0].profile, names.join(","))
}

/// The connectors the user identified, per card and configuration, so the next run offers them first: in `file` as
/// { "<model>|<profile>|<devices>": ["FILL - DUO (2)", "", …] }.
pub(super) fn recall(file: &Path, key: &str) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(file).ok()?;
    let all: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some(all.get(key)?.as_array()?.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect())
}

pub(super) fn remember(file: &Path, key: &str, texts: &[String]) {
    let mut all: serde_json::Value = std::fs::read_to_string(file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .filter(|v: &serde_json::Value| v.is_object())
        .unwrap_or_else(|| serde_json::json!({}));
    all[key] = serde_json::json!(texts);
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, serde_json::to_string_pretty(&all).unwrap_or_default() + "\n");
}
