//! show.json read and checked into a `ShowConfig`; every mistake named, with the file.
//!
//! ```json
//! {"frameRate": 50, "reference": "VIDEO" | "internal", "alwaysOnTop": false, "keepDisplayMode": false,
//!  "groups": [{"name": "Backgrounds", "folder": "led"}, {"name": "Lower thirds", "folder": "video", "autoRestart": true}],
//!  "mes": [{"name": "LED", "width": 768, "height": 256, "window": {"display": 1, "fullscreen": true}}, {"name": "VIDEO", "dsks": 2}],
//!  "outputs": [{"decklink": "0:1080p50:fillkey", "me": "VIDEO", "feed": "dsks", "name": "Beamer"}, ...],
//!  "multiview": {"display": 2, "name": "Desk"}}
//! ```
//! Every ME takes any scene of any group. An ME's fields besides name and window are its settings (`ME_SETTINGS`);
//! an output is a `laterna_core::show::route::Route`. "multiview" is the multiview's window, fullscreen on a display or
//! (without "display") floating; `false`: the show has none; left out: it floats.

use std::collections::HashMap;
use std::path::Path;

use laterna_core::show::config::{Group, MeConfig, MeName, MeSpec, MultiviewWindow, OutputWindow, Reference, ShowConfig};
use laterna_core::show::route::{self, Route, RouteJson, Sink};
use laterna_core::show::settings::{AlwaysOnTop, AutoRestart};
use laterna_core::FrameRate;
use serde_json::{Map, Value};

/// An ME's fields besides name and window: its settings.
const ME_SETTINGS: [&str; 4] = ["width", "height", "frameRate", "dsks"];

/// `<dir>/show.json`, checked.
pub(super) fn read(dir: &Path) -> Result<ShowConfig, String> {
    let file = dir.join("show.json");
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {}", file.display(), e))?;
    parse(dir, &serde_json::from_str(&text).map_err(|e| format!("{}: {}", file.display(), e))?)
}

/// `read` for the content of `<dir>/show.json`.
pub(super) fn parse(dir: &Path, json: &Value) -> Result<ShowConfig, String> {
    let in_file = |e: String| format!("{}: {}", dir.join("show.json").display(), e);
    let mut mes = parse_mes(json).map_err(in_file)?;
    let groups = parse_groups(dir, json).map_err(in_file)?;
    let me_names: Vec<MeName> = mes.iter().map(|me| me.name.clone()).collect();
    for route in parse_outputs(json, &me_names).map_err(in_file)? {
        if let Some(me) = mes.iter_mut().find(|me| me.name == route.me) {
            me.routes.push(route);
        }
    }
    let frame_rate = parse_frame_rate(json).map_err(in_file)?;
    let reference = parse_reference(json, &me_names).map_err(in_file)?;
    let multiview = parse_multiview(json).map_err(in_file)?;
    let always_on_top = json.get("alwaysOnTop").and_then(|t| t.as_bool()).map(AlwaysOnTop);
    let keep_display_mode = json.get("keepDisplayMode").and_then(|t| t.as_bool()).unwrap_or(false);
    Ok(ShowConfig { mes, groups, frame_rate, reference, multiview, always_on_top, keep_display_mode })
}

/// "mes": at least one, each with a name; their routes still empty.
fn parse_mes(json: &Value) -> Result<Vec<MeSpec>, String> {
    let list = json.get("mes").and_then(|m| m.as_array()).ok_or("no \"mes\" list")?;
    let mes = list.iter().enumerate().map(|(i, me)| parse_me(i + 1, me)).collect::<Result<Vec<_>, _>>()?;
    if mes.is_empty() {
        return Err("no MEs".into());
    }
    Ok(mes)
}

/// The `number`th ME (from 1, for the error).
fn parse_me(number: usize, json: &Value) -> Result<MeSpec, String> {
    let fields = json.as_object().ok_or(format!("ME {} is not an object", number))?;
    let name = fields.get("name").and_then(|n| n.as_str()).ok_or(format!("ME {} has no \"name\"", number)).map(MeName::from)?;
    let window = match fields.get("window") {
        None | Some(Value::Null) => None,
        Some(w) => Some(serde_json::from_value::<OutputWindow>(w.clone()).map_err(|e| format!("ME {}: window {}: {}", name, w, e))?),
    };
    let settings = me_settings(fields).map_err(|e| format!("ME {}: {}", name, e))?;
    let config = MeConfig::from_flags(&settings).map_err(|e| format!("ME {}: {}", name, e))?;
    Ok(MeSpec { name, config, routes: vec![], window })
}

/// The ME's settings as strings, the way `MeConfig::from_flags` takes them; a field it does not know is an error.
fn me_settings(fields: &Map<String, Value>) -> Result<HashMap<String, String>, String> {
    let mut settings = HashMap::new();
    for (key, value) in fields.iter().filter(|(k, _)| !["name", "window"].contains(&k.as_str())) {
        if !ME_SETTINGS.contains(&key.as_str()) {
            return Err(format!("unknown field \"{}\" (an ME has: name, window, {})", key, ME_SETTINGS.join(", ")));
        }
        let text = match value {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        settings.insert(key.clone(), text);
    }
    Ok(settings)
}

/// "groups": at least one, each a subfolder of the show.
fn parse_groups(dir: &Path, json: &Value) -> Result<Vec<Group>, String> {
    let mut groups = vec![];
    for (i, group) in json.get("groups").and_then(|g| g.as_array()).into_iter().flatten().enumerate() {
        let folder = group.get("folder").and_then(|f| f.as_str()).ok_or(format!("group {} has no \"folder\"", i + 1))?;
        if folder.contains("..") || folder.starts_with('/') {
            return Err(format!("group folder {}: a subfolder of the show", folder));
        }
        let name = group.get("name").and_then(|n| n.as_str()).unwrap_or(folder).to_string();
        groups.push(Group { name, folder: dir.join(folder), auto_restart: group.get("autoRestart").and_then(|r| r.as_bool()).map(AutoRestart) });
    }
    if groups.is_empty() {
        return Err("no \"groups\"".into());
    }
    Ok(groups)
}

/// "outputs", checked before they go to their MEs: an output naming no ME is an error, not dropped. One without an
/// "me" is the only ME's.
fn parse_outputs(json: &Value, me_names: &[MeName]) -> Result<Vec<Route>, String> {
    let only_me = (me_names.len() == 1).then(|| &me_names[0]);
    let outputs = json.get("outputs").and_then(|o| o.as_array()).into_iter().flatten();
    let read = |output: &Value| serde_json::from_value::<RouteJson>(output.clone()).map_err(|e| format!("output {}: {}", output, e))?.route(only_me);
    let routes = outputs.map(read).collect::<Result<Vec<_>, _>>()?;
    route::check(&routes, me_names)?;
    if routes.iter().any(|route| route.sink == Sink::MultiviewWindow) {
        return Err("the multiview's window belongs to the show: \"multiview\": {\"display\": 1}, not into \"outputs\"".into());
    }
    Ok(routes)
}

/// "multiview": its window, or false: none.
fn parse_multiview(json: &Value) -> Result<Option<MultiviewWindow>, String> {
    match json.get("multiview") {
        None | Some(Value::Null) => Ok(Some(MultiviewWindow::default())),
        Some(Value::Bool(false)) => Ok(None),
        Some(window) => serde_json::from_value(window.clone()).map(Some).map_err(|e| format!("multiview {}: {} (or false: no multiview)", window, e)),
    }
}

fn parse_frame_rate(json: &Value) -> Result<Option<FrameRate>, String> {
    match json.get("frameRate") {
        None | Some(Value::Null) => Ok(None),
        Some(rate) => serde_json::from_value(rate.clone()).map(Some).map_err(|_| format!("frameRate {}: a frame rate (50, 59.94, \"60000/1001\")", rate)),
    }
}

/// "reference": "internal" or an ME's name.
fn parse_reference(json: &Value, me_names: &[MeName]) -> Result<Option<Reference>, String> {
    let reference = json.get("reference").and_then(|c| c.as_str()).map(Reference::parse);
    if let Some(Reference::Me(name)) = reference.as_ref().filter(|r| matches!(r, Reference::Me(name) if !me_names.contains(name))) {
        return Err(format!("reference {}: \"internal\" or an ME's name", name));
    }
    Ok(reference)
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::show::config::DisplayId;

    fn show(json: &str) -> (std::path::PathBuf, Result<ShowConfig, String>) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("show.json"), json).unwrap();
        (dir.path().to_path_buf(), read(dir.path()))
    }

    fn err(json: &str) -> String {
        match show(json).1 {
            Ok(_) => panic!("no error for {}", json),
            Err(e) => e,
        }
    }

    /// Today's shape: groups, MEs with their flags and window, outputs routed to MEs, the reference.
    #[test]
    fn groups_mes_outputs() {
        let (dir, s) = show(r#"{"frameRate": 50, "reference": "VIDEO", "alwaysOnTop": false,
            "groups": [{"name": "Backgrounds", "folder": "led"}, {"folder": "video", "autoRestart": true}],
            "mes": [{"name": "LED", "width": 768, "height": 256, "window": {"display": 1, "fullscreen": true}}, {"name": "VIDEO", "dsks": 3, "frameRate": "60000/1001"}],
            "outputs": [{"decklink": "0:1080p50:fillkey", "me": "VIDEO", "feed": "dsks"}, {"syphon": "led", "me": "LED"}]}"#);
        let s = s.unwrap();
        assert_eq!((s.frame_rate, s.reference.clone(), s.always_on_top), (Some(FrameRate::per_second(50)), Some(Reference::parse("VIDEO")), Some(AlwaysOnTop(false))));
        assert!(!s.keep_display_mode);
        assert_eq!(s.multiview, Some(MultiviewWindow::default()), "a file without it: it floats");
        assert_eq!(s.groups.iter().map(|g| (g.name.as_str(), g.auto_restart)).collect::<Vec<_>>(), [("Backgrounds", None), ("video", Some(AutoRestart(true)))]);
        assert_eq!(s.groups[0].folder, dir.join("led"));
        let led = &s.mes[0];
        assert_eq!((led.config.width, led.config.height), (Some(768), Some(256)));
        assert_eq!(led.window, Some(OutputWindow { display: Some(DisplayId(1)), fullscreen: true }));
        assert_eq!(s.mes[1].config.dsks, Some(3));
        assert_eq!((led.config.frame_rate, s.mes[1].config.frame_rate), (None, Some(FrameRate::new(60000, 1001))));
        assert_eq!((s.mes[0].routes.len(), s.mes[1].routes.len()), (1, 1), "each output on its ME");
    }

    /// The shapes from before: "buses", a folder per ME, an ME's own "decklink" / "syphon": refused, named.
    #[test]
    fn older_shapes_refused() {
        assert!(err(r#"{"buses": [{"name": "A"}], "groups": [{"folder": "a"}]}"#).contains("no \"mes\""));
        assert!(err(r#"{"mes": [{"name": "A", "folder": "a"}], "groups": [{"folder": "a"}]}"#).contains("unknown field \"folder\""));
        assert!(err(r#"{"mes": [{"name": "A", "syphon": "x"}], "groups": [{"folder": "a"}]}"#).contains("unknown field \"syphon\""));
        assert!(err(r#"{"mes": [{"name": "A"}]}"#).contains("no \"groups\""));
    }

    /// The shows in the repository load.
    #[test]
    fn repository_shows_load() {
        let shows = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../shows");
        for d in std::fs::read_dir(&shows).unwrap().flatten().map(|d| d.path()).filter(|d| d.join("show.json").is_file()) {
            read(&d).unwrap_or_else(|e| panic!("{}", e));
        }
    }

    #[test]
    fn mistakes_are_named() {
        assert!(err(r#"{"groups": [{"folder": "a"}]}"#).contains("show.json: no \"mes\""));
        assert!(err(r#"{"mes": [], "groups": [{"folder": "a"}]}"#).contains("no MEs"));
        assert!(err(r#"{"mes": [{"name": "A"}]}"#).contains("no \"groups\""));
        assert!(err(r#"{"mes": [{"name": "A"}], "groups": [{"folder": "/etc"}]}"#).contains("a subfolder of the show"));
        assert!(err(r#"{"mes": [{"name": "A"}], "groups": [{"folder": "a"}], "reference": "B"}"#).contains("reference B"));
        assert!(err(r#"{"mes": [{"name": "A"}], "groups": [{"folder": "a"}], "outputs": [{"syphon": "x", "me": "B"}]}"#).contains("no ME"));
        assert!(err(r#"{"mes": [{"name": "A"}], "groups": [{"folder": "a"}], "outputs": [{"window": true, "multiview": true}]}"#).contains("belongs to the show"));
        assert!(err(r#"{"mes": [{"name": "A"}], "groups": [{"folder": "a"}], "multiview": {"dsiplay": 1}}"#).contains("multiview {\"dsiplay\":1}"));
        assert!(err(r#"{"mes": [7]}"#).contains("not an object"));
        assert!(err(r#"{"mes": [{"name": "A", "widht": 5}], "groups": [{"folder": "a"}]}"#).contains("unknown field \"widht\""));
        assert!(err(r#"{"mes": [{"name": "A", "dsks": "x"}], "groups": [{"folder": "a"}]}"#).contains("ME A: bad dsks"));
        assert!(err(r#"{"mes": [{"name": "A", "dsks": 99}], "groups": [{"folder": "a"}]}"#).contains("at most"));
    }
}
