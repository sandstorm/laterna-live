//! A show as a folder (the `Store` and `ConfigStore` adapters of laterna-core): `show.json` read, checked and saved
//! (`ShowJson`), the scenes found in the group folders (`scan`), the show's state kept in `<show>/state.json`. The
//! only place that knows these file names, the older `layout.json` versions and how a file is written so that no
//! reader ever sees half of it.
//!
//! The state: `state.json`; a show without one reads `layout.json` (version 3 as it is; version 2 and the
//! per-folder layout.json files of shows from before the groups converted, `upgrade`). layout.json is never
//! deleted or written again. A file that is no JSON object is kept beside it as `<name>.broken`.
//!
//! Saving: `FolderStore::save` hands the state to the store's own thread and returns. The thread writes half a
//! second after the last change (at most two seconds after the first one not yet written), atomically; `flush`
//! (and dropping the store) writes what is left.

mod show_file;

pub use show_file::ShowJson;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender, SyncSender};
use std::time::{Duration, Instant};

use laterna_core::catalog::{key_by_name, Scene};
use laterna_core::show_config::{Group, MAX_KEYS};
use laterna_core::show_state::ShowState;
use laterna_core::store::Store;
use serde_json::{json, Map, Value};

/// The show's state.
pub const STATE: &str = "state.json";
/// Its name before (read when there is no state.json, never written).
pub const LAYOUT: &str = "layout.json";

/// Quiet this long after a change: written.
const QUIET: Duration = Duration::from_millis(500);
/// Changes that never stop for that long: written after this.
const AT_MOST: Duration = Duration::from_secs(2);

/// Writes a JSON file in one step (a new file beside it, then renamed over it): whoever reads it, also after a
/// crash in the middle, finds the old or the new one, never a half. A link stays a link: the file it names is
/// replaced. The file keeps its permissions (a new one: readable by all).
pub fn write_json(file: &Path, v: &Value) -> Result<(), String> {
    use std::io::Write;
    let file = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    let err = |e: std::io::Error| format!("{}: {}", file.display(), e);
    let text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())? + "\n";
    let dir = file.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut tmp = tempfile::Builder::new().prefix(".laterna-").suffix(".tmp").tempfile_in(dir).map_err(err)?;
    tmp.write_all(text.as_bytes()).map_err(err)?;
    let perms = std::fs::metadata(&file).map(|m| m.permissions()).ok();
    #[cfg(unix)]
    let perms = perms.or_else(|| Some(std::os::unix::fs::PermissionsExt::from_mode(0o644)));
    if let Some(p) = perms {
        tmp.as_file().set_permissions(p).map_err(err)?;
    }
    tmp.persist(&file).map_err(|e| err(e.error))?;
    Ok(())
}

/// The scenes of the groups: each group's subfolders that `source_file` finds a file in (the caller decides
/// what counts, e.g. patch.json, image.glsl, *.fs), sorted by name, the groups in order. An id is the folder relative to `root`.
pub fn scan(root: &Path, groups: &[Group], source_file: impl Fn(&Path) -> Option<PathBuf>) -> Result<Vec<Scene>, String> {
    let mut out = vec![];
    for (g, group) in groups.iter().enumerate() {
        let dir = std::fs::read_dir(&group.folder).map_err(|e| format!("{}: {}", group.folder.display(), e))?;
        let mut v: Vec<Scene> = dir
            .flatten()
            .map(|d| d.path())
            .filter_map(|p| {
                let file = source_file(&p)?;
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                Some(Scene { id: rel_id(root, &p), name, group: g, file })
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

enum Msg {
    Save(Box<ShowState>),
    Flush(SyncSender<()>),
}

/// The state of the show in `root` (see the module's comment).
pub struct FolderStore {
    root: PathBuf,
    /// (ME name, its folder) of shows from before the groups, whose layout.json files are merged
    legacy: Vec<(String, PathBuf)>,
    /// the scenes, for converting a version 2 layout
    scenes: Vec<Scene>,
    /// None once dropped: the thread then writes what is left and ends
    tx: Option<Sender<Msg>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl FolderStore {
    pub fn open(root: PathBuf, legacy: Vec<(String, PathBuf)>, scenes: Vec<Scene>) -> FolderStore {
        let (tx, rx) = channel::<Msg>();
        let file = root.join(STATE);
        let thread = std::thread::Builder::new()
            .name("state".into())
            .spawn(move || {
                let mut pending: Option<(Box<ShowState>, Instant, Instant)> = None;
                let mut written: Option<Box<ShowState>> = None;
                let mut write = |p: &mut Option<(Box<ShowState>, Instant, Instant)>| {
                    if let Some((s, _, _)) = p.take() {
                        if written.as_ref() != Some(&s) {
                            if let Err(e) = write_json(&file, &s.to_json()) {
                                log::warn!("{}", e);
                            }
                            written = Some(s);
                        }
                    }
                };
                loop {
                    let msg = match &pending {
                        None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
                        Some((_, first, last)) => rx.recv_timeout((*last + QUIET).min(*first + AT_MOST).saturating_duration_since(Instant::now())),
                    };
                    match msg {
                        Ok(Msg::Save(s)) => {
                            let now = Instant::now();
                            let first = pending.as_ref().map_or(now, |p| p.1);
                            pending = Some((s, first, now));
                        }
                        Ok(Msg::Flush(done)) => {
                            write(&mut pending);
                            let _ = done.send(());
                        }
                        Err(RecvTimeoutError::Timeout) => write(&mut pending),
                        Err(RecvTimeoutError::Disconnected) => {
                            write(&mut pending);
                            return;
                        }
                    }
                }
            })
            .expect("the state's thread");
        FolderStore { root, legacy, scenes, tx: Some(tx), thread: Some(thread) }
    }

    fn send(&self, m: Msg) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(m);
        }
    }
}

impl Store for FolderStore {
    fn load(&self) -> Result<ShowState, String> {
        Ok(load(&self.root, &self.legacy, &self.scenes))
    }

    fn save(&self, state: &ShowState) {
        self.send(Msg::Save(Box::new(state.clone())));
    }

    fn flush(&self) {
        let (done, wait) = std::sync::mpsc::sync_channel(1);
        self.send(Msg::Flush(done));
        let _ = wait.recv();
    }
}

impl Drop for FolderStore {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// A file's JSON object (None: no file, or no JSON object: then kept as <file>.broken, since the next save would
/// overwrite it).
fn read_object(file: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(file).ok()?;
    match serde_json::from_str::<Value>(&text) {
        Ok(v) if v.is_object() => Some(v),
        _ => {
            keep_broken(file);
            None
        }
    }
}

fn keep_broken(file: &Path) {
    let mut to = file.to_path_buf().into_os_string();
    to.push(".broken");
    match std::fs::copy(file, &to) {
        Ok(_) => log::warn!("{}: not readable, starting without it; kept as {}", file.display(), Path::new(&to).display()),
        Err(e) => log::warn!("{}: not readable, starting without it ({})", file.display(), e),
    }
}

/// state.json, else layout.json (version 3, or 2 converted), else the per-folder layout.json files of `legacy`.
fn load(root: &Path, legacy: &[(String, PathBuf)], scenes: &[Scene]) -> ShowState {
    let file = root.join(STATE);
    if let Some(v) = read_object(&file) {
        match ShowState::from_json(&v) {
            Ok(s) => return s,
            Err(e) => {
                log::warn!("{}: {}", file.display(), e);
                keep_broken(&file);
            }
        }
    }
    let layout = read_object(&root.join(LAYOUT)).filter(|v| v["version"] == 2 || v["version"] == 3).unwrap_or_else(|| merge_legacy(root, legacy));
    if layout["version"] == 3 {
        return ShowState::from_json(&layout).unwrap_or_else(|e| {
            log::warn!("{}: {}", root.join(LAYOUT).display(), e);
            ShowState::default()
        });
    }
    upgrade(&layout, scenes)
}

fn strings(v: &Value) -> Option<Vec<String>> {
    v.as_array()?.iter().map(|x| x.as_str().map(String::from)).collect()
}

/// A version 2 layout (or the per-folder ones merged into that shape) as a state, for these scenes: roles that
/// differ from the name become "*" visibility (and restart, which followed the role), an ME's stars the
/// visibility of its rows (a row without stars showed all of its section).
fn upgrade(l: &Value, scenes: &[Scene]) -> ShowState {
    let has = |k: &str, id: &str| l[k].as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some(id)));
    let key = |e: &Scene| if has("keys", &e.id) { true } else if has("scenes", &e.id) { false } else { key_by_name(&e.name) };
    let rows: Vec<String> = ["pvw", "pgm"].iter().map(|r| r.to_string()).chain((1..=MAX_KEYS).map(|k| format!("key{}", k))).collect();
    let on_row = |row: &str, k: bool| if row.starts_with("key") { k } else { !k };
    let mut restart = l["restart"].as_object().cloned().unwrap_or_default();
    let mut all = Map::new();
    for e in scenes.iter().filter(|e| key(e) != key_by_name(&e.name)) {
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
            let star = match row.strip_prefix("key") { Some(n) => format!("dsk{}", n), None => "scene".into() }; // version 2 named key rows dskN
            let starred = strings(&st[star.as_str()]).unwrap_or_default();
            if starred.is_empty() {
                continue;
            }
            // starred: visible; the rest of that section hidden; the other section stays hidden by its role
            let r: Map<String, Value> = scenes.iter().map(|e| (e.id.clone(), json!(starred.contains(&e.id)))).collect();
            m.insert(row.clone(), Value::Object(r));
        }
        vis.insert(me.clone(), Value::Object(m));
    }
    let order = strings(&l["order"]).unwrap_or_default();
    ShowState::from_json(&json!({"order": order, "restart": restart, "cap": l["cap"].as_object().cloned().unwrap_or_default(), "vis": vis})).unwrap_or_default()
}

/// The layout.json files of `legacy` (ME name and its folder; with one folder that folder is the root) in the shape
/// of version 2.
fn merge_legacy(root: &Path, legacy: &[(String, PathBuf)]) -> Value {
    let (mut order, mut keys, mut backgrounds) = (vec![], vec![], vec![]);
    let mut stars = Map::new();
    let mut seen: Vec<&PathBuf> = vec![];
    for (_, folder) in legacy {
        if seen.contains(&folder) {
            continue;
        }
        seen.push(folder);
        let Some(l) = read_object(&folder.join(LAYOUT)) else { continue };
        let id = |n: &str| rel_id(root, &folder.join(n));
        let ids = |v: &Value| strings(v).unwrap_or_default().iter().map(|n| id(n)).collect::<Vec<_>>();
        order.extend(ids(&l["order"]));
        let mut st = Map::new();
        if l.get("sections").is_some() || l.get("stars").is_some() {
            keys.extend(ids(&l["sections"]["keys"]));
            backgrounds.extend(ids(&l["sections"]["scenes"]));
            for (k, list) in l["stars"].as_object().into_iter().flatten() {
                st.insert(k.clone(), json!(ids(list)));
            }
        } else {
            // {order, scene, key}: "scene" starred backgrounds, "key" a scene for every key row
            let (bg, ky) = (ids(&l["scene"]), ids(&l["key"]));
            keys.extend(ky.iter().filter(|n| !bg.contains(n)).cloned());
            backgrounds.extend(bg.clone());
            st.insert("scene".into(), json!(bg));
            st.insert("dsk1".into(), json!(ky));
            st.insert("dsk2".into(), json!(ky));
        }
        for (me, _) in legacy.iter().filter(|(_, f)| f == folder) {
            stars.insert(me.clone(), Value::Object(st.clone()));
        }
    }
    json!({"version": 2, "order": order, "keys": keys, "scenes": backgrounds, "restart": {}, "stars": stars})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch_json(p: &Path) -> Option<PathBuf> {
        Some(p.join("patch.json")).filter(|f| f.is_file())
    }

    fn show(dirs: &[&str]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for p in dirs {
            std::fs::create_dir_all(root.path().join(p)).unwrap();
            std::fs::write(root.path().join(p).join("patch.json"), "{}").unwrap();
        }
        root
    }

    fn read(f: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
    }

    #[test]
    fn scenes_by_group_and_name() {
        let root = show(&["bg/02-b", "bg/01-a", "lt/03-lt-x"]);
        std::fs::create_dir_all(root.path().join("bg/empty")).unwrap();
        let groups = [Group { name: "bg".into(), folder: root.path().join("bg"), restart: None }, Group { name: "lt".into(), folder: root.path().join("lt"), restart: None }];
        let s = scan(root.path(), &groups, patch_json).unwrap();
        assert_eq!(s.iter().map(|e| (e.id.as_str(), e.group)).collect::<Vec<_>>(), [("bg/01-a", 0), ("bg/02-b", 0), ("lt/03-lt-x", 1)]);
        assert!(scan(root.path(), &[Group { name: "x".into(), folder: root.path().join("nope"), restart: None }], patch_json).is_err());
    }

    /// The per-folder layout.json files of a show from before the groups: converted; written as state.json, read
    /// again from there; layout.json stays.
    #[test]
    fn earliest_layouts_converted() {
        let root = show(&["bg/01-a", "bg/02-b", "lt/03-lt-x", "lt/04-y"]);
        let r = root.path().to_path_buf();
        // an earlier per-folder layout: 04-y is a key there, starred on key 2
        let old = r#"{"order": ["04-y", "03-lt-x"], "sections": {"scenes": [], "keys": ["04-y"]}, "stars": {"scene": [], "dsk2": ["04-y"]}}"#;
        std::fs::write(r.join("lt").join(LAYOUT), old).unwrap();
        let groups = [Group { name: "bg".into(), folder: r.join("bg"), restart: None }, Group { name: "lt".into(), folder: r.join("lt"), restart: Some(true) }];
        let scenes = scan(&r, &groups, patch_json).unwrap();
        let store = FolderStore::open(r.clone(), vec![("VIDEO".to_string(), r.join("lt"))], scenes.clone());
        let s = store.load().unwrap();
        let l = s.to_json();
        assert_eq!(l["order"], json!(["lt/04-y", "lt/03-lt-x"]));
        // 04-y was a key by the old layout (not by name): on the key rows, off PVW, for every ME
        assert_eq!(l["vis"]["*"]["key1"]["lt/04-y"], true);
        assert_eq!(l["vis"]["*"]["pvw"]["lt/04-y"], false);
        assert_eq!(l["restart"]["lt/04-y"], true, "it restarted as a key");
        // VIDEO starred it alone on key 2: visible there, the others hidden
        assert_eq!(l["vis"]["VIDEO"]["key2"]["lt/04-y"], true);
        assert_eq!(l["vis"]["VIDEO"]["key2"]["lt/03-lt-x"], false);
        assert!(l["vis"]["VIDEO"].get("key1").is_none(), "no stars on key 1: by role");
        store.save(&s);
        store.flush();
        assert_eq!(read(&r.join(STATE))["version"], 3);
        let again = FolderStore::open(r.clone(), vec![], scenes).load().unwrap();
        assert_eq!(again, s, "read from state.json");
        assert_eq!(std::fs::read_to_string(r.join("lt").join(LAYOUT)).unwrap(), old, "never touched");
    }

    /// Version 2 (roles "keys" / "scenes", stars per ME) and version 3 of <show>/layout.json; state.json wins.
    #[test]
    fn layout_json_versions() {
        let root = show(&["g/a", "g/lt-b"]);
        let r = root.path().to_path_buf();
        let scenes = scan(&r, &[Group { name: "g".into(), folder: r.join("g"), restart: None }], patch_json).unwrap();
        let load = || FolderStore::open(r.clone(), vec![], scenes.clone()).load().unwrap();
        std::fs::write(r.join(LAYOUT), r#"{"version": 2, "order": ["g/lt-b"], "keys": ["g/a"], "scenes": [], "restart": {}, "stars": {"LED": {"scene": ["g/lt-b"]}}}"#).unwrap();
        let s = load();
        assert_eq!((s.order.clone(), s.restart["g/a"], s.vis["*"]["key1"]["g/a"]), (vec!["g/lt-b".to_string()], true, true));
        assert_eq!((s.vis["LED"]["pvw"]["g/lt-b"], s.vis["LED"]["pvw"]["g/a"]), (true, false));
        std::fs::write(r.join(LAYOUT), r#"{"version": 3, "order": ["g/a"], "params": {"g/a": {"x": 1}}, "brightness": {"LED": 0.5}}"#).unwrap();
        let s = load();
        assert_eq!((s.order.clone(), s.values("g/a")["x"].clone(), s.brightness("LED")), (vec!["g/a".to_string()], json!(1), 0.5));
        std::fs::write(r.join(STATE), r#"{"version": 3, "order": ["g/lt-b"]}"#).unwrap();
        assert_eq!(load().order, ["g/lt-b"]);
        std::fs::write(r.join(LAYOUT), r#"{"version": 1}"#).unwrap();
        std::fs::remove_file(r.join(STATE)).unwrap();
        let s = load();
        assert!(s.order.is_empty() && s.restart.is_empty() && s.vis["*"].is_empty(), "an unknown version: none");
    }

    /// A state.json cut in half is kept aside; the show starts from layout.json, else empty.
    #[test]
    fn broken_file_kept() {
        let root = show(&["g/a"]);
        let r = root.path().to_path_buf();
        std::fs::write(r.join(STATE), r#"{"version": 3, "ord"#).unwrap();
        std::fs::write(r.join(LAYOUT), r#"{"version": 3, "order": ["g/a"]}"#).unwrap();
        assert_eq!(FolderStore::open(r.clone(), vec![], vec![]).load().unwrap().order, ["g/a"]);
        assert_eq!(std::fs::read_to_string(r.join("state.json.broken")).unwrap(), r#"{"version": 3, "ord"#);
        std::fs::write(r.join(STATE), r#"{"restart": {"g/a": 7}}"#).unwrap();
        FolderStore::open(r.clone(), vec![], vec![]).load().unwrap();
        assert!(std::fs::read_to_string(r.join("state.json.broken")).unwrap().contains("7"), "JSON, but not a state");
    }

    /// Saves from several threads: written once things are quiet, whole at any time, the last one; no temporary file
    /// stays. Dropping the store writes what is left.
    #[test]
    fn saved_whole_and_later() {
        let root = show(&["g/a"]);
        let r = root.path().to_path_buf();
        let file = r.join(STATE);
        let store = FolderStore::open(r.clone(), vec![], vec![]);
        let state = |o: String| ShowState { order: vec![o], ..Default::default() };
        store.save(&state("first".into()));
        assert!(!file.exists(), "not at once");
        std::thread::sleep(QUIET + Duration::from_millis(300));
        assert_eq!(read(&file)["order"], json!(["first"]), "once quiet");
        std::thread::scope(|s| {
            for t in 0..4 {
                let (store, file) = (&store, &file);
                s.spawn(move || {
                    for k in 0..50 {
                        store.save(&state(format!("{}-{}", t, k)));
                        read(file);
                    }
                });
            }
        });
        store.save(&state("last".into()));
        store.flush();
        assert_eq!(read(&file)["order"], json!(["last"]));
        store.save(&state("at the end".into()));
        drop(store);
        assert_eq!(read(&file)["order"], json!(["at the end"]));
        let left: Vec<_> = std::fs::read_dir(&r).unwrap().flatten().map(|d| d.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".tmp")).collect();
        assert!(left.is_empty(), "{:?}", left);
    }

    /// Changes that never pause are written all the same.
    #[test]
    fn written_while_changing() {
        let root = show(&[]);
        let file = root.path().join(STATE);
        let store = FolderStore::open(root.path().to_path_buf(), vec![], vec![]);
        let t = Instant::now();
        while !file.exists() && t.elapsed() < AT_MOST * 2 {
            store.save(&ShowState { sel: Some(format!("{:?}", t.elapsed())), ..Default::default() });
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(file.exists());
    }

    #[cfg(unix)]
    #[test]
    fn links_and_permissions_stay() {
        use std::os::unix::fs::PermissionsExt;
        let root = show(&[]);
        let r = root.path();
        std::fs::write(r.join("real.json"), "{}").unwrap();
        std::fs::set_permissions(r.join("real.json"), std::fs::Permissions::from_mode(0o640)).unwrap();
        std::os::unix::fs::symlink(r.join("real.json"), r.join("link.json")).unwrap();
        write_json(&r.join("link.json"), &json!({"a": 1})).unwrap();
        assert!(r.join("link.json").symlink_metadata().unwrap().file_type().is_symlink());
        assert_eq!(read(&r.join("real.json")), json!({"a": 1}));
        assert_eq!(std::fs::metadata(r.join("real.json")).unwrap().permissions().mode() & 0o777, 0o640);
        write_json(&r.join("new.json"), &json!({})).unwrap();
        assert_eq!(std::fs::metadata(r.join("new.json")).unwrap().permissions().mode() & 0o777, 0o644);
    }
}
