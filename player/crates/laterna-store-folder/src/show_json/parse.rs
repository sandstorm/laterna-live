//! show.json read and checked into a `ShowConfig`; every mistake named, with the file.
//!
//! ```json
//! {"frameRate": 50, "reference": "VIDEO" | "internal", "keepDisplayMode": false,
//!  "groups": [{"name": "Backgrounds", "folder": "led"}, {"name": "Lower thirds", "folder": "video", "autoRestart": true}],
//!  "mes": [{"name": "LED", "width": 768, "height": 256}, {"name": "VIDEO", "dsks": 2}],
//!  "outputs": [{"decklink": "0:1080p50:fillkey", "me": "VIDEO", "feed": "dsks", "name": "Beamer"},
//!              {"window": {"id": 1, "display": 1, "fullScreen": true}, "me": "LED"},
//!              {"window": {"id": 2, "keepAfloat": true}, "multiview": true},
//!              {"window": {"id": 3, "display": 2, "fullScreen": true}, "surface": 1, "section": {...}}, ...],
//!  "surfaces": [{"id": 1, "name": "Wall", "me": "LED", "feed": "program"}]}
//! ```
//! Every ME takes any scene of any group. An ME's fields besides its name are its settings (`ME_SETTINGS`);
//! an output is a `laterna_core::show::routing::route::Route`. A show none of whose outputs shows the multiview gets it in a
//! window kept afloat, unless it says `"multiview": false`. An output on a surface shows its ME and feed; a section of a file from
//! before surfaces gets one (`surface::migrated`).

use std::collections::HashMap;
use std::path::Path;

use laterna_show_types::ids::MeName;
use laterna_core::show::config::{Group, MeConfig, MeSpec, Reference, ShowConfig};
use laterna_core::show::routing::route::{self, Route, RouteJson};
use laterna_core::show::settings::AutoRestart;
use laterna_core::show::routing::surface::{self, Surface};
use laterna_core::FrameRate;
use serde_json::{Map, Value};

use super::older::upgrade;

/// An ME's fields besides its name: its settings.
const ME_SETTINGS: [&str; 4] = ["width", "height", "frameRate", "dsks"];

/// `<dir>/show.json`, checked.
pub(super) fn read(dir: &Path) -> Result<ShowConfig, String> {
    let file = dir.join("show.json");
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {}", file.display(), e))?;
    parse(dir, serde_json::from_str(&text).map_err(|e| format!("{}: {}", file.display(), e))?)
}

/// `read` for the content of `<dir>/show.json`.
pub(super) fn parse(dir: &Path, json: Value) -> Result<ShowConfig, String> {
    let in_file = |e: String| format!("{}: {}", dir.join("show.json").display(), e);
    let json = &upgrade(json).map_err(in_file)?;
    let mes = parse_mes(json).map_err(in_file)?;
    let groups = parse_groups(dir, json).map_err(in_file)?;
    let me_names: Vec<MeName> = mes.iter().map(|me| me.name.clone()).collect();
    let (routes, surfaces) = parse_outputs(json, &me_names).map_err(in_file)?;
    let frame_rate = parse_frame_rate(json).map_err(in_file)?;
    let reference = parse_reference(json, &me_names).map_err(in_file)?;
    let keep_display_mode = json.get("keepDisplayMode").and_then(|t| t.as_bool()).unwrap_or(false);
    let mut show = ShowConfig { mes, groups, frame_rate, reference, multiview: vec![], surfaces, keep_display_mode };
    show.route(&routes);
    Ok(show)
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
    let settings = me_settings(fields).map_err(|e| format!("ME {}: {}", name, e))?;
    let config = MeConfig::from_flags(&settings).map_err(|e| format!("ME {}: {}", name, e))?;
    Ok(MeSpec { name, config, routes: vec![] })
}

/// The ME's settings as strings, the way `MeConfig::from_flags` takes them; a field it does not know is an error.
fn me_settings(fields: &Map<String, Value>) -> Result<HashMap<String, String>, String> {
    let mut settings = HashMap::new();
    for (key, value) in fields.iter().filter(|(k, _)| *k != "name") {
        if !ME_SETTINGS.contains(&key.as_str()) {
            return Err(format!("unknown field \"{}\" (an ME has: name, {})", key, ME_SETTINGS.join(", ")));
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

/// "outputs" and "surfaces", checked before they go to their MEs: an output naming no ME is an error, not dropped. One without an
/// "me" is the only ME's.
fn parse_outputs(json: &Value, me_names: &[MeName]) -> Result<(Vec<Route>, Vec<Surface>), String> {
    let only_me = (me_names.len() == 1).then(|| &me_names[0]);
    let outputs = json.get("outputs").and_then(|o| o.as_array()).into_iter().flatten();
    let read = |output: &Value| serde_json::from_value::<RouteJson>(output.clone()).map_err(|e| format!("output {}: {}", output, e))?.route(only_me);
    let routes = outputs.map(read).collect::<Result<Vec<_>, _>>()?;
    let surfaces = match json.get("surfaces") {
        None | Some(Value::Null) => vec![],
        Some(list) => serde_json::from_value(list.clone()).map_err(|e| format!("surfaces: {}", e))?,
    };
    let (routes, surfaces) = surface::migrated(routes, surfaces);
    surface::check(&surfaces, &routes, me_names)?;
    let routes = surface::normalized(routes, &surfaces);
    route::check(&routes, me_names)?;
    Ok((routes, surfaces))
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
    use laterna_core::show::routing::me_edit::{DskCount, PictureSide};

    use super::*;
    use laterna_core::show::routing::display::DisplayId;
    use laterna_core::show::routing::output_window::{OutputWindow, WindowId};
    use laterna_core::show::routing::route::Sink;
    use laterna_core::show::settings::FullScreen;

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

    /// Today's shape: groups, MEs with their settings, outputs routed to MEs and the multiview, the reference.
    #[test]
    fn groups_mes_outputs() {
        let (dir, s) = show(r#"{"frameRate": 50, "reference": "VIDEO",
            "groups": [{"name": "Backgrounds", "folder": "led"}, {"folder": "video", "autoRestart": true}],
            "mes": [{"name": "LED", "width": 768, "height": 256}, {"name": "VIDEO", "dsks": 3, "frameRate": "60000/1001"}],
            "outputs": [{"decklink": "0:1080p50:fillkey", "me": "VIDEO", "feed": "dsks"}, {"syphon": "led", "me": "LED"},
                {"window": {"id": 5, "display": 1, "fullScreen": true}, "me": "LED"}, {"window": {"id": 6}, "me": "LED"},
                {"decklink": "1:1080p50:fill", "multiview": true}, {"syphon": "desk", "multiview": true}]}"#);
        let s = s.unwrap();
        assert_eq!((s.frame_rate, s.reference.clone()), (Some(FrameRate::per_second(50)), Some(Reference::parse("VIDEO"))));
        assert!(!s.keep_display_mode);
        assert_eq!(s.multiview, [Route::multiview(Sink::DeckLink("1:1080p50:fill".into())), Route::multiview(Sink::Syphon("desk".into()))]);
        assert_eq!(s.groups.iter().map(|g| (g.name.as_str(), g.auto_restart)).collect::<Vec<_>>(), [("Backgrounds", None), ("video", Some(AutoRestart(true)))]);
        assert_eq!(s.groups[0].folder, dir.join("led"));
        let led = &s.mes[0];
        assert_eq!((led.config.width, led.config.height), (PictureSide::new(768), PictureSide::new(256)));
        assert_eq!(led.routes[1].sink, Sink::Window(OutputWindow { display: Some(DisplayId(1)), full_screen: FullScreen(true), ..OutputWindow::new(WindowId(5)) }));
        assert_eq!(s.mes[1].config.dsks, DskCount::new(3));
        assert_eq!((led.config.frame_rate, s.mes[1].config.frame_rate), (None, Some(FrameRate::new(60000, 1001))));
        assert_eq!((s.mes[0].routes.len(), s.mes[1].routes.len()), (3, 1), "each output on its ME");
    }

    /// A section from before surfaces gets one; an output on a surface shows its feed, one beside it no section.
    #[test]
    fn surfaces_read() {
        let section = r#""section": {"x": 384, "y": 128, "width": 768, "height": 256}"#;
        let (_, s) = show(&format!(r#"{{"groups": [{{"folder": "g"}}], "mes": [{{"name": "LED"}}, {{"name": "STAGE"}}],
            "outputs": [{{"syphon": "a", "me": "LED", {section}}}, {{"syphon": "b", "me": "STAGE", "surface": 7, {section}}}, {{"syphon": "c", "me": "LED"}}],
            "surfaces": [{{"id": 7, "name": "Floor", "me": "LED", "feed": "clean"}}]}}"#));
        let s = s.unwrap();
        let names: Vec<(u32, &str)> = s.surfaces.iter().map(|surface| (surface.id.0, surface.name.0.as_str())).collect();
        assert_eq!(names, [(7, "Floor"), (8, "LED")]);
        let led: Vec<(Option<u32>, bool)> = s.mes[0].routes.iter().map(|route| (route.surface.map(|id| id.0), route.section.is_some())).collect();
        assert_eq!(led, [(Some(8), true), (Some(7), true), (None, false)], "the surface's ME wins");
        assert_eq!(s.mes[0].routes[1].shows, laterna_core::show::routing::route::Shown::Me { me: "LED".into(), feed: laterna_core::show::routing::route::Feed::Clean, ftb: laterna_core::show::settings::FadesWithFtb(true) });
        let wrong = r#"{"groups": [{"folder": "g"}], "mes": [{"name": "LED"}], "outputs": [{"syphon": "a", "surface": 2}]}"#;
        assert!(err(wrong).contains("no surface 2"));
        assert!(err(r#"{"groups": [{"folder": "g"}], "mes": [{"name": "LED"}], "surfaces": [{"id": 1, "name": "x", "me": "NOPE"}]}"#).contains("NOPE"));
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
        assert!(err(r#"{"mes": [{"name": "A"}], "groups": [{"folder": "a"}], "outputs": [{"window": {"id": 1, "fullscreen": true}, "me": "A"}]}"#).contains("unknown field"));
        assert!(err(r#"{"mes": [{"name": "A"}], "groups": [{"folder": "a"}], "multiview": {"dsiplay": 1}}"#).contains("multiview {\"dsiplay\":1}"));
        assert!(err(r#"{"mes": [7]}"#).contains("not an object"));
        assert!(err(r#"{"mes": [{"name": "A", "widht": 5}], "groups": [{"folder": "a"}]}"#).contains("unknown field \"widht\""));
        assert!(err(r#"{"mes": [{"name": "A", "dsks": "x"}], "groups": [{"folder": "a"}]}"#).contains("ME A: bad dsks"));
        assert!(err(r#"{"mes": [{"name": "A", "dsks": 99}], "groups": [{"folder": "a"}]}"#).contains("at most"));
    }
}
