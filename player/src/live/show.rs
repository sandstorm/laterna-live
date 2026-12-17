//! A show folder's `show.json`: its MEs, the source pool's groups, its outputs, frame rate and clock.

use std::collections::HashMap;
use std::path::Path;

use super::bus::{BusSpec, MeConfig};

/// An ME's fields besides name, folder and window: its settings, and (older shows) its program outputs.
const ME_FIELDS: [&str; 6] = ["width", "height", "fps", "keys", "decklink", "syphon"];
use super::pool::Group;
use super::route;

/// A show: its MEs, the source pool's groups, the frame rate and what drives the show clock.
pub struct Show {
    pub mes: Vec<BusSpec>,
    pub groups: Vec<Group>,
    pub fps: Option<f64>,
    pub clock: Option<String>,
    /// "onTop": false starts the multiview as a normal window (default: above other windows)
    pub on_top: Option<bool>,
    /// "keepDisplayMode": true leaves the display of a fullscreen output as it is set (default, macOS: full HD at the
    /// show's frame rate while the output is open)
    pub keep_display_mode: bool,
}

/// `<dir>/show.json`: {"fps": 50, "clock": "VIDEO" | "internal",
/// "groups": [{"name": "Backgrounds", "folder": "led"}, {"name": "Lower thirds", "folder": "video", "restart": true}],
/// "mes": [{"name": "LED", "width": 768, "height": 256, "window": {"display": 1, "fullscreen": true}},
/// {"name": "VIDEO", "keys": 2}],
/// "outputs": [{"decklink": "0:1080p50:fillkey", "me": "VIDEO", "feed": "keys"}, ...], "onTop": false} (live/route.rs).
/// Every ME takes any patch of any group. Shows from before the pool give each ME a "folder" instead of "groups":
/// each folder becomes a group. "buses" is the older name of "mes"; an ME's older "decklink" / "syphon" fields are
/// program outputs. Every other field of an ME is one of live's flags (width, height, fps, keys).
pub fn read(dir: &Path) -> Result<Show, String> {
    let file = dir.join("show.json");
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {}", file.display(), e))?;
    parse(dir, &serde_json::from_str(&text).map_err(|e| format!("{}: {}", file.display(), e))?)
}

/// `read` for the content of `<dir>/show.json`.
pub fn parse(dir: &Path, v: &serde_json::Value) -> Result<Show, String> {
    let file = dir.join("show.json");
    let buses = v.get("mes").or(v.get("buses")).and_then(|b| b.as_array()).ok_or(format!("{}: no \"mes\" list", file.display()))?;
    let mut out = vec![];
    for (i, b) in buses.iter().enumerate() {
        let o = b.as_object().ok_or(format!("{}: bus {} is not an object", file.display(), i + 1))?;
        let folder = o.get("folder").and_then(|f| f.as_str());
        if let Some(folder) = folder.filter(|f| f.contains("..") || f.contains('/')) {
            return Err(format!("{}: folder {}: a subfolder of the show, one level", file.display(), folder));
        }
        let name = o.get("name").and_then(|n| n.as_str()).or(folder).ok_or(format!("{}: ME {} has no \"name\"", file.display(), i + 1))?.to_string();
        let window = match o.get("window") {
            None | Some(serde_json::Value::Null) | Some(serde_json::Value::Bool(false)) => None,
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
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Array(a) => a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(","),
                other => other.to_string(),
            };
            flags.insert(k.clone(), s);
        }
        let routes = route::from_flags(&name, &flags);
        let config = MeConfig::from_flags(&flags).map_err(|e| format!("{}: ME {}: {}", file.display(), name, e))?;
        out.push(BusSpec { name, folder: folder.map(|f| dir.join(f)), config, routes, window });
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
    Ok(Show { mes: out, groups, fps, clock, on_top, keep_display_mode })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(json: &str) -> (std::path::PathBuf, Result<Show, String>) {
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
        let shows = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shows");
        for d in std::fs::read_dir(&shows).unwrap().flatten().map(|d| d.path()).filter(|d| d.join("show.json").is_file()) {
            read(&d).unwrap_or_else(|e| panic!("{}", e));
        }
    }

    /// neoscon-live takes its LED and lower-third groups from the other shows (symlinked folders) and has shaders
    /// of its own; every shader there compiles.
    #[test]
    fn neoscon_live() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shows/neoscon-live");
        let show = read(&dir).unwrap();
        assert_eq!(show.mes.iter().map(|m| (m.name.as_str(), m.config.width, m.config.height)).collect::<Vec<_>>(), [("LED", Some(768), Some(256)), ("STAGE", Some(1920), Some(1080))]);
        let entries = super::super::pool::scan(&dir, &show.groups).unwrap();
        let count = |g: usize| entries.iter().filter(|e| e.group == g).count();
        assert_eq!((count(0), count(1), count(2)), (30, 6, 8), "led, bigscreen, lower thirds");
        assert!(entries.iter().any(|e| e.id == "lowerthirds/03-lt-neoscon-bar"));
        for e in entries.iter().filter(|e| e.group == 1) {
            let src = std::fs::read_to_string(&e.patch).unwrap();
            laterna_isf::doc::parse(&src).unwrap_or_else(|err| panic!("{}: {}", e.id, err));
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
}
