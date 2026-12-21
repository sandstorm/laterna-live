//! The parts of show.json that are written back: the MEs and the groups (the file before kept as show.json.before,
//! `take_back`), the routing with the output windows, the frame rate. The rest of the file stays as it is.

use std::path::{Path, PathBuf};

use laterna_core::show::route::Route;
use laterna_core::FrameRate;
use laterna_core::show::config::{GroupEdit, MeName, MultiviewWindow, ShowMes};
use serde_json::{json, Map, Value};

use super::edit_groups::edit_groups;
use super::edit_mes::edit_mes;
use super::startable::startable;
use crate::write_json;

/// show.json as it was before the last `save_mes` or `save_groups`.
fn before(file: &Path) -> PathBuf {
    file.with_extension("json.before")
}

pub(super) fn read_json(file: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {}", file.display(), e))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {}", file.display(), e))
}

/// Writes these MEs into show.json (`edit_mes`), if the show would start; the one before is kept as
/// show.json.before. Returns the renamed ones (old, new).
pub(super) fn save_mes(file: &Path, mes: &Value) -> Result<Vec<(MeName, MeName)>, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {}", file.display(), e))?;
    let show: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {}", file.display(), e))?;
    let (edited, renamed) = edit_mes(&show, mes)?;
    replace(file, &text, &edited)?;
    Ok(renamed)
}

/// Writes the groups with `edit` into show.json (`edit_groups`), as `save_mes` does the MEs.
pub(super) fn save_groups(file: &Path, edit: &GroupEdit) -> Result<(), String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {}", file.display(), e))?;
    let show: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {}", file.display(), e))?;
    replace(file, &text, &edit_groups(&show, edit)?)
}

/// `edited` as show.json, if the show would start; `text`, what it was, as show.json.before.
fn replace(file: &Path, text: &str, edited: &Value) -> Result<(), String> {
    startable(file.parent().unwrap_or(Path::new(".")), edited)?;
    std::fs::write(before(file), text).map_err(|e| format!("{}: {}", before(file).display(), e))?;
    write_json(file, edited)
}

/// show.json.before back in place. False: there is none.
pub(super) fn take_back(file: &Path) -> Result<bool, String> {
    let before = before(file);
    if !before.is_file() {
        return Ok(false);
    }
    std::fs::rename(&before, file).map(|_| true).map_err(|e| format!("{}: {}", before.display(), e))
}

/// Writes the show's frame rate: a whole number as one (50), else as people write it (59.94).
pub(super) fn save_frame_rate(file: &Path, frame_rate: FrameRate) -> Result<(), String> {
    let mut show = read_json(file)?;
    show["frameRate"] = json!(frame_rate);
    write_json(file, &show)
}

/// Writes the routing as "outputs". `windows`: the MEs whose output window changes, as show.json has it (null: none
/// any more). `multiview`: the multiview's window (None: the show has none), as "multiview".
pub(super) fn save_routes(file: &Path, routes: &[Route], windows: &Map<String, Value>, multiview: Option<&MultiviewWindow>) -> Result<(), String> {
    let mut show = read_json(file)?;
    let mes = show.get_mut("mes").and_then(|l| l.as_array_mut()).into_iter().flatten();
    for me in mes.filter_map(|me| me.as_object_mut()) {
        let name = me.get("name").and_then(|n| n.as_str()).unwrap_or_default().to_string();
        match windows.get(&name) {
            Some(Value::Null) => drop(me.remove("window")),
            Some(window) => drop(me.insert("window".into(), window.clone())),
            None => {}
        }
    }
    show["outputs"] = serde_json::to_value(routes).unwrap_or_default();
    match multiview {
        None => show["multiview"] = json!(false),
        // (what a show without "multiview" has)
        Some(window) if *window == MultiviewWindow::default() => drop(show.as_object_mut().and_then(|show| show.remove("multiview"))),
        Some(window) => show["multiview"] = json!(window),
    }
    write_json(file, &show)
}

/// The MEs as show.json has them: {"frameRate", "mes": [{"name", "dsks", "frameRate"}]}.
pub(super) fn mes_summary(file: &Path) -> Option<ShowMes> {
    let show = read_json(file).ok()?;
    let mes: Vec<Value> = show["mes"].as_array()?.iter().map(|me| json!({"name": me["name"], "dsks": me["dsks"], "frameRate": me["frameRate"]})).collect();
    serde_json::from_value(json!({"frameRate": show["frameRate"], "mes": mes})).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::show::config::DisplayId;
    use laterna_core::show::route::OutputName;
    use crate::show_json::edit_mes::tests::me_show;

    /// Writing the MEs, the routing and the frame rate leaves the rest of show.json as it is.
    #[test]
    fn show_json_written() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("show.json");
        std::fs::write(&file, me_show().to_string()).unwrap();
        save_frame_rate(&file, FrameRate::new(60000, 1001)).unwrap();
        assert_eq!(read_json(&file).unwrap()["frameRate"], json!(59.94), "as people write it");
        save_frame_rate(&file, FrameRate::per_second(25)).unwrap();
        let routes = vec![serde_json::from_value::<Route>(json!({"syphon": "wall", "me": "LED"})).unwrap()];
        save_routes(&file, &routes, &Map::from_iter([("STAGE".to_string(), Value::Null)]), Some(&MultiviewWindow { display: Some(DisplayId(1)), ..Default::default() })).unwrap();
        let v = read_json(&file).unwrap();
        assert_eq!((v["frameRate"].clone(), v["outputs"].as_array().unwrap().len(), v["reference"].clone()), (json!(25), 1, json!("STAGE")));
        assert!(v["mes"][0].get("window").is_none());
        assert_eq!(v["multiview"], json!({"display": 1}));
        let renamed = save_mes(&file, &json!([{"was": "LED", "name": "WALL", "width": 768, "height": 256}])).unwrap();
        assert_eq!(renamed, [(MeName::from("LED"), MeName::from("WALL"))]);
        assert!(before(&file).is_file());
        assert_eq!(mes_summary(&file).unwrap().mes[0].name, "WALL");
        assert_eq!(read_json(&file).unwrap()["multiview"], json!({"display": 1}), "the show's, whatever its MEs are");
        assert!(take_back(&file).unwrap());
        assert_eq!(mes_summary(&file).unwrap().mes[0].name, "STAGE");
        assert!(!take_back(&file).unwrap());
    }

    #[test]
    fn groups_saved_in_show_json() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("show.json");
        std::fs::write(&file, r#"{"mes": [{"name": "A"}], "groups": [{"folder": "a", "autoRestart": true}], "x": 1}"#).unwrap();
        save_groups(&file, &GroupEdit::Add { name: "Titles".into(), folder: "lt".into() }).unwrap();
        let v = read_json(&file).unwrap();
        assert_eq!((&v["groups"], &v["x"]), (&json!([{"folder": "a", "autoRestart": true}, {"name": "Titles", "folder": "lt"}]), &json!(1)));
        save_groups(&file, &GroupEdit::Remove { folder: "a".into() }).unwrap();
        let last = save_groups(&file, &GroupEdit::Remove { folder: "lt".into() });
        assert!(last.unwrap_err().contains("no \"groups\""), "the show would not start");
        assert_eq!(read_json(&file).unwrap()["groups"].as_array().unwrap().len(), 1);
        assert!(take_back(&file).unwrap());
        assert_eq!(read_json(&file).unwrap()["groups"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn routing_saved_in_show_json() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("show.json");
        std::fs::write(&file, r#"{"mes": [{"name": "KEY", "width": 1920}], "groups": [{"folder": "k"}], "x": 1}"#).unwrap();
        let floating = MultiviewWindow::default();
        let routes = vec![serde_json::from_value::<Route>(json!({"decklink": "1:1080p50:fill", "name": "Beamer", "me": "KEY", "feed": "clean", "ftb": false})).unwrap()];
        save_routes(&file, &routes, &Map::new(), Some(&floating)).unwrap();
        let v = read_json(&file).unwrap();
        assert_eq!(v["x"], 1);
        assert_eq!(v["mes"][0], json!({"name": "KEY", "width": 1920}));
        assert_eq!(v["outputs"], json!([{"decklink": "1:1080p50:fill", "name": "Beamer", "me": "KEY", "feed": "clean", "ftb": false}]));
        // the output windows: one that is new or on another display, one that is gone
        let at1 = json!({"display": 1, "fullscreen": true});
        save_routes(&file, &routes, &Map::from_iter([("KEY".to_string(), at1.clone())]), Some(&floating)).unwrap();
        assert_eq!(read_json(&file).unwrap()["mes"][0]["window"], at1);
        save_routes(&file, &routes, &Map::new(), Some(&floating)).unwrap();
        assert_eq!(read_json(&file).unwrap()["mes"][0]["window"], at1, "not asked for: stays");
        save_routes(&file, &routes, &Map::from_iter([("KEY".to_string(), Value::Null)]), Some(&floating)).unwrap();
        assert!(read_json(&file).unwrap()["mes"][0].get("window").is_none());
    }

    /// "multiview": left out while it floats without a name, false when the show has none.
    #[test]
    fn multiview_saved_in_show_json() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("show.json");
        std::fs::write(&file, r#"{"mes": [{"name": "A"}], "groups": [{"folder": "k"}]}"#).unwrap();
        let named = MultiviewWindow { display: Some(DisplayId(2)), name: OutputName::new("Desk"), open: false };
        let saved = |window: Option<&MultiviewWindow>| {
            save_routes(&file, &[], &Map::new(), window).unwrap();
            assert_eq!(crate::show_json::parse::read(dir.path()).unwrap().multiview.as_ref(), window, "read as saved");
            read_json(&file).unwrap().get("multiview").cloned()
        };
        assert_eq!(saved(Some(&named)), Some(json!({"display": 2, "name": "Desk", "open": false})));
        assert_eq!(saved(None), Some(json!(false)));
        assert_eq!(saved(Some(&MultiviewWindow::default())), None);
    }
}
