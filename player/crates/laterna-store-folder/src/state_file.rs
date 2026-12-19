//! `<show>/state.json` read: the state as it was kept, else the defaults. A file that cannot be read as a state is
//! kept beside it as `<name>.broken` (the next save would overwrite it). A `layout.json` (the state's name before) is
//! not read: the show starts empty and the log says so.

use std::path::Path;

use laterna_core::show::state::ShowState;
use serde_json::Value;

/// The show's state.
pub(crate) const STATE: &str = "state.json";
/// Its name before (not read any more).
const LAYOUT: &str = "layout.json";

/// state.json in `root`, else the defaults.
pub(crate) fn load(root: &Path) -> ShowState {
    let file = root.join(STATE);
    if let Some(json) = read_object(&file) {
        match ShowState::from_json(&json) {
            Ok(state) => return state,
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

/// A file's JSON object. None: no file, or no JSON object (then kept as <file>.broken).
fn read_object(file: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(file).ok()?;
    match serde_json::from_str::<Value>(&text) {
        Ok(json) if json.is_object() => Some(json),
        _ => {
            keep_broken(file);
            None
        }
    }
}

fn keep_broken(file: &Path) {
    let mut copy = file.to_path_buf().into_os_string();
    copy.push(".broken");
    match std::fs::copy(file, &copy) {
        Ok(_) => log::warn!("{}: not readable, starting without it; kept as {}", file.display(), Path::new(&copy).display()),
        Err(e) => log::warn!("{}: not readable, starting without it ({})", file.display(), e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::api::command::SceneId;
    use laterna_core::show::state::Role;
    use serde_json::json;

    fn read(f: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
    }

    /// A show with only a layout.json (the state's name before, any version, also one per group folder) starts
    /// with an empty state and says so once; the file stays. state.json is read.
    #[test]
    fn layout_json_is_not_read() {
        laterna_core::testing::capture_log();
        let root = tempfile::tempdir().unwrap();
        let r = root.path().to_path_buf();
        std::fs::create_dir_all(r.join("g")).unwrap();
        let layout = r#"{"version": 3, "order": ["g/a"], "params": {"g/a": {"x": 1}}}"#;
        std::fs::write(r.join(LAYOUT), layout).unwrap();
        std::fs::write(r.join("g").join(LAYOUT), r#"{"order": ["lt-b"], "key": ["lt-b"]}"#).unwrap();
        assert_eq!(load(&r), ShowState::default());
        let said = laterna_core::testing::log_lines();
        assert_eq!(said.matches(&format!("{}: not read", r.join(LAYOUT).display())).count(), 1, "{}", said);
        assert_eq!(std::fs::read_to_string(r.join(LAYOUT)).unwrap(), layout, "never touched");
        std::fs::write(r.join(STATE), r#"{"version": 4, "arrangement": {"order": ["g/lt-b"]}, "scenes": {"g/lt-b": {"role": "key"}}}"#).unwrap();
        let s = load(&r);
        assert_eq!((s.arrangement().order.clone(), s.look("g/lt-b").role, s.look("g/a").role), (vec![SceneId::from("g/lt-b")], Role::Key, Role::Background));
    }

    /// A state.json cut in half, or of another version, is kept aside; the show starts empty.
    #[test]
    fn broken_file_kept() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path().to_path_buf();
        std::fs::write(r.join(STATE), r#"{"version": 3, "ord"#).unwrap();
        assert_eq!(load(&r), ShowState::default());
        assert_eq!(std::fs::read_to_string(r.join("state.json.broken")).unwrap(), r#"{"version": 3, "ord"#);
        std::fs::write(r.join(STATE), r#"{"version": 4, "scenes": {"g/a": {"autoRestart": 7}}}"#).unwrap();
        load(&r);
        assert!(std::fs::read_to_string(r.join("state.json.broken")).unwrap().contains("7"), "JSON, but not a state");
        std::fs::write(r.join(STATE), r#"{"version": 3, "order": ["g/a"]}"#).unwrap();
        assert_eq!(load(&r), ShowState::default());
        assert!(std::fs::read_to_string(r.join("state.json.broken")).unwrap().contains("\"version\": 3"), "another version");
    }

    /// The shows in the repository load with every key of their state.json understood (a key the state does not
    /// know is dropped on the next save).
    #[test]
    fn tracked_states_load_whole() {
        // (a number is written as a float: 1.0 for 1; the brightness is an f32)
        fn floats(v: &Value) -> Value {
            match v {
                Value::Number(n) => json!(n.as_f64().map(|n| n as f32)),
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
            for k in ["arrangement", "scenes", "controls", "onAir"] {
                assert_eq!(floats(&back[k]), floats(&v[k]), "{}: {} as read", show, k);
            }
        }
    }
}
