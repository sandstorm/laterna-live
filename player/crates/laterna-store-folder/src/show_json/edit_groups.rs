//! `edit_groups`: show.json with a group added or taken out. The other groups and all else stay.

use std::path::Path;

use laterna_core::show::config::GroupEdit;
use serde_json::{json, Value};

/// show.json after `edit`. Whether the show would start with it is not checked here (`write::replace`).
pub(super) fn edit_groups(show: &Value, edit: &GroupEdit) -> Result<Value, String> {
    let mut groups = show["groups"].as_array().cloned().unwrap_or_default();
    let there = groups.iter().position(|group| folder_of(group) == Path::new(edited_folder(edit)));
    match (edit, there) {
        (GroupEdit::Add { folder, .. }, Some(_)) => return Err(format!("{} is in the show already", folder)),
        (GroupEdit::Remove { folder }, None) => return Err(format!("{} is not in the show", folder)),
        (GroupEdit::Remove { .. }, Some(at)) => drop(groups.remove(at)),
        (GroupEdit::Add { name, folder }, None) => {
            let name = name.trim();
            if name.is_empty() {
                return Err("a name for the scenes of this folder".into());
            }
            if groups.iter().any(|group| name_of(group) == name) {
                return Err(format!("there are scenes called {} already", name));
            }
            groups.push(json!({"name": name, "folder": folder}));
        }
    }
    let mut edited = show.clone();
    edited["groups"] = Value::Array(groups);
    Ok(edited)
}

fn edited_folder(edit: &GroupEdit) -> &str {
    match edit {
        GroupEdit::Add { folder, .. } | GroupEdit::Remove { folder } => folder,
    }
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
        let add = |name: &str, folder: &str| edit_groups(&show, &GroupEdit::Add { name: name.into(), folder: folder.into() });
        assert!(add("Other", "led").unwrap_err().contains("already"));
        assert!(add("Titles", "x").unwrap_err().contains("already"));
        assert!(add(" ", "x").is_err());
        assert!(edit_groups(&show, &GroupEdit::Remove { folder: "x".into() }).unwrap_err().contains("not in the show"));
        assert_eq!(edit_groups(&show, &GroupEdit::Remove { folder: "led".into() }).unwrap()["groups"], json!([{"name": "Titles", "folder": "lt"}]));
    }
}
