//! Starting again as another process: changes in Setup that need it (what laterna-core's `Drastic` names, but for the settings of one
//! ME; they are in show.json by then), or another show opened. Everything is
//! closed in order first. What does not start is taken back: the old show.json, or the show before. Other changes the
//! switcher makes in place.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use laterna_core::ports::ConfigStore;
use parking_lot::Mutex;

/// Set when `run` ended to start again (read by `after`).
static AGAIN: AtomicBool = AtomicBool::new(false);
/// The show runs: an error from here on is not one of the new setup.
static STARTED: AtomicBool = AtomicBool::new(false);
/// Another show was asked for.
static OPENING: Mutex<Option<Opening>> = Mutex::new(None);
/// The show's folder (`show`).
static RUNNING: Mutex<Option<PathBuf>> = Mutex::new(None);
/// In the environment of a switcher that was started again: what does not start is taken back.
const TRIAL: &str = "LATERNA_TRIAL_START";
/// ... what the one after that says,
const NOTE: &str = "LATERNA_START_NOTE";
/// ... the show's folder, instead of the one in the arguments,
const SHOW: &str = "LATERNA_SHOW";
/// ... and the show to go back to when that one does not start.
const SHOW_BEFORE: &str = "LATERNA_SHOW_BEFORE";
/// ... in a start after a crash: what the crashed one wrote about it (supervisor/).
const CRASH: &str = "LATERNA_CRASH";
/// In the environment of every switcher this one became: the command line's settings of the show (--fps, --fresh) were
/// for the first start, the ones in show.json count now.
const STARTED_AGAIN: &str = "LATERNA_STARTED_AGAIN";

/// Another show instead of the running one.
struct Opening {
    show: PathBuf,
    before: PathBuf,
}

/// The environment of the next start: what is set, what is not there any more.
pub type Changes = Vec<(&'static str, Option<OsString>)>;

/// `run` ends now, to start again.
pub fn again() {
    AGAIN.store(true, Ordering::Relaxed);
}

/// The show runs (a supervisor starts it again after a crash).
pub fn started() {
    STARTED.store(true, Ordering::Relaxed);
    if let Some(dir) = RUNNING.lock().as_deref() {
        crate::process::supervisor::show_runs(dir);
    }
}

/// What the switcher before this one wrote about its crash (the supervisor started this one again).
pub fn crash_before() -> Option<String> {
    std::env::var(CRASH).ok()
}

/// The start after a crash: the show that ran (`show`; None: the one in the arguments) with what was on air, as after an
/// Apply; `note` for the page, `report` for the log. A trial start that crashed is not tried again.
pub fn after_crash(show: Option<PathBuf>, note: String, report: Option<String>) -> Changes {
    let mut changes: Changes = vec![(STARTED_AGAIN, Some("1".into())), (TRIAL, None), (SHOW_BEFORE, None), (NOTE, Some(note.into())), (CRASH, report.map(Into::into))];
    changes.extend(show.map(|show| (SHOW, Some(show.into()))));
    changes
}

/// What the start before this one left to say.
pub fn note() -> Option<String> {
    std::env::var(NOTE).ok()
}

/// This process was started again by an earlier one (another show, a new setup, a way back).
pub fn started_again() -> bool {
    std::env::var_os(STARTED_AGAIN).is_some()
}

/// The show to run: the one opened in Setup, else `from_arguments`.
pub fn show(from_arguments: PathBuf) -> PathBuf {
    let dir = std::env::var_os(SHOW).map_or(from_arguments, PathBuf::from);
    *RUNNING.lock() = Some(std::path::absolute(&dir).unwrap_or_else(|_| dir.clone()));
    dir
}

/// The show in `show` instead of the one in `before` (both absolute): the main loop ends (`wants_another_show`).
pub fn open_show(show: &Path, before: &Path) {
    *OPENING.lock() = Some(Opening { show: show.into(), before: before.into() });
}

pub fn wants_another_show() -> bool {
    OPENING.lock().is_some()
}

/// The next start, as it was asked for: another show, or this one with other MEs.
fn next_start(opening: Option<&Opening>) -> Changes {
    let mut changes: Changes = vec![(TRIAL, Some("1".into())), (NOTE, None), (SHOW_BEFORE, opening.map(|o| o.before.clone().into()))];
    changes.extend(opening.map(|o| (SHOW, Some(o.show.clone().into()))));
    changes
}

/// Back to the show `before`, as the one opened instead did not start.
fn back_to(before: OsString, error: &str) -> (String, Changes) {
    let note = format!("the other show did not start ({}); this is the one from before", error);
    let changes = vec![(SHOW, Some(before)), (SHOW_BEFORE, None), (TRIAL, None), (NOTE, Some(note.clone().into()))];
    (note, changes)
}

/// This process becomes a new switcher with the same arguments (and the same terminal). Returns only if that fails.
fn start(changes: Changes) -> String {
    use std::os::unix::process::CommandExt;
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => return format!("could not start again: {}", e),
    };
    let mut command = std::process::Command::new(exe);
    command.args(std::env::args_os().skip(1));
    command.env(STARTED_AGAIN, "1").env_remove(CRASH);
    for (name, value) in changes {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    format!("could not start again: {}", command.exec())
}

/// When quitting hangs: start again all the same, if that was the point of it.
pub fn start_again_if_asked() {
    if AGAIN.load(Ordering::Relaxed) {
        eprintln!("{}", start(next_start(OPENING.lock().as_ref())));
    }
}

/// After `run`: starts again if it was asked to. If this start was with another show or a new setup and did not come up:
/// the show before or the old show.json, and a start with that.
pub fn after(r: Result<(), String>, config: Option<&dyn ConfigStore>) -> Result<(), String> {
    match r {
        Ok(()) if AGAIN.load(Ordering::Relaxed) => Err(start(next_start(OPENING.lock().as_ref()))),
        Err(e) if !STARTED.load(Ordering::Relaxed) && std::env::var_os(TRIAL).is_some() => {
            if let Some(before) = std::env::var_os(SHOW_BEFORE) {
                let (note, changes) = back_to(before, &e);
                eprintln!("{}", note);
                return Err(start(changes));
            }
            let Some(config) = config else { return Err(e) };
            if !config.take_back().map_err(|x| format!("{} (and the old show.json did not come back: {})", e, x))? {
                return Err(e);
            }
            let note = format!("the show did not start with the new setup ({}); it is as before", e);
            eprintln!("{}", note);
            Err(start(vec![(NOTE, Some(note.into())), (TRIAL, None)]))
        }
        r => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(changes: &Changes, name: &str) -> Option<Option<String>> {
        changes.iter().find(|(n, _)| *n == name).map(|(_, value)| value.as_ref().map(|v| v.to_string_lossy().into_owned()))
    }

    /// Another show is tried, with the way back; new MEs stay with the show there is, and forget an earlier way back.
    #[test]
    fn the_next_start() {
        let other = next_start(Some(&Opening { show: "/shows/b".into(), before: "/shows/a".into() }));
        assert_eq!((value(&other, SHOW), value(&other, SHOW_BEFORE)), (Some(Some("/shows/b".into())), Some(Some("/shows/a".into()))));
        assert_eq!((value(&other, TRIAL), value(&other, NOTE)), (Some(Some("1".into())), Some(None)));
        let mes = next_start(None);
        assert_eq!((value(&mes, SHOW), value(&mes, SHOW_BEFORE)), (None, Some(None)), "the folder stays as it is");
    }

    /// After a crash: the show that ran, with what was on air (no --fresh), and no trial again.
    #[test]
    fn after_a_crash() {
        let changes = after_crash(Some("/shows/b".into()), "Restarted after a crash at 21:14.".into(), Some("SIGSEGV".into()));
        assert_eq!((value(&changes, SHOW), value(&changes, STARTED_AGAIN)), (Some(Some("/shows/b".into())), Some(Some("1".into()))));
        assert_eq!((value(&changes, TRIAL), value(&changes, SHOW_BEFORE), value(&changes, CRASH)), (Some(None), Some(None), Some(Some("SIGSEGV".into()))));
        assert_eq!(value(&after_crash(None, "x".into(), None), SHOW), None, "the arguments' show");
    }

    /// The show before is no trial: if that does not start either, the program ends and says why.
    #[test]
    fn the_way_back() {
        let (note, changes) = back_to("/shows/a".into(), "no MEs");
        assert!(note.contains("no MEs"));
        assert_eq!((value(&changes, SHOW), value(&changes, TRIAL), value(&changes, SHOW_BEFORE)), (Some(Some("/shows/a".into())), Some(None), Some(None)));
    }
}
