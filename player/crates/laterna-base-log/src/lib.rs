//! The `log` crate's logger for a program that shows its log: the last lines in a ring, each line also to stderr and a
//! file. `install` once at the start; `last` gives the newest lines as a person reads them.

use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::sync::OnceLock;
use std::time::Instant;

use log::{Level, LevelFilter, Log, Metadata, Record};
use parking_lot::Mutex;

/// One line of the log.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// seconds since `install`
    pub secs: f64,
    pub level: Level,
    /// where it comes from: the module (`log`'s target)
    pub target: String,
    pub text: String,
}

impl std::fmt::Display for Line {
    /// As a person reads it: the text, a warning or an error said so.
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.level {
            Level::Error => write!(f, "error: {}", self.text),
            Level::Warn => write!(f, "warning: {}", self.text),
            _ => f.write_str(&self.text),
        }
    }
}

pub struct Settings {
    /// lines kept for `last`
    pub keep: usize,
    /// only targets that start with this (e.g. the program's own crates)
    pub only: &'static str,
    pub level: LevelFilter,
    /// each line to stderr too
    pub stderr: bool,
    /// each line into this file too, with its time, level and target
    pub file: Option<File>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { keep: 200, only: "", level: LevelFilter::Info, stderr: false, file: None }
    }
}

struct Ring {
    settings: Settings,
    lines: Mutex<VecDeque<Line>>,
    file: Mutex<Option<File>>,
    start: Instant,
}

static RING: OnceLock<Ring> = OnceLock::new();

/// The logger from now on. Err: there is one already (also when it is this one).
pub fn install(mut settings: Settings) -> Result<(), String> {
    let file = Mutex::new(settings.file.take());
    let level = settings.level;
    let ring = Ring { settings, lines: Default::default(), file, start: Instant::now() };
    RING.set(ring).map_err(|_| "a logger is installed already".to_string())?;
    log::set_logger(RING.get().expect("just set")).map_err(|e| e.to_string())?;
    log::set_max_level(level);
    Ok(())
}

/// The newest `n` lines, the oldest first (none before `install`).
pub fn last(n: usize) -> Vec<Line> {
    let Some(r) = RING.get() else { return vec![] };
    let lines = r.lines.lock();
    lines.iter().skip(lines.len().saturating_sub(n)).cloned().collect()
}

impl Log for Ring {
    fn enabled(&self, m: &Metadata) -> bool {
        m.level() <= self.settings.level && m.target().starts_with(self.settings.only)
    }

    fn log(&self, r: &Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let line = Line { secs: self.start.elapsed().as_secs_f64(), level: r.level(), target: r.target().to_string(), text: r.args().to_string() };
        if self.settings.stderr {
            eprintln!("{}", line);
        }
        if let Some(f) = self.file.lock().as_mut() {
            let _ = writeln!(f, "{:9.3} {:5} {}: {}", line.secs, line.level, line.target, line.text);
        }
        let mut lines = self.lines.lock();
        lines.push_back(line);
        while lines.len() > self.settings.keep {
            lines.pop_front();
        }
    }

    fn flush(&self) {
        if let Some(f) = self.file.lock().as_mut() {
            let _ = f.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_last_lines() {
        install(Settings { keep: 3, only: "laterna_base_log", ..Default::default() }).unwrap();
        assert!(install(Settings::default()).is_err(), "once");
        for k in 0..5 {
            log::info!("line {}", k);
        }
        log::warn!("too hot");
        log::debug!("not kept");
        log::info!(target: "other", "not ours");
        let l = last(10);
        assert_eq!(l.iter().map(|l| l.to_string()).collect::<Vec<_>>(), ["line 3", "line 4", "warning: too hot"]);
        assert_eq!(l[2].target, "laterna_base_log::tests");
        assert_eq!(last(1).len(), 1);
    }
}
