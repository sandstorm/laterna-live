//! The parts of show.json that are written back: the MEs, the groups, the routing, the frame rate. Where the show may not
//! start with them, the file before is kept as show.json.before (`take_back`). The rest of the file stays as it is.

use std::path::{Path, PathBuf};

use laterna_core::show::config::{GroupEdit, MeName, ShowMes};
use laterna_core::show::route::{Route, Shown};
use laterna_core::FrameRate;
use serde_json::{json, Value};

use super::edit_groups::edit_groups;
use super::edit_mes::edit_mes;
use super::older::upgrade;
use super::parse::parse;
use crate::write_json;

/// show.json as it was before the last `save_mes`, `save_groups` or `save_for_restart`.
fn before(file: &Path) -> PathBuf {
    file.with_extension("json.before")
}

/// show.json in today's shape.
fn read_json(file: &Path) -> Result<Value, String> {
    let in_file = |e: &dyn std::fmt::Display| format!("{}: {}", file.display(), e);
    let text = std::fs::read_to_string(file).map_err(|e| in_file(&e))?;
    upgrade(serde_json::from_str(&text).map_err(|e| in_file(&e))?).map_err(|e| in_file(&e))
}

/// Writes these MEs into show.json (`edit_mes`), if the show would start; the one before is kept as
/// show.json.before. Returns the renamed ones (old, new).
pub(super) fn save_mes(file: &Path, mes: &Value) -> Result<Vec<(MeName, MeName)>, String> {
    let (edited, renamed) = edit_mes(&read_json(file)?, mes)?;
    replace(file, &edited)?;
    Ok(renamed)
}

/// Writes the groups with `edit` into show.json (`edit_groups`), as `save_mes` does the MEs.
pub(super) fn save_groups(file: &Path, edit: &GroupEdit) -> Result<(), String> {
    replace(file, &edit_groups(&read_json(file)?, edit)?)
}

/// show.json.before back in place. False: there is none.
pub(super) fn take_back(file: &Path) -> Result<bool, String> {
    let before = before(file);
    if !before.is_file() {
        return Ok(false);
    }
    std::fs::rename(&before, file).map(|_| true).map_err(|e| format!("{}: {}", before.display(), e))
}

/// Writes the routing.
pub(super) fn save_routes(file: &Path, routes: &[Route]) -> Result<(), String> {
    let mut show = read_json(file)?;
    put_routes(&mut show, routes);
    write_json(file, &show)
}

/// Writes the routing and the frame rate (None: as it is) if the show would start; the file before is kept as
/// show.json.before.
pub(super) fn save_for_restart(file: &Path, routes: &[Route], frame_rate: Option<FrameRate>) -> Result<(), String> {
    let mut show = read_json(file)?;
    put_routes(&mut show, routes);
    if let Some(frame_rate) = frame_rate {
        // (a whole number as one, 50, else as people write it, 59.94)
        show["frameRate"] = json!(frame_rate);
    }
    replace(file, &show)
}

/// The routing as "outputs", the multiview's among them; none of those: `"multiview": false`.
fn put_routes(show: &mut Value, routes: &[Route]) {
    let mut outputs = serde_json::to_value(routes).unwrap_or_default();
    for output in outputs.as_array_mut().into_iter().flatten().filter_map(|output| output.as_object_mut()) {
        if output.contains_key("multiview") {
            ["me", "feed", "ftb"].iter().for_each(|key| drop(output.remove(*key)));
        }
    }
    show["outputs"] = outputs;
    if routes.iter().any(|route| route.shows == Shown::Multiview) {
        show.as_object_mut().and_then(|show| show.remove("multiview"));
    } else {
        show["multiview"] = json!(false);
    }
}

/// Writes `show` if it would start; the file before is kept as show.json.before.
fn replace(file: &Path, show: &Value) -> Result<(), String> {
    parse(file.parent().unwrap_or(Path::new(".")), show.clone())?;
    std::fs::copy(file, before(file)).map_err(|e| format!("{}: {}", before(file).display(), e))?;
    write_json(file, show)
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
    use crate::show_json::edit_mes::tests::me_show;
    use laterna_core::show::output_window::WindowId;
    use laterna_core::show::route::Sink;

    fn file_with(show: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("show.json");
        std::fs::write(&file, show).unwrap();
        (dir, file)
    }

    fn route(json: Value) -> Route {
        serde_json::from_value(json).unwrap()
    }

    /// Writing the MEs, the routing and the frame rate leaves the rest of show.json as it is.
    #[test]
    fn show_json_written() {
        let (_dir, file) = file_with(&me_show().to_string());
        let routes = [route(json!({"syphon": "wall", "me": "LED"})), Route::multiview(Sink::DeckLink("1:1080p50:fill".into()))];
        save_for_restart(&file, &routes, Some(FrameRate::new(60000, 1001))).unwrap();
        assert_eq!(read_json(&file).unwrap()["frameRate"], json!(59.94), "as people write it");
        save_for_restart(&file, &routes, Some(FrameRate::per_second(25))).unwrap();
        let v = read_json(&file).unwrap();
        assert_eq!((v["frameRate"].clone(), v["outputs"].as_array().unwrap().len(), v["reference"].clone()), (json!(25), 2, json!("STAGE")));
        let renamed = save_mes(&file, &json!([{"was": "LED", "name": "WALL", "width": 768, "height": 256}])).unwrap();
        assert_eq!(renamed, [(MeName::from("LED"), MeName::from("WALL"))]);
        assert_eq!(mes_summary(&file).unwrap().mes[0].name, "WALL");
        assert_eq!(read_json(&file).unwrap()["outputs"][1], json!({"decklink": "1:1080p50:fill", "multiview": true}), "the show's, whatever its MEs are");
        assert!(take_back(&file).unwrap());
        assert_eq!(mes_summary(&file).unwrap().mes[0].name, "STAGE");
        assert!(!take_back(&file).unwrap());
    }

    /// What the show cannot start with is not written; what it can is taken back when it does not start after all.
    #[test]
    fn saved_for_a_restart() {
        let (_dir, file) = file_with(&me_show().to_string());
        let before = read_json(&file).unwrap();
        assert!(save_for_restart(&file, &[route(json!({"syphon": "x", "me": "NOPE"}))], None).unwrap_err().contains("no ME"));
        assert_eq!(read_json(&file).unwrap(), before);
        save_for_restart(&file, &[], Some(FrameRate::per_second(25))).unwrap();
        assert_eq!(read_json(&file).unwrap()["frameRate"], json!(25));
        assert!(take_back(&file).unwrap());
        assert!(read_json(&file).unwrap().get("frameRate").is_none());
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

    /// Every output is read as it was saved, windows and the multiview's too; an old file is written in today's shape.
    #[test]
    fn routing_saved_in_show_json() {
        let (dir, file) = file_with(r#"{"mes": [{"name": "KEY", "width": 1920, "window": {"display": 1}}], "groups": [{"folder": "k"}], "multiview": {}, "alwaysOnTop": true, "x": 1}"#);
        let saved = |routes: &[Route]| {
            save_routes(&file, routes).unwrap();
            assert_eq!(crate::show_json::parse::read(dir.path()).unwrap().routes(), routes, "read as saved");
            read_json(&file).unwrap()
        };
        let beamer = json!({"decklink": "1:1080p50:fill", "name": "Beamer", "me": "KEY", "feed": "clean", "ftb": false});
        let window = json!({"window": {"id": 1, "display": 1, "fullScreen": true, "keepAfloat": false}, "me": "KEY", "feed": "program", "ftb": true});
        let v = saved(&[route(beamer.clone()), route(window.clone()), Route::floating_multiview(WindowId(2))]);
        let multiview = json!({"window": {"id": 2, "fullScreen": false, "keepAfloat": true}, "multiview": true});
        assert_eq!(v, json!({"mes": [{"name": "KEY", "width": 1920}], "groups": [{"folder": "k"}], "x": 1, "outputs": [beamer, window, multiview]}));
        assert_eq!(saved(&[])["multiview"], json!(false), "none: said, or the show would get one again");
        assert!(saved(&[Route::floating_multiview(WindowId(1))]).get("multiview").is_none());
    }
}
