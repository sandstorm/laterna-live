//! The show's sources: one pool of patches in groups (a group is a folder of the show, its subfolders holding a
//! `patch.json`, a Shadertoy `image.glsl` or an ISF `*.fs`: source::content_file), shared by every ME, and the operator page's layout of them.
//!
//! An entry's id is its folder relative to the show root ("video/03-lt-bar"; with `--folder` just the name).
//! Every patch can go on every row of every ME (PVW, PGM, KEY 1..n). The layout (`<root>/layout.json`, version 3,
//! written by the web page) holds, by id: the column order, restart on take, the frame rate cap, and which buttons
//! are visible: `"vis": {"<ME>" | "*": {"pvw" | "pgm" | "dskN": {id: bool}}}` (an ME's own setting, else "*", else
//! by name: `key-…` / `lt-…` patches on the key rows, the others on PVW / PGM).
//!
//! Earlier layouts are converted when read: version 2's scene / key roles (where they differ from the name) become
//! "*" visibility, its stars the visibility of that ME's rows; the per-folder layout.json files before that are
//! merged first.
//!
//! Restart on take: the patch waits at its first frame until it goes on air (a lower third animates in), and is
//! loaded again once it is off air. Set per patch; else its group's `restart`; else on for `key-…` / `lt-…`
//! patches, and for the others when the switcher runs with `--restart-at-take`.
//!
//! A patch can be capped ("cap": {id: {"fps": 2, "blend": true}}): it renders at most that often, crossfading (the
//! default) or holding in between (source.rs). The page shows each patch's cost (CPU ms per frame, frames a second) as
//! the sources report it (`cost`).
//!
//! Sources are shared: an ME asking for a patch that another ME of the same size already runs gets that one
//! (`source`), so it renders once per show tick. A saved patch file is a new source (the key holds its save time).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock, Weak};
use std::time::SystemTime;

use serde_json::{json, Map, Value};

use super::bus::Log;
use super::source::{Cap, Scale, Source};
use crate::timing::Cost;
use crate::gl::ShareGroup;

pub const LAYOUT: &str = "layout.json";

#[derive(Clone, Debug)]
pub struct Group {
    pub name: String,
    pub folder: PathBuf,
    /// restart on take for its patches (None: by role)
    pub restart: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct Entry {
    /// the patch folder relative to the show root, '/'-separated
    pub id: String,
    /// the patch folder's name
    pub name: String,
    pub group: usize,
    /// the file it shows (patch.json, image.glsl or *.fs)
    pub patch: PathBuf,
}

/// The group folders' patches: the groups in order, each sorted by name.
pub fn scan(root: &Path, groups: &[Group]) -> Result<Vec<Entry>, String> {
    let mut out = vec![];
    for (g, group) in groups.iter().enumerate() {
        let dir = std::fs::read_dir(&group.folder).map_err(|e| format!("{}: {}", group.folder.display(), e))?;
        let mut v: Vec<Entry> = dir
            .flatten()
            .map(|d| d.path())
            .filter_map(|p| {
                let file = super::source::content_file(&p)?;
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                Some(Entry { id: rel_id(root, &p), name, group: g, patch: file })
            })
            .collect();
        v.sort_by_key(|a| a.name.to_lowercase());
        out.extend(v);
    }
    Ok(out)
}

fn rel_id(root: &Path, p: &Path) -> String {
    let rel = p.strip_prefix(root).unwrap_or(p);
    rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

/// `key-…` and `lt-…` (after an optional number): shown on the key rows and restarting on take by default.
pub fn key_by_name(name: &str) -> bool {
    let n = name.trim_start_matches(|c: char| c.is_ascii_digit());
    let n = if n.len() < name.len() { n.strip_prefix('-').unwrap_or(n) } else { n };
    let n = n.to_ascii_lowercase();
    n.starts_with("key-") || n.starts_with("lt-")
}

/// A running source is shared by the patch file, its save time, the output size and the render scale.
type SourceKey = (PathBuf, Option<SystemTime>, (i32, i32), Scale);

pub struct Pool {
    pub root: PathBuf,
    pub groups: Vec<Group>,
    entries: RwLock<Arc<Vec<Entry>>>,
    /// per id: the last load error or unsupported ops
    notes: Mutex<HashMap<String, String>>,
    layout: Mutex<Value>,
    /// the layout's caps, by id
    caps: RwLock<HashMap<String, Cap>>,
    /// the layout's render scales, by id
    scales: RwLock<HashMap<String, Scale>>,
    /// per id: the last second's cost while it ran
    /// per patch: its last second's cost and when it was measured
    costs: Mutex<HashMap<String, (Cost, std::time::Instant)>>,
    /// --restart-at-take: scenes restart on take too
    restart_scenes: bool,
    sources: Mutex<HashMap<SourceKey, Weak<Source>>>,
}

impl Pool {
    /// `legacy`: (ME name, its folder) of shows from before the pool, whose layout.json files are merged.
    pub fn new(root: PathBuf, groups: Vec<Group>, restart_scenes: bool, legacy: &[(String, PathBuf)]) -> Result<Pool, String> {
        let entries = scan(&root, &groups)?;
        if entries.is_empty() {
            let folders: Vec<String> = groups.iter().map(|g| g.folder.display().to_string()).collect();
            return Err(format!("{}: no subfolders with a patch.json, image.glsl or *.fs", folders.join(", ")));
        }
        let layout = upgrade(load_layout(&root, legacy), &entries);
        let caps = RwLock::new(caps_of(&layout));
        let scales = RwLock::new(scales_of(&layout));
        Ok(Pool {
            caps,
            scales,
            costs: Default::default(),
            root,
            groups,
            entries: RwLock::new(Arc::new(entries)),
            notes: Default::default(),
            layout: Mutex::new(layout),
            restart_scenes,
            sources: Default::default(),
        })
    }

    pub fn entries(&self) -> Arc<Vec<Entry>> {
        self.entries.read().unwrap().clone()
    }

    /// Reads the folders again (new or removed patches); the number of patches.
    pub fn rescan(&self) -> Result<usize, String> {
        let v = scan(&self.root, &self.groups)?;
        let n = v.len();
        *self.entries.write().unwrap() = Arc::new(v);
        Ok(n)
    }

    pub fn note(&self, id: &str) -> Option<String> {
        self.notes.lock().unwrap().get(id).cloned()
    }
    pub fn set_note(&self, id: &str, note: Option<String>) {
        let mut n = self.notes.lock().unwrap();
        match note {
            Some(s) => n.insert(id.to_string(), s),
            None => n.remove(id),
        };
    }

    pub fn layout(&self) -> Value {
        self.layout.lock().unwrap().clone()
    }

    /// A layout from the page (cleaned), in effect at once and saved.
    pub fn set_layout(&self, v: &Value) -> Result<(), String> {
        let l = clean_layout(v).ok_or("layout {order, restart, cap, vis} needed")?;
        let file = self.root.join(LAYOUT);
        std::fs::write(&file, serde_json::to_string_pretty(&l).unwrap_or_default() + "\n").map_err(|e| format!("{}: {}", file.display(), e))?;
        *self.caps.write().unwrap() = caps_of(&l);
        *self.scales.write().unwrap() = scales_of(&l);
        *self.layout.lock().unwrap() = l;
        Ok(())
    }

    /// How often the patch `id` renders.
    /// The size the patch renders at (a change: the MEs load it again at that size).
    pub fn scale(&self, id: &str) -> Scale {
        self.scales.read().unwrap().get(id).copied().unwrap_or_default()
    }

    pub fn cap(&self, id: &str) -> Cap {
        self.caps.read().unwrap().get(id).copied().unwrap_or_default()
    }

    pub fn set_cost(&self, id: &str, c: Cost) {
        self.costs.lock().unwrap().insert(id.to_string(), (c, std::time::Instant::now()));
    }
    /// The patch's cost when it last ran, and whether it runs now (measured in the last 2.5 s).
    pub fn cost(&self, id: &str) -> Option<(Cost, bool)> {
        self.costs.lock().unwrap().get(id).map(|(c, t)| (*c, t.elapsed().as_secs_f32() < 2.5))
    }

    /// The patch waits at its first frame until it goes on air.
    pub fn restart(&self, e: &Entry) -> bool {
        let l = self.layout.lock().unwrap();
        if let Some(b) = l["restart"].get(&e.id).and_then(|b| b.as_bool()) {
            return b;
        }
        if let Some(b) = self.groups.get(e.group).and_then(|g| g.restart) {
            return b;
        }
        key_by_name(&e.name) || self.restart_scenes
    }

    /// The source for `e` at `size`: the one an ME of this size already runs (unless `fresh`: a new one, e.g. to
    /// wait at its first frame again), else a new one (`held`: waiting at its first frame).
    #[allow(clippy::too_many_arguments)]
    pub fn source(&self, e: &Entry, size: (i32, i32), fresh: bool, held: bool, group: ShareGroup, log: Log, tag: String) -> Result<Arc<Source>, String> {
        let mtime = std::fs::metadata(&e.patch).and_then(|m| m.modified()).ok();
        let scale = self.scale(&e.id);
        let key = (e.patch.clone(), mtime, size, scale);
        let mut map = self.sources.lock().unwrap();
        map.retain(|_, w| w.strong_count() > 0);
        if !fresh {
            if let Some(s) = map.get(&key).and_then(|w| w.upgrade()).filter(|s| !s.failed()) {
                return Ok(s);
            }
        }
        let s = Arc::new(Source::spawn(e.id.clone(), e.patch.to_string_lossy().into_owned(), group, size, scale, held, log, tag)?);
        // a copy waiting at its first frame is its ME's own (another ME would get it frozen)
        if !held {
            map.insert(key, Arc::downgrade(&s));
        }
        Ok(s)
    }

    /// Running sources of the patch `id` (all sizes, all save times).
    #[cfg(test)]
    pub fn live_sources(&self, id: &str) -> usize {
        let e = self.entries().iter().find(|e| e.id == id).cloned();
        let map = self.sources.lock().unwrap();
        map.iter().filter(|(k, w)| e.as_ref().is_some_and(|e| k.0 == e.patch) && w.strong_count() > 0).count()
    }
}

fn scales_of(l: &Value) -> HashMap<String, Scale> {
    let mut m = HashMap::new();
    for (id, c) in l["scale"].as_object().into_iter().flatten() {
        if let Some(div @ (2 | 4)) = c["div"].as_u64() {
            m.insert(id.clone(), Scale { div: div as u8, dither: c["dither"].as_bool().unwrap_or(false) });
        }
    }
    m
}

fn caps_of(l: &Value) -> HashMap<String, Cap> {
    let mut m = HashMap::new();
    for (id, c) in l["cap"].as_object().into_iter().flatten() {
        let fps = c["fps"].as_f64().unwrap_or(0.0) as f32;
        if fps > 0.0 {
            m.insert(id.clone(), Cap { fps, blend: c["blend"].as_bool().unwrap_or(true) });
        }
    }
    m
}

fn strings(v: &Value) -> Option<Vec<String>> {
    v.as_array()?.iter().map(|x| x.as_str().map(String::from)).collect()
}

/// A row name: "pvw", "pgm", "dsk1".."dsk8".
fn row_name(k: &str) -> bool {
    k == "pvw" || k == "pgm" || k.strip_prefix("dsk").and_then(|n| n.parse::<usize>().ok()).is_some_and(|n| (1..=super::bus::MAX_KEYS).contains(&n))
}

/// Keeps what the layout holds: {order: [ids], restart: {id: bool}, cap: {id: {fps, blend}},
/// vis: {ME | "*": {row: {id: bool}}}}.
pub fn clean_layout(v: &Value) -> Option<Value> {
    let mut restart = Map::new();
    for (id, b) in v.get("restart").and_then(|r| r.as_object()).into_iter().flatten() {
        restart.insert(id.clone(), json!(b.as_bool()?));
    }
    let mut cap = Map::new();
    for (id, c) in v.get("cap").and_then(|r| r.as_object()).into_iter().flatten() {
        let fps = c.get("fps")?.as_f64()?;
        if fps > 0.0 {
            cap.insert(id.clone(), json!({"fps": fps.min(240.0), "blend": c.get("blend").and_then(|b| b.as_bool()).unwrap_or(true)}));
        }
    }
    let mut scale = Map::new();
    for (id, c) in v.get("scale").and_then(|r| r.as_object()).into_iter().flatten() {
        let div = c.get("div")?.as_u64()?;
        if div == 2 || div == 4 {
            scale.insert(id.clone(), json!({"div": div, "dither": c.get("dither").and_then(|b| b.as_bool()).unwrap_or(false)}));
        }
    }
    let mut vis = Map::new();
    for (me, rows) in v.get("vis").and_then(|r| r.as_object()).into_iter().flatten() {
        let mut m = Map::new();
        for (row, ids) in rows.as_object()? {
            if !row_name(row) {
                continue;
            }
            let mut r = Map::new();
            for (id, b) in ids.as_object()? {
                r.insert(id.clone(), json!(b.as_bool()?));
            }
            m.insert(row.clone(), Value::Object(r));
        }
        vis.insert(me.clone(), Value::Object(m));
    }
    Some(json!({"version": 3, "order": strings(v.get("order")?)?, "restart": restart, "cap": cap, "scale": scale, "vis": vis}))
}

/// A version 2 layout (or the per-folder ones merged into that shape) as version 3, for these patches: roles that
/// differ from the name become "*" visibility (and restart, which followed the role), an ME's stars the
/// visibility of its rows (a row without stars showed all of its section).
fn upgrade(l: Value, entries: &[Entry]) -> Value {
    if l["version"] == 3 {
        return clean_layout(&l).unwrap_or_else(|| json!({"version": 3, "order": [], "restart": {}, "cap": {}, "vis": {}}));
    }
    let has = |k: &str, id: &str| l[k].as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some(id)));
    let key = |e: &Entry| if has("keys", &e.id) { true } else if has("scenes", &e.id) { false } else { key_by_name(&e.name) };
    let rows: Vec<String> = ["pvw", "pgm"].iter().map(|r| r.to_string()).chain((1..=super::bus::MAX_KEYS).map(|k| format!("dsk{}", k))).collect();
    let on_row = |row: &str, k: bool| if row.starts_with("dsk") { k } else { !k };
    let mut restart = l["restart"].as_object().cloned().unwrap_or_default();
    let mut all = Map::new();
    for e in entries.iter().filter(|e| key(e) != key_by_name(&e.name)) {
        for row in &rows {
            all.entry(row.clone()).or_insert_with(|| json!({}))[&e.id] = json!(on_row(row, key(e)));
        }
        restart.entry(e.id.clone()).or_insert(json!(key(e)));
    }
    let mut vis = Map::new();
    vis.insert("*".into(), Value::Object(all));
    for (me, st) in l["stars"].as_object().into_iter().flatten() {
        let mut m = Map::new();
        for row in &rows {
            let star = if row.starts_with("dsk") { row.as_str() } else { "scene" };
            let starred = strings(&st[star]).unwrap_or_default();
            if starred.is_empty() {
                continue;
            }
            // starred: visible; the rest of that section hidden; the other section stays hidden by its role
            let r: Map<String, Value> = entries.iter().map(|e| (e.id.clone(), json!(starred.contains(&e.id)))).collect();
            m.insert(row.clone(), Value::Object(r));
        }
        vis.insert(me.clone(), Value::Object(m));
    }
    let order = l["order"].clone();
    clean_layout(&json!({"order": if order.is_array() { order } else { json!([]) }, "restart": restart, "cap": l["cap"].clone(), "vis": vis}))
        .unwrap_or_else(|| json!({"version": 3, "order": [], "restart": {}, "cap": {}, "vis": {}}))
}

/// `<root>/layout.json`, or the earlier per-folder ones merged (`legacy`: ME name and its folder; with
/// `--folder` that folder is the root).
fn load_layout(root: &Path, legacy: &[(String, PathBuf)]) -> Value {
    let read = |f: &Path| std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(|v| v.is_object());
    if let Some(v) = read(&root.join(LAYOUT)).filter(|v| v["version"] == 2 || v["version"] == 3) {
        return v;
    }
    let (mut order, mut keys, mut scenes) = (vec![], vec![], vec![]);
    let mut stars = Map::new();
    let mut seen: Vec<&PathBuf> = vec![];
    for (_, folder) in legacy {
        if seen.contains(&folder) {
            continue;
        }
        seen.push(folder);
        let Some(l) = read(&folder.join(LAYOUT)) else { continue };
        let id = |n: &str| rel_id(root, &folder.join(n));
        let ids = |v: &Value| strings(v).unwrap_or_default().iter().map(|n| id(n)).collect::<Vec<_>>();
        order.extend(ids(&l["order"]));
        let mut st = Map::new();
        if l.get("sections").is_some() || l.get("stars").is_some() {
            keys.extend(ids(&l["sections"]["keys"]));
            scenes.extend(ids(&l["sections"]["scenes"]));
            for (k, list) in l["stars"].as_object().into_iter().flatten() {
                st.insert(k.clone(), json!(ids(list)));
            }
        } else {
            // {order, scene, key}: "key" starred a patch for every DSK row
            let (sc, ky) = (ids(&l["scene"]), ids(&l["key"]));
            keys.extend(ky.iter().filter(|n| !sc.contains(n)).cloned());
            scenes.extend(sc.clone());
            st.insert("scene".into(), json!(sc));
            st.insert("dsk1".into(), json!(ky));
            st.insert("dsk2".into(), json!(ky));
        }
        for (me, _) in legacy.iter().filter(|(_, f)| f == folder) {
            stars.insert(me.clone(), Value::Object(st.clone()));
        }
    }
    json!({"version": 2, "order": order, "keys": keys, "scenes": scenes, "restart": {}, "stars": stars})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_by_name() {
        assert!(key_by_name("lt-bar"));
        assert!(key_by_name("03-lt-bar"));
        assert!(key_by_name("Key-logo"));
        assert!(!key_by_name("bg-lt-x"));
        assert!(!key_by_name("12-shader"));
    }

    #[test]
    fn pool_of_groups_with_layout_and_restart() {
        let root = std::env::temp_dir().join(format!("cn-pool-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for p in ["bg/01-a", "bg/02-b", "lt/03-lt-x", "lt/04-y"] {
            std::fs::create_dir_all(root.join(p)).unwrap();
            std::fs::write(root.join(p).join("patch.json"), "{}").unwrap();
        }
        // an earlier per-folder layout: 04-y is a key there, starred on DSK 2
        std::fs::write(root.join("lt").join(LAYOUT), r#"{"order": ["04-y", "03-lt-x"], "sections": {"scenes": [], "keys": ["04-y"]}, "stars": {"scene": [], "dsk2": ["04-y"]}}"#).unwrap();
        let groups = vec![
            Group { name: "Backgrounds".into(), folder: root.join("bg"), restart: None },
            Group { name: "Lower thirds".into(), folder: root.join("lt"), restart: Some(true) },
        ];
        let legacy = vec![("VIDEO".to_string(), root.join("lt"))];
        let pool = Pool::new(root.clone(), groups, false, &legacy).unwrap();
        let e = pool.entries();
        assert_eq!(e.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["bg/01-a", "bg/02-b", "lt/03-lt-x", "lt/04-y"]);
        assert_eq!(e[3].group, 1);
        assert!(!pool.restart(&e[0]), "not a key by name, no --restart-at-take");
        assert!(pool.restart(&e[3]), "its group restarts");
        let l = pool.layout();
        assert_eq!(l["version"], 3);
        assert_eq!(l["order"], json!(["lt/04-y", "lt/03-lt-x"]));
        // 04-y was a key by the old layout (not by name): on the key rows, off PVW, for every ME
        assert_eq!(l["vis"]["*"]["dsk1"]["lt/04-y"], true);
        assert_eq!(l["vis"]["*"]["pvw"]["lt/04-y"], false);
        assert_eq!(l["restart"]["lt/04-y"], true, "it restarted as a key");
        // VIDEO starred it alone on DSK 2: visible there, the others hidden
        assert_eq!(l["vis"]["VIDEO"]["dsk2"]["lt/04-y"], true);
        assert_eq!(l["vis"]["VIDEO"]["dsk2"]["lt/03-lt-x"], false);
        assert!(l["vis"]["VIDEO"].get("dsk1").is_none(), "no stars on DSK 1: by role");
        // the page sets restart for one patch; saved as <root>/layout.json, version 2
        let mut l2 = l.clone();
        l2["restart"] = json!({"bg/01-a": true});
        l2["cap"] = json!({"bg/02-b": {"fps": 2, "blend": true}, "bg/01-a": {"fps": 0}});
        pool.set_layout(&l2).unwrap();
        assert!(pool.restart(&e[0]));
        assert_eq!(pool.cap("bg/02-b"), Cap { fps: 2.0, blend: true });
        assert_eq!(pool.cap("bg/01-a"), Cap::default(), "fps 0: not capped");
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(root.join(LAYOUT)).unwrap()).unwrap();
        assert_eq!(saved["version"], 3);
        assert_eq!(saved["restart"]["bg/01-a"], true);
        assert!(clean_layout(&json!({"order": [1]})).is_none());
        let v = clean_layout(&json!({"order": [], "vis": {"A": {"pvw": {"x": true}, "evil": {"y": true}}}, "cap": {"x": {"fps": 2}}})).unwrap();
        assert_eq!(v["vis"]["A"], json!({"pvw": {"x": true}}));
        assert_eq!(v["cap"]["x"]["blend"], true, "crossfade by default");
        let v = clean_layout(&json!({"order": [], "scale": {"x": {"div": 4, "dither": true}, "y": {"div": 3}}})).unwrap();
        assert_eq!(v["scale"], json!({"x": {"div": 4, "dither": true}}), "half or quarter only");
        assert_eq!(scales_of(&v)["x"], Scale { div: 4, dither: true });
        // read again: version 3 as saved
        let pool2 = Pool::new(root.clone(), vec![Group { name: "Backgrounds".into(), folder: root.join("bg"), restart: None }], false, &[]).unwrap();
        assert_eq!(pool2.layout()["vis"]["VIDEO"]["dsk2"]["lt/04-y"], true);
        let _ = std::fs::remove_dir_all(&root);
    }
}
