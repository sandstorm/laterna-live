//! The MEs set up from the Outputs page: added, removed, renamed, another size, other keys. They go into show.json
//! (laterna_store_folder::show_file::save_mes) and
//! the switcher starts again with them (frame buffers, threads and the controller all hang on the MEs). If it does not
//! start with the new ones, it goes back to the old show.json.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Set when `run` ended to start again (main.rs then calls `start_again`).
static AGAIN: AtomicBool = AtomicBool::new(false);
/// The MEs run: an error from here on is not one of their setup.
static STARTED: AtomicBool = AtomicBool::new(false);
/// In the environment of a switcher that was started again: a failed start takes back show.json.
const TRIAL: &str = "LATERNA_TRIAL_START";
/// ... and what the one after that says.
const NOTE: &str = "LATERNA_START_NOTE";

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
            let Some(file) = show_file.filter(|f| laterna_store_folder::show_file::before(f).is_file()) else { return Err(e) };
            std::fs::rename(laterna_store_folder::show_file::before(file), file).map_err(|x| format!("{} (and the old show.json did not come back: {})", e, x))?;
            let note = format!("the new MEs did not start ({}); the MEs are as before", e);
            eprintln!("{}", note);
            Err(start((NOTE, &note), TRIAL))
        }
        r => r,
    }
}

