//! A show as a folder (the `Store` and `ConfigStore` adapters of laterna-core): `show.json` read, checked and saved
//! (`ShowJson`), the scenes found in the group folders (`scan`), the show's state kept in `<show>/state.json`. The
//! only place that knows these file names and how a file is written so that no reader ever sees half of it.
//!
//! The state: `state.json`, else the defaults. A file that is no JSON object is kept beside it as `<name>.broken`.
//! A `layout.json` (the state's name before) is not read: the show starts empty and the log says so.
//!
//! Saving: `FolderStore::save` hands the state to the store's own thread and returns. The thread writes half a
//! second after the last change (at most two seconds after the first one not yet written), atomically; `flush`
//! (and dropping the store) writes what is left.

mod show_file;

pub use show_file::ShowJson;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender, SyncSender};
use std::time::{Duration, Instant};

use laterna_core::show::catalog::Scene;
use laterna_core::show::config::Group;
use laterna_core::show::state::ShowState;
use laterna_core::ports::Store;
use serde_json::Value;

/// The show's state.
pub const STATE: &str = "state.json";
/// Its name before (not read any more).
const LAYOUT: &str = "layout.json";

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
    /// None once dropped: the thread then writes what is left and ends
    tx: Option<Sender<Msg>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl FolderStore {
    pub fn open(root: PathBuf) -> FolderStore {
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
        FolderStore { root, tx: Some(tx), thread: Some(thread) }
    }

    fn send(&self, m: Msg) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(m);
        }
    }
}

impl Store for FolderStore {
    fn load(&self) -> Result<ShowState, String> {
        Ok(load(&self.root))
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

/// state.json, else the defaults (and a word in the log about a layout.json, which is not read).
fn load(root: &Path) -> ShowState {
    let file = root.join(STATE);
    if let Some(v) = read_object(&file) {
        match ShowState::from_json(&v) {
            Ok(s) => return s,
            Err(e) => {
                log::warn!("{}: {}", file.display(), e);
                keep_broken(&file);
            }
        }
    } else if root.join(LAYOUT).is_file() {
        log::warn!("{}: not read (the old name of {}): starting with an empty state", root.join(LAYOUT).display(), STATE);
    }
    ShowState::default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::show::state::Role;
    use serde_json::json;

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

    /// A show with only a layout.json (the state's name before, any version, also one per group folder) starts
    /// with an empty state and says so once; the file stays. state.json is read.
    #[test]
    fn layout_json_is_not_read() {
        laterna_core::testing::capture_log();
        let root = show(&["g/a", "g/lt-b"]);
        let r = root.path().to_path_buf();
        let layout = r#"{"version": 3, "order": ["g/a"], "params": {"g/a": {"x": 1}}}"#;
        std::fs::write(r.join(LAYOUT), layout).unwrap();
        std::fs::write(r.join("g").join(LAYOUT), r#"{"order": ["lt-b"], "key": ["lt-b"]}"#).unwrap();
        let s = FolderStore::open(r.clone()).load().unwrap();
        assert_eq!(s, ShowState::default());
        let said = laterna_core::testing::log_lines();
        assert_eq!(said.matches(&format!("{}: not read", r.join(LAYOUT).display())).count(), 1, "{}", said);
        assert_eq!(std::fs::read_to_string(r.join(LAYOUT)).unwrap(), layout, "never touched");
        std::fs::write(r.join(STATE), r#"{"version": 3, "order": ["g/lt-b"], "roles": {"g/lt-b": "key"}}"#).unwrap();
        let s = FolderStore::open(r.clone()).load().unwrap();
        assert_eq!((s.order().to_vec(), s.role("g/lt-b"), s.role("g/a")), (vec!["g/lt-b".to_string()], Role::Key, Role::Background));
    }

    /// A state.json cut in half is kept aside; the show starts empty.
    #[test]
    fn broken_file_kept() {
        let root = show(&["g/a"]);
        let r = root.path().to_path_buf();
        std::fs::write(r.join(STATE), r#"{"version": 3, "ord"#).unwrap();
        assert_eq!(FolderStore::open(r.clone()).load().unwrap(), ShowState::default());
        assert_eq!(std::fs::read_to_string(r.join("state.json.broken")).unwrap(), r#"{"version": 3, "ord"#);
        std::fs::write(r.join(STATE), r#"{"restart": {"g/a": 7}}"#).unwrap();
        FolderStore::open(r.clone()).load().unwrap();
        assert!(std::fs::read_to_string(r.join("state.json.broken")).unwrap().contains("7"), "JSON, but not a state");
    }

    /// Saves from several threads: written once things are quiet, whole at any time, the last one; no temporary file
    /// stays. Dropping the store writes what is left.
    #[test]
    fn saved_whole_and_later() {
        let root = show(&["g/a"]);
        let r = root.path().to_path_buf();
        let file = r.join(STATE);
        let store = FolderStore::open(r.clone());
        let state = |o: String| ShowState::default().with_layout(laterna_core::show::state::Layout { order: vec![o], ..Default::default() });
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
        let store = FolderStore::open(root.path().to_path_buf());
        let t = Instant::now();
        while !file.exists() && t.elapsed() < AT_MOST * 2 {
            store.save(&ShowState::default().with_sel(Some(format!("{:?}", t.elapsed()))));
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

    /// The shows in the repository load with every key of their state.json understood (a key the state does not
    /// know is dropped on the next save).
    #[test]
    fn tracked_states_load_whole() {
        // (a number is written as a float: 1.0 for 1)
        fn floats(v: &Value) -> Value {
            match v {
                Value::Number(n) => json!(n.as_f64()),
                Value::Array(a) => a.iter().map(floats).collect(),
                Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), floats(v))).collect(),
                v => v.clone(),
            }
        }
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        for show in ["shows/bauchbinde", "shows/neoscon", "shows/neoscon-live", "tutorial/show"] {
            let v = read(&repo.join(show).join(STATE));
            let back = ShowState::from_json(&v).unwrap_or_else(|e| panic!("{}: {}", show, e)).to_json();
            for k in v.as_object().unwrap().keys() {
                assert!(back.get(k).is_some(), "{}: \"{}\" is not read", show, k);
            }
            assert_eq!(back["banks"], v["banks"], "{}", show);
            for k in ["params", "presets", "anims", "animsOff", "presetAnims"] {
                assert_eq!(floats(&back[k]), floats(&v[k]), "{}: {} as read", show, k);
            }
        }
    }
}
