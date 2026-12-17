//! The MEs set up from the Outputs page: added, removed, renamed, another size, other keys. They go into show.json and
//! the switcher starts again with them (frame buffers, threads and the controller all hang on the MEs). If it does not
//! start with the new ones, it goes back to the old show.json.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{json, Map, Value};

use super::route::Sink;

const MAX_MES: usize = 8;
const SIZES: std::ops::RangeInclusive<u64> = 16..=8192;
const MAX_NAME: usize = 24;

/// Set when `run` ended to start again (main.rs then calls `start_again`).
static AGAIN: AtomicBool = AtomicBool::new(false);
/// The MEs run: an error from here on is not one of their setup.
static STARTED: AtomicBool = AtomicBool::new(false);
/// In the environment of a switcher that was started again: a failed start takes back show.json.
const TRIAL: &str = "LATERNA_TRIAL_START";
/// ... and what the one after that says.
const NOTE: &str = "LATERNA_START_NOTE";

/// show.json with these MEs ([{"was": its name now or null, "name", "width", "height", "keys", "fps"}]; null: not
/// set), and the renamed ones (old, new). What else an ME has stays; the outputs follow a new name, those of a removed
/// ME go.
pub fn edit(show: &Value, mes: &Value) -> Result<(Value, Vec<(String, String)>), String> {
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

/// A show.json that would not start, as far as it can be told before: what show.rs refuses, and a DeckLink output
/// that sends another size than its ME has.
pub fn check(dir: &Path, v: &Value) -> Result<(), String> {
    let show = super::show::parse(dir, v)?;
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
                return Err(format!("{} is {}x{}, but its output {} sends {}x{}: switch that output off or remove it first", me.name, w, h, super::route::describe(r), columns, lines));
            }
        }
    }
    Ok(())
}

fn before(file: &Path) -> PathBuf {
    file.with_extension("json.before")
}

/// Writes these MEs into show.json (the one before is kept as show.json.before); the renamed ones.
pub fn save(file: &Path, mes: &Value) -> Result<Vec<(String, String)>, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {}", file.display(), e))?;
    let show: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {}", file.display(), e))?;
    let (v, renamed) = edit(&show, mes)?;
    check(file.parent().unwrap_or(Path::new(".")), &v)?;
    std::fs::write(before(file), text).map_err(|e| format!("{}: {}", before(file).display(), e))?;
    super::pool::write_json(file, &v)?;
    Ok(renamed)
}

/// `run` ends now, to start again.
pub fn again() {
    AGAIN.store(true, Ordering::Relaxed);
}

/// The MEs run.
pub fn started() {
    STARTED.store(true, Ordering::Relaxed);
}

/// What the start before this one left to say.
pub fn note() -> Option<String> {
    std::env::var(NOTE).ok()
}

/// This process becomes a new switcher with the same arguments (and the same terminal). Returns only if that fails.
fn start(env: (&str, &str), without: &str) -> String {
    use std::os::unix::process::CommandExt;
    match std::env::current_exe() {
        Ok(exe) => format!("could not start again: {}", std::process::Command::new(exe).args(std::env::args_os().skip(1)).env(env.0, env.1).env_remove(without).exec()),
        Err(e) => format!("could not start again: {}", e),
    }
}

/// When quitting hangs: start again all the same, if that was the point of it.
pub fn start_again_if_asked() {
    if AGAIN.load(Ordering::Relaxed) {
        eprintln!("{}", start((TRIAL, "1"), NOTE));
    }
}

/// After `run`: starts again if it was asked to. If this start was with new MEs and they did not come up: the old
/// show.json again, and a start with that.
pub fn after(r: Result<(), String>, show_file: Option<&Path>) -> Result<(), String> {
    match r {
        Ok(()) if AGAIN.load(Ordering::Relaxed) => Err(start((TRIAL, "1"), NOTE)),
        Err(e) if !STARTED.load(Ordering::Relaxed) && std::env::var_os(TRIAL).is_some() => {
            let Some(file) = show_file.filter(|f| before(f).is_file()) else { return Err(e) };
            std::fs::rename(before(file), file).map_err(|x| format!("{} (and the old show.json did not come back: {})", e, x))?;
            let note = format!("the new MEs did not start ({}); the MEs are as before", e);
            eprintln!("{}", note);
            Err(start((NOTE, &note), TRIAL))
        }
        r => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show() -> Value {
        json!({"clock": "STAGE", "groups": [{"folder": "g"}], "mes": [
            {"name": "STAGE", "width": 1920, "height": 1080, "keys": 2, "window": {"display": 1, "fullscreen": true}}, {"name": "LED", "width": 768, "height": 256}],
            "outputs": [{"window": true, "me": "STAGE"}, {"decklink": "2:1080p50:fill", "me": "STAGE"}, {"syphon": "wall", "me": "LED"}]})
    }

    #[test]
    fn added_renamed_removed() {
        let stage = json!({"was": "STAGE", "name": " MAIN ", "width": 1920, "height": 1080, "keys": 4, "fps": null});
        let (v, renamed) = edit(&show(), &json!([stage, {"was": null, "name": "WALL", "width": 512, "height": 512, "keys": 0, "fps": 25}])).unwrap();
        assert_eq!(v["mes"][0], json!({"name": "MAIN", "width": 1920, "height": 1080, "keys": 4, "window": {"display": 1, "fullscreen": true}}), "what else it has stays");
        assert_eq!(v["mes"][1], json!({"name": "WALL", "width": 512, "height": 512, "keys": 0, "fps": 25}));
        assert_eq!(v["outputs"], json!([{"window": true, "me": "MAIN"}, {"decklink": "2:1080p50:fill", "me": "MAIN"}]), "LED's went with it");
        assert_eq!((v["clock"].as_str(), renamed), (Some("MAIN"), vec![("STAGE".to_string(), "MAIN".to_string())]));
        check(Path::new("/x"), &v).unwrap();
        let (v, _) = edit(&show(), &json!([{"was": "LED", "name": "LED", "width": 768, "height": 256}])).unwrap();
        assert!(v.get("clock").is_none(), "its ME is gone");
    }

    #[test]
    fn refused() {
        let me = |name: &str, w: i64| json!({"name": name, "width": w, "height": 100});
        for (mes, why) in [(json!([]), "at least one"), (json!([me("A", 100), me("A ", 100)]), "two MEs"), (json!([me(" ", 100)]), "name"), (json!([me("A", 9)]), "width"), (json!([{"was": "X", "name": "X", "width": 100, "height": 100}]), "no ME X")] {
            assert!(edit(&show(), &mes).unwrap_err().contains(why), "{}", mes);
        }
        assert!(edit(&json!({"mes": [{"name": "A", "folder": "a"}]}), &json!([me("A", 100)])).unwrap_err().contains("older"));
        // the card sends 1920x1080
        let (v, _) = edit(&show(), &json!([{"was": "STAGE", "name": "STAGE", "width": 1280, "height": 720}])).unwrap();
        assert!(check(Path::new("/x"), &v).unwrap_err().contains("sends 1920x1080"));
        let (v, _) = edit(&show(), &json!([{"was": "LED", "name": "LED", "width": 768, "height": 256, "keys": 99}])).unwrap();
        assert!(check(Path::new("/x"), &v).unwrap_err().contains("at most"));
    }
}
