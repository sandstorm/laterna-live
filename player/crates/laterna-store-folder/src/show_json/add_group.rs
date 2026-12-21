//! `add_group`: show.json with one more group. The other groups and all else stay.

use std::path::Path;

use laterna_core::show::config::NewGroup;
use serde_json::{json, Value};

/// show.json with `group` too. Whether the show would start with it is not checked here (`write::replace`).
pub(super) fn add_group(show: &Value, NewGroup { name, folder }: &NewGroup) -> Result<Value, String> {
    let mut groups = show["groups"].as_array().cloned().unwrap_or_default();
    if groups.iter().any(|group| folder_of(group) == Path::new(folder)) {
        return Err(format!("{} is in the show already", folder));
    }
    let name = name.trim();
    if name.is_empty() {
        return Err("a name for the scenes of this folder".into());
    }
    if groups.iter().any(|group| name_of(group) == name) {
        return Err(format!("there are scenes called {} already", name));
    }
    groups.push(json!({"name": name, "folder": folder}));
    let mut edited = show.clone();
    edited["groups"] = Value::Array(groups);
    Ok(edited)
}

/// (as a path: "led/" is "led")
fn folder_of(group: &Value) -> &Path {
    Path::new(group["folder"].as_str().unwrap_or_default())
}

/// Its name, else its folder's.
fn name_of(group: &Value) -> &str {
    group["name"].as_str().or(group["folder"].as_str()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_cannot_be_done_is_said() {
        let show = json!({"groups": [{"folder": "led/"}, {"name": "Titles", "folder": "lt"}]});
        let add = |name: &str, folder: &str| add_group(&show, &NewGroup { name: name.into(), folder: folder.into() });
        assert!(add("Other", "led").unwrap_err().contains("already"));
        assert!(add("Titles", "x").unwrap_err().contains("already"));
        assert!(add(" ", "x").is_err());
    }
}
