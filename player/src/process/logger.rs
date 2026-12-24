//! The log: laterna's own lines to the terminal, to this run's file and into a ring of the last ones for the control
//! page. The files: ~/Library/Logs/laterna/live.log (macOS), ~/.local/state/laterna/live.log (Linux); the runs before
//! it are live.1.log to live.5.log.

use std::collections::VecDeque;
use std::fmt::Arguments;
use std::fs::File;
use std::path::PathBuf;
use std::time::Instant;

use log::{Level, LevelFilter};
use parking_lot::Mutex;

/// Runs kept besides this one.
const KEPT: usize = 5;
/// Lines kept for `last`.
const KEEP: usize = 200;

static LAST: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

fn folder() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    Some(if cfg!(target_os = "macos") { home.join("Library/Logs/laterna") } else { home.join(".local/state/laterna") })
}

/// The logger from now on; with `file`, also into this run's file (its path, if it can be written).
pub fn install(file: bool) -> Option<PathBuf> {
    let (file, path) = file.then(open).flatten().unzip();
    let start = Instant::now();
    let mut dispatch = fern::Dispatch::new()
        .level(LevelFilter::Info)
        .filter(|m| m.target().starts_with("laterna"))
        .chain(fern::Dispatch::new().format(|out, text, r| out.finish(format_args!("{}", crate::process::terminal::line(r.level(), &text.to_string())))).chain(std::io::stderr()))
        .chain(fern::Output::call(|r| {
            let mut lines = LAST.lock();
            lines.push_back(readable(r.level(), r.args()));
            while lines.len() > KEEP {
                lines.pop_front();
            }
        }));
    if let Some(file) = file {
        let format = move |out: fern::FormatCallback, text: &Arguments, r: &log::Record| {
            out.finish(format_args!("{:9.3} {:5} {}: {}", start.elapsed().as_secs_f64(), r.level(), r.target(), text))
        };
        dispatch = dispatch.chain(fern::Dispatch::new().format(format).chain(file));
    }
    let _ = dispatch.apply();
    path
}

/// The newest `n` lines as a person reads them, the oldest first.
pub fn last(n: usize) -> Vec<String> {
    let lines = LAST.lock();
    lines.iter().skip(lines.len().saturating_sub(n)).cloned().collect()
}

/// The text, a warning or an error said so.
fn readable(level: Level, text: &Arguments) -> String {
    match level {
        Level::Error => format!("error: {}", text),
        Level::Warn => format!("warning: {}", text),
        _ => text.to_string(),
    }
}

/// This run's file, the runs before renamed.
fn open() -> Option<(File, PathBuf)> {
    let dir = folder()?;
    std::fs::create_dir_all(&dir).ok()?;
    let name = |k: usize| dir.join(if k == 0 { "live.log".into() } else { format!("live.{}.log", k) });
    for k in (0..KEPT).rev() {
        let _ = std::fs::rename(name(k), name(k + 1));
    }
    let file = File::create(name(0)).ok()?;
    crate::process::crash_report::also_to_log(std::os::fd::AsRawFd::as_raw_fd(&file));
    Some((file, name(0)))
}
