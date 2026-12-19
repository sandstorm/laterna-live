//! The editor UI's preferences, kept in a file across starts.

use std::path::Path;

use serde_json::{json, Value};

/// The editor's user settings (the UI's preferences), as kept in `file`; the intro tour counts as done.
pub(crate) fn load_settings(file: Option<&Path>) -> Value {
    let mut v = file.and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(|v| v.is_object()).unwrap_or_else(|| json!({}));
    v["introCompleted"] = json!(true);
    v
}

pub(crate) fn save_settings(file: Option<&Path>, s: &Value) {
    if let Some(f) = file {
        let _ = f.parent().map(std::fs::create_dir_all);
        if let Err(e) = std::fs::write(&f, s.to_string()) {
            log::warn!("editor: could not keep the settings in {}: {}", f.display(), e);
        }
    }
}
