//! The log: laterna's own lines to the terminal and to this run's file (laterna-base-log keeps the last ones for the
//! control page). The files: ~/Library/Logs/laterna/live.log (macOS), ~/.local/state/laterna/live.log (Linux); the
//! runs before it are live.1.log to live.5.log.

use std::fs::File;
use std::path::PathBuf;

/// Runs kept besides this one.
const KEPT: usize = 5;

fn folder() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    Some(if cfg!(target_os = "macos") { home.join("Library/Logs/laterna") } else { home.join(".local/state/laterna") })
}

/// The logger from now on; with `file`, also into this run's file (its path, if it can be written).
pub fn install(file: bool) -> Option<PathBuf> {
    let (file, path) = file.then(open).flatten().unzip();
    let _ = laterna_base_log::install(laterna_base_log::Settings { keep: 200, only: "laterna", stderr: true, file, ..Default::default() });
    path
}

/// This run's file, the runs before renamed.
fn open() -> Option<(File, PathBuf)> {
    let dir = folder()?;
    std::fs::create_dir_all(&dir).ok()?;
    let name = |k: usize| dir.join(if k == 0 { "live.log".into() } else { format!("live.{}.log", k) });
    for k in (0..KEPT).rev() {
        let _ = std::fs::rename(name(k), name(k + 1));
    }
    Some((File::create(name(0)).ok()?, name(0)))
}
