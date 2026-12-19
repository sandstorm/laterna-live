//! `show.json`: read and checked into a `ShowConfig`, and the few parts that are written back (the MEs,
//! the routing and the frame rate). Everything else in the file stays as it is.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use laterna_core::route::{self, Route, Sink};
use laterna_core::show_config::{Group, MeConfig, MeSpec, ShowConfig};
use laterna_core::store::ConfigStore;
use serde_json::{json, Map, Value};

use crate::write_json;

/// An ME's fields besides name, folder and window: its settings, and (older shows) its program outputs.
const ME_FIELDS: [&str; 6] = ["width", "height", "fps", "keys", "decklink", "syphon"];

const MAX_MES: usize = 8;
const SIZES: std::ops::RangeInclusive<u64> = 16..=8192;
const MAX_NAME: usize = 24;

/// `<dir>/show.json`: {"fps": 50, "clock": "VIDEO" | "internal",
/// "groups": [{"name": "Backgrounds", "folder": "led"}, {"name": "Lower thirds", "folder": "video", "restart": true}],
/// "mes": [{"name": "LED", "width": 768, "height": 256, "window": {"display": 1, "fullscreen": true}},
/// {"name": "VIDEO", "keys": 2}],
/// "outputs": [{"decklink": "0:1080p50:fillkey", "me": "VIDEO", "feed": "keys"}, ...], "onTop": false} (laterna_core::route).
/// Every ME takes any patch of any group. Shows from before the pool give each ME a "folder" instead of "groups":
/// each folder becomes a group. "buses" is the older name of "mes"; an ME's older "decklink" / "syphon" fields are
/// program outputs. Every other field of an ME is one of live's flags (width, height, fps, keys).
pub fn read(dir: &Path) -> Result<ShowConfig, String> {
    let file = dir.join("show.json");
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {}", file.display(), e))?;
    parse(dir, &serde_json::from_str(&text).map_err(|e| format!("{}: {}", file.display(), e))?)
}

/// `read` for the content of `<dir>/show.json`.
fn parse(dir: &Path, v: &Value) -> Result<ShowConfig, String> {
    let file = dir.join("show.json");
    let mes = v.get("mes").or(v.get("buses")).and_then(|b| b.as_array()).ok_or(format!("{}: no \"mes\" list", file.display()))?;
    let mut out = vec![];
    for (i, b) in mes.iter().enumerate() {
        let o = b.as_object().ok_or(format!("{}: ME {} is not an object", file.display(), i + 1))?;
        let folder = o.get("folder").and_then(|f| f.as_str());
        if let Some(folder) = folder.filter(|f| f.contains("..") || f.contains('/')) {
            return Err(format!("{}: folder {}: a subfolder of the show, one level", file.display(), folder));
        }
        let name = o.get("name").and_then(|n| n.as_str()).or(folder).ok_or(format!("{}: ME {} has no \"name\"", file.display(), i + 1))?.to_string();
        let window = match o.get("window") {
            None | Some(Value::Null) | Some(Value::Bool(false)) => None,
            Some(w) => Some((w.get("display").and_then(|d| d.as_u64()).map(|d| d as usize), w.get("fullscreen").and_then(|f| f.as_bool()).unwrap_or(false))),
        };
        let mut flags = HashMap::new();
        for (k, val) in o {
            if ["name", "folder", "window"].contains(&k.as_str()) {
                continue;
            }
            if !ME_FIELDS.contains(&k.as_str()) {
                return Err(format!("{}: ME {}: unknown field \"{}\" (an ME has: name, folder, window, {})", file.display(), name, k, ME_FIELDS.join(", ")));
            }
            let s = match val {
                Value::String(s) => s.clone(),
                Value::Array(a) => a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(","),
                other => other.to_string(),
            };
            flags.insert(k.clone(), s);
        }
        let routes = route::from_flags(&name, &flags);
        let config = MeConfig::from_flags(&flags).map_err(|e| format!("{}: ME {}: {}", file.display(), name, e))?;
        out.push(MeSpec { name, folder: folder.map(|f| dir.join(f)), config, routes, window });
    }
    if out.is_empty() {
        return Err(format!("{}: no MEs", file.display()));
    }
    let mut groups = vec![];
    for (i, g) in v.get("groups").and_then(|g| g.as_array()).into_iter().flatten().enumerate() {
        let folder = g.get("folder").and_then(|f| f.as_str()).ok_or(format!("{}: group {} has no \"folder\"", file.display(), i + 1))?;
        if folder.contains("..") || folder.starts_with('/') {
            return Err(format!("{}: group folder {}: a subfolder of the show", file.display(), folder));
        }
        let name = g.get("name").and_then(|n| n.as_str()).unwrap_or(folder).to_string();
        groups.push(Group { name, folder: dir.join(folder), restart: g.get("restart").and_then(|r| r.as_bool()) });
    }
    if groups.is_empty() {
        // before the pool: each ME's folder is a group
        for b in &out {
            if let Some(f) = b.folder.as_ref().filter(|f| !groups.iter().any(|g: &Group| &g.folder == *f)) {
                let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                groups.push(Group { name, folder: f.clone(), restart: None });
            }
        }
    }
    if groups.is_empty() {
        return Err(format!("{}: no \"groups\" (or a \"folder\" per ME)", file.display()));
    }
    let names: Vec<String> = out.iter().map(|b| b.name.clone()).collect();
    let mut outputs = vec![];
    for r in v.get("outputs").and_then(|o| o.as_array()).into_iter().flatten() {
        outputs.push(route::Route::parse(r, (names.len() == 1).then(|| names[0].as_str())).map_err(|e| format!("{}: {}", file.display(), e))?);
    }
    // checked before they go to their MEs: an output naming no ME is an error, not dropped
    let all: Vec<route::Route> = out.iter().flat_map(|b| b.routes.iter().cloned()).chain(outputs.iter().cloned()).collect();
    route::check(&all, &names).map_err(|e| format!("{}: {}", file.display(), e))?;
    for r in outputs {
        if let Some(b) = out.iter_mut().find(|b| b.name == r.me) {
            b.routes.push(r);
        }
    }
    let fps = v.get("fps").and_then(|f| f.as_f64());
    let clock = v.get("clock").and_then(|c| c.as_str()).map(String::from);
    if let Some(c) = clock.as_deref().filter(|c| *c != "internal" && !names.iter().any(|n| n == c)) {
        return Err(format!("{}: clock {}: \"internal\" or an ME's name", file.display(), c));
    }
    let on_top = v.get("onTop").and_then(|t| t.as_bool());
    let keep_display_mode = v.get("keepDisplayMode").and_then(|t| t.as_bool()).unwrap_or(false);
    Ok(ShowConfig { mes: out, groups, fps, clock, on_top, keep_display_mode })
}

/// show.json with these MEs ([{"was": its name now or null, "name", "width", "height", "keys", "fps"}]; null: not
/// set), and the renamed ones (old, new). What else an ME has stays; the outputs follow a new name, those of a removed
/// ME go.
fn edit_mes(show: &Value, mes: &Value) -> Result<(Value, Vec<(String, String)>), String> {
    let key = if show["mes"].is_array() { "mes" } else { "buses" };
    if !show["groups"].as_array().is_some_and(|g| !g.is_empty()) {
        return Err("this show.json is an older one (a folder per ME, no \"groups\"): set its MEs up there".into());
    }
    let old = show[key].as_array().cloned().unwrap_or_default();
    let name_of = |o: &Value| o["name"].as_str().or(o["folder"].as_str()).unwrap_or_default().to_string();
    let list = mes.as_array().filter(|m| !m.is_empty()).ok_or("at least one ME")?;
    if list.len() > MAX_MES {
        return Err(format!("at most {} MEs", MAX_MES));
    }
    let mut out: Vec<Value> = vec![];
    let mut names: Vec<(Option<String>, String)> = vec![];
    for m in list {
        let name = m["name"].as_str().unwrap_or_default().trim().to_string();
        if name.is_empty() || name.chars().count() > MAX_NAME || name == "*" || name == "internal" {
            return Err(format!("\"{}\": an ME's name has 1 to {} characters", name, MAX_NAME));
        }
        if names.iter().any(|(_, n)| *n == name) {
            return Err(format!("two MEs are called {}", name));
        }
        let was = m["was"].as_str().map(String::from);
        let mut o = match &was {
            Some(w) => old.iter().find(|o| name_of(o) == *w).and_then(|o| o.as_object().cloned()).ok_or(format!("there is no ME {} any more", w))?,
            None => Map::new(),
        };
        o.insert("name".into(), json!(name));
        for k in ["width", "height"] {
            let v = m[k].as_u64().filter(|v| SIZES.contains(v)).ok_or(format!("{}: {} is {} to {}", name, k, SIZES.start(), SIZES.end()))?;
            o.insert(k.into(), json!(v));
        }
        for k in ["keys", "fps"] {
            match &m[k] {
                Value::Null => o.remove(k),
                v => o.insert(k.into(), v.clone()),
            };
        }
        out.push(Value::Object(o));
        names.push((was, name));
    }
    let new_name = |me: &str| names.iter().find(|(was, _)| was.as_deref() == Some(me)).map(|(_, n)| n.clone());
    let mut v = show.clone();
    v[key] = Value::Array(out);
    if let Some(outputs) = v["outputs"].as_array_mut() {
        // (one without an "me" is the only ME's)
        let only = (old.len() == 1).then(|| name_of(&old[0]));
        outputs.retain_mut(|o| match o["me"].as_str().map(String::from).or(only.clone()).and_then(|me| new_name(&me)) {
            Some(n) => {
                o["me"] = json!(n);
                true
            }
            None => false,
        });
    }
    if let Some(c) = v["clock"].as_str().filter(|c| *c != "internal").map(String::from) {
        match new_name(&c) {
            Some(n) => v["clock"] = json!(n),
            None => {
                v.as_object_mut().unwrap().remove("clock");
            }
        }
    }
    let renamed = names.into_iter().filter_map(|(was, n)| was.filter(|w| *w != n).map(|w| (w, n))).collect();
    Ok((v, renamed))
}

/// A show.json that would not start, as far as it can be told before: what `parse` refuses, and a DeckLink output
/// that sends another size than its ME has.
fn check(dir: &Path, v: &Value) -> Result<(), String> {
    let show = parse(dir, v)?;
    for me in &show.mes {
        let (Some(w), Some(h)) = (me.config.width, me.config.height) else { continue };
        for r in me.routes.iter().filter(|r| r.on) {
            let Sink::DeckLink(spec) = &r.sink else { continue };
            let mode = spec.split(':').nth(1).unwrap_or("1080p50");
            let lines: i32 = mode.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0);
            let columns = match lines {
                720 => 1280,
                1080 => 1920,
                2160 => 3840,
                _ => continue,
            };
            if (columns, lines) != (w, h) {
                return Err(format!("{} is {}x{}, but its output {} sends {}x{}: switch that output off or remove it first", me.name, w, h, route::describe(r), columns, lines));
            }
        }
    }
    Ok(())
}

/// show.json as it was before the last `save_mes`.
fn before(file: &Path) -> std::path::PathBuf {
    file.with_extension("json.before")
}

/// Writes these MEs into show.json (`edit_mes`; the one before is kept as show.json.before); the renamed ones.
fn save_mes(file: &Path, mes: &Value) -> Result<Vec<(String, String)>, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {}", file.display(), e))?;
    let show: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {}", file.display(), e))?;
    let (v, renamed) = edit_mes(&show, mes)?;
    check(file.parent().unwrap_or(Path::new(".")), &v)?;
    std::fs::write(before(file), text).map_err(|e| format!("{}: {}", before(file).display(), e))?;
    write_json(file, &v)?;
    Ok(renamed)
}

fn read_json(file: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {}", file.display(), e))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {}", file.display(), e))
}

/// Writes the show's frame rate into show.json.
fn save_fps(file: &Path, fps: f64) -> Result<(), String> {
    let mut v = read_json(file)?;
    v["fps"] = if fps.fract() == 0.0 { json!(fps as u64) } else { json!(fps) };
    write_json(file, &v)
}

/// Writes the routing into show.json as "outputs"; the MEs' older "decklink" / "syphon" fields go (they are in
/// "outputs" now). `windows`: the MEs whose output window changes, as show.json has it (null: none any more).
fn save_routes(file: &Path, routes: &[Route], windows: &Map<String, Value>) -> Result<(), String> {
    let mut v = read_json(file)?;
    for key in ["mes", "buses"] {
        if let Some(list) = v.get_mut(key).and_then(|l| l.as_array_mut()) {
            for b in list.iter_mut().filter_map(|b| b.as_object_mut()) {
                b.remove("decklink");
                b.remove("syphon");
                let me = b.get("name").or(b.get("folder")).and_then(|n| n.as_str()).unwrap_or_default().to_string();
                match windows.get(&me) {
                    Some(Value::Null) => drop(b.remove("window")),
                    Some(w) => drop(b.insert("window".into(), w.clone())),
                    None => {}
                }
            }
        }
    }
    v["outputs"] = Value::Array(routes.iter().map(|r| r.to_json()).collect());
    write_json(file, &v)
}

/// The MEs as show.json has them: {"fps", "mes": [{"name", "keys", "fps"}]}.
fn mes_summary(file: &Path) -> Option<Value> {
    let v = read_json(file).ok()?;
    let mes = v["mes"].as_array().or(v["buses"].as_array())?;
    Some(json!({"fps": v["fps"], "mes": mes.iter().map(|m| json!({"name": m["name"].as_str().or(m["folder"].as_str()), "keys": m["keys"], "fps": m["fps"]})).collect::<Vec<_>>()}))
}

/// `<dir>/show.json` as laterna-core's `ConfigStore`.
pub struct ShowJson {
    dir: PathBuf,
}

impl ShowJson {
    pub fn new(dir: &Path) -> ShowJson {
        ShowJson { dir: dir.to_path_buf() }
    }

    fn file(&self) -> PathBuf {
        self.dir.join("show.json")
    }
}

impl ConfigStore for ShowJson {
    fn read(&self) -> Result<ShowConfig, String> {
        read(&self.dir)
    }
    fn mes(&self) -> Option<Value> {
        mes_summary(&self.file())
    }
    fn save_routes(&self, routes: &[Route], windows: &Map<String, Value>) -> Result<(), String> {
        save_routes(&self.file(), routes, windows)
    }
    fn save_fps(&self, fps: f64) -> Result<(), String> {
        save_fps(&self.file(), fps)
    }
    fn save_mes(&self, mes: &Value) -> Result<Vec<(String, String)>, String> {
        save_mes(&self.file(), mes)
    }
    fn take_back(&self) -> Result<bool, String> {
        let (file, before) = (self.file(), before(&self.file()));
        if !before.is_file() {
            return Ok(false);
        }
        std::fs::rename(&before, &file).map(|_| true).map_err(|e| format!("{}: {}", before.display(), e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(json: &str) -> (std::path::PathBuf, Result<ShowConfig, String>) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("cn-show-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("show.json"), json).unwrap();
        let r = read(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        (dir, r)
    }
    fn err(json: &str) -> String {
        match show(json).1 {
            Ok(_) => panic!("no error for {}", json),
            Err(e) => e,
        }
    }

    /// Today's shape: groups, MEs with their flags and window, outputs routed to MEs, the clock.
    #[test]
    fn groups_mes_outputs() {
        let (dir, s) = show(r#"{"fps": 50, "clock": "VIDEO", "onTop": false,
            "groups": [{"name": "Backgrounds", "folder": "led"}, {"folder": "video", "restart": true}],
            "mes": [{"name": "LED", "width": 768, "height": 256, "window": {"display": 1, "fullscreen": true}}, {"name": "VIDEO", "keys": 3}],
            "outputs": [{"decklink": "0:1080p50:fillkey", "me": "VIDEO", "feed": "keys"}, {"syphon": "led", "me": "LED"}]}"#);
        let s = s.unwrap();
        assert_eq!((s.fps, s.clock.as_deref(), s.on_top), (Some(50.0), Some("VIDEO"), Some(false)));
        assert!(!s.keep_display_mode);
        assert_eq!(s.groups.iter().map(|g| (g.name.as_str(), g.restart)).collect::<Vec<_>>(), [("Backgrounds", None), ("video", Some(true))]);
        assert_eq!(s.groups[0].folder, dir.join("led"));
        let led = &s.mes[0];
        assert_eq!((led.config.width, led.config.height), (Some(768), Some(256)));
        assert_eq!(led.window, Some((Some(1), true)));
        assert!(led.folder.is_none());
        assert_eq!(s.mes[1].config.keys, Some(3));
        assert_eq!((s.mes[0].routes.len(), s.mes[1].routes.len()), (1, 1), "each output on its ME");
    }

    /// Before the pool: a folder per ME (each a group), "buses" for "mes", the ME's own decklink / syphon fields
    /// (program outputs; a list of devices too).
    #[test]
    fn older_shapes() {
        let (dir, s) = show(r#"{"buses": [{"folder": "led", "syphon": "wall"}, {"name": "VIDEO", "folder": "video", "decklink": ["0:1080p50:fill", "1:1080p50:fill"]}, {"name": "MV", "folder": "led"}]}"#);
        let s = s.unwrap();
        assert_eq!(s.mes.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["led", "VIDEO", "MV"], "a name from the folder");
        assert_eq!(s.groups.iter().map(|g| g.folder.clone()).collect::<Vec<_>>(), [dir.join("led"), dir.join("video")], "each folder once");
        assert_eq!(s.mes[0].routes.len(), 1);
        assert_eq!(s.mes[1].routes.len(), 2);
        assert!(s.mes[0].window.is_none() && s.fps.is_none() && s.clock.is_none());
    }

    /// The shows in the repository load.
    #[test]
    fn repository_shows_load() {
        let shows = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../shows");
        for d in std::fs::read_dir(&shows).unwrap().flatten().map(|d| d.path()).filter(|d| d.join("show.json").is_file()) {
            read(&d).unwrap_or_else(|e| panic!("{}", e));
        }
    }

    #[test]
    fn mistakes_are_named() {
        assert!(err(r#"{"groups": [{"folder": "a"}]}"#).contains("no \"mes\""));
        assert!(err(r#"{"mes": [], "groups": [{"folder": "a"}]}"#).contains("no MEs"));
        assert!(err(r#"{"mes": [{"name": "A"}]}"#).contains("no \"groups\""));
        assert!(err(r#"{"mes": [{"folder": "../x"}]}"#).contains("one level"));
        assert!(err(r#"{"mes": [{"name": "A"}], "groups": [{"folder": "/etc"}]}"#).contains("a subfolder of the show"));
        assert!(err(r#"{"mes": [{"name": "A"}], "groups": [{"folder": "a"}], "clock": "B"}"#).contains("clock B"));
        assert!(err(r#"{"mes": [{"name": "A"}], "groups": [{"folder": "a"}], "outputs": [{"syphon": "x", "me": "B"}]}"#).contains("no ME"));
        assert!(err(r#"{"mes": [7]}"#).contains("not an object"));
        assert!(err(r#"{"mes": [{"name": "A", "widht": 5}], "groups": [{"folder": "a"}]}"#).contains("unknown field \"widht\""));
        assert!(err(r#"{"mes": [{"name": "A", "keys": "x"}], "groups": [{"folder": "a"}]}"#).contains("ME A: bad keys"));
        assert!(err(r#"{"mes": [{"name": "A", "keys": 99}], "groups": [{"folder": "a"}]}"#).contains("at most"));
    }

    fn me_show() -> Value {
        json!({"clock": "STAGE", "groups": [{"folder": "g"}], "mes": [
            {"name": "STAGE", "width": 1920, "height": 1080, "keys": 2, "window": {"display": 1, "fullscreen": true}}, {"name": "LED", "width": 768, "height": 256}],
            "outputs": [{"window": true, "me": "STAGE"}, {"decklink": "2:1080p50:fill", "me": "STAGE"}, {"syphon": "wall", "me": "LED"}]})
    }

    #[test]
    fn mes_added_renamed_removed() {
        let stage = json!({"was": "STAGE", "name": " MAIN ", "width": 1920, "height": 1080, "keys": 4, "fps": null});
        let (v, renamed) = edit_mes(&me_show(), &json!([stage, {"was": null, "name": "WALL", "width": 512, "height": 512, "keys": 0, "fps": 25}])).unwrap();
        assert_eq!(v["mes"][0], json!({"name": "MAIN", "width": 1920, "height": 1080, "keys": 4, "window": {"display": 1, "fullscreen": true}}), "what else it has stays");
        assert_eq!(v["mes"][1], json!({"name": "WALL", "width": 512, "height": 512, "keys": 0, "fps": 25}));
        assert_eq!(v["outputs"], json!([{"window": true, "me": "MAIN"}, {"decklink": "2:1080p50:fill", "me": "MAIN"}]), "LED's went with it");
        assert_eq!((v["clock"].as_str(), renamed), (Some("MAIN"), vec![("STAGE".to_string(), "MAIN".to_string())]));
        check(Path::new("/x"), &v).unwrap();
        let (v, _) = edit_mes(&me_show(), &json!([{"was": "LED", "name": "LED", "width": 768, "height": 256}])).unwrap();
        assert!(v.get("clock").is_none(), "its ME is gone");
    }

    #[test]
    fn mes_refused() {
        let me = |name: &str, w: i64| json!({"name": name, "width": w, "height": 100});
        for (mes, why) in [(json!([]), "at least one"), (json!([me("A", 100), me("A ", 100)]), "two MEs"), (json!([me(" ", 100)]), "name"), (json!([me("A", 9)]), "width"), (json!([{"was": "X", "name": "X", "width": 100, "height": 100}]), "no ME X")] {
            assert!(edit_mes(&me_show(), &mes).unwrap_err().contains(why), "{}", mes);
        }
        assert!(edit_mes(&json!({"mes": [{"name": "A", "folder": "a"}]}), &json!([me("A", 100)])).unwrap_err().contains("older"));
        // the card sends 1920x1080
        let (v, _) = edit_mes(&me_show(), &json!([{"was": "STAGE", "name": "STAGE", "width": 1280, "height": 720}])).unwrap();
        assert!(check(Path::new("/x"), &v).unwrap_err().contains("sends 1920x1080"));
        let (v, _) = edit_mes(&me_show(), &json!([{"was": "LED", "name": "LED", "width": 768, "height": 256, "keys": 99}])).unwrap();
        assert!(check(Path::new("/x"), &v).unwrap_err().contains("at most"));
    }

    /// Writing the MEs, the routing and the frame rate leaves the rest of show.json as it is.
    #[test]
    fn show_json_written() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("show.json");
        std::fs::write(&file, me_show().to_string()).unwrap();
        save_fps(&file, 25.0).unwrap();
        let routes = vec![Route::parse(&json!({"syphon": "wall", "me": "LED"}), None).unwrap()];
        save_routes(&file, &routes, &Map::from_iter([("STAGE".to_string(), Value::Null)])).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((v["fps"].clone(), v["outputs"].as_array().unwrap().len(), v["clock"].clone()), (json!(25), 1, json!("STAGE")));
        assert!(v["mes"][0].get("window").is_none());
        let renamed = save_mes(&file, &json!([{"was": "LED", "name": "WALL", "width": 768, "height": 256}])).unwrap();
        assert_eq!(renamed, [("LED".to_string(), "WALL".to_string())]);
        assert!(before(&file).is_file());
        assert_eq!(mes_summary(&file).unwrap()["mes"][0]["name"], "WALL");
    }

    #[test]
    fn routing_saved_in_show_json() {
        let dir = std::env::temp_dir().join(format!("cn-show-routes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("show.json");
        std::fs::write(&file, r#"{"buses": [{"name": "KEY", "folder": "k", "decklink": "0:1080p50:fillkey", "width": 1920}], "x": 1}"#).unwrap();
        let routes = vec![Route::parse(&json!({"decklink": "1:1080p50:fill", "me": "KEY", "feed": "clean", "ftb": false}), None).unwrap()];
        save_routes(&file, &routes, &Map::new()).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(v["x"], 1);
        assert_eq!(v["buses"][0], json!({"name": "KEY", "folder": "k", "width": 1920}));
        assert_eq!(v["outputs"], json!([{"decklink": "1:1080p50:fill", "me": "KEY", "feed": "clean", "ftb": false}]));
        // the output windows: one that is new or on another display, one that is gone
        let read = || serde_json::from_str::<Value>(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let at1 = json!({"display": 1, "fullscreen": true});
        save_routes(&file, &routes, &Map::from_iter([("KEY".to_string(), at1.clone())])).unwrap();
        assert_eq!(read()["buses"][0]["window"], at1);
        save_routes(&file, &routes, &Map::new()).unwrap();
        assert_eq!(read()["buses"][0]["window"], at1, "not asked for: stays");
        save_routes(&file, &routes, &Map::from_iter([("KEY".to_string(), Value::Null)])).unwrap();
        assert!(read()["buses"][0].get("window").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
