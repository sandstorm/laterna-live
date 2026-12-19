//! What to look at when the show hangs: the log in a file (the last runs', with the time of each line), and a thread
//! that says which ME or window no longer gets anywhere, and where it stopped.
//!
//! The files: ~/Library/Logs/laterna/live.log (macOS), ~/.local/state/laterna/live.log (Linux); the runs
//! before it are live.1.log to live.5.log.

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::me::{MeView, Log};
use laterna_algo_frametime::Stage;

const KEPT: usize = 5;
/// No frame for this long: it hangs.
const HANGS: Duration = Duration::from_secs(3);
/// A patch that loads for this long is said to.
const LOADS_LONG: Duration = Duration::from_secs(10);

static FILE: OnceLock<(Mutex<File>, Instant)> = OnceLock::new();

fn folder() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    Some(if cfg!(target_os = "macos") { home.join("Library/Logs/laterna") } else { home.join(".local/state/laterna") })
}

/// Starts this run's file; its path. None: it cannot be written (the terminal still shows the log).
pub fn open_log() -> Option<PathBuf> {
    let dir = folder()?;
    std::fs::create_dir_all(&dir).ok()?;
    let name = |k: usize| dir.join(if k == 0 { "live.log".into() } else { format!("live.{}.log", k) });
    for k in (0..KEPT).rev() {
        let _ = std::fs::rename(name(k), name(k + 1));
    }
    let f = File::create(name(0)).ok()?;
    FILE.set((Mutex::new(f), Instant::now())).ok()?;
    Some(name(0))
}

/// The `log` crate's logger: the lines of laterna's own crates to the terminal and the log file.
struct Lines;

impl log::Log for Lines {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.target().starts_with("laterna")
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            let s = r.args().to_string();
            eprintln!("{}", s);
            write(&s);
        }
    }
    fn flush(&self) {}
}

/// Logs to the terminal and the file from now on.
pub fn install() {
    if log::set_logger(&Lines).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

/// A line of the log, with the seconds since the start.
pub fn write(s: &str) {
    if let Some((f, start)) = FILE.get() {
        let _ = writeln!(f.lock().unwrap_or_else(|e| e.into_inner()), "{:9.3} {}", start.elapsed().as_secs_f64(), s);
    }
}

/// Something that should get somewhere all the time.
pub struct Watched {
    pub name: String,
    /// changes whenever it does; its lowest 8 bits: the stage an ME finished last (laterna-core's `timing::Lap`)
    pub mark: Arc<AtomicU64>,
    /// the ME's view, for the patches it loads
    pub view: Option<Arc<Mutex<MeView>>>,
}

struct Seen {
    mark: u64,
    at: Instant,
    hangs: bool,
    /// the patches it loads, since when, and said so
    loading: (Vec<String>, Instant, bool),
}

impl Seen {
    fn new(now: Instant) -> Seen {
        Seen { mark: 0, at: now, hangs: false, loading: (vec![], now, false) }
    }

    /// What there is to say now.
    fn look(&mut self, w: &Watched, mark: u64, loading: Option<Vec<String>>, now: Instant) -> Vec<String> {
        let mut said = vec![];
        if mark != self.mark {
            if self.hangs {
                said.push(format!("{}: goes on (it hung for {:.0} s)", w.name, (now - self.at).as_secs_f64()));
            }
            (self.mark, self.at, self.hangs) = (mark, now, false);
        } else if !self.hangs && now - self.at >= HANGS {
            self.hangs = true;
            let after = Stage::ALL.get((mark & 0xff) as usize).filter(|_| w.view.is_some()).map(|s| format!("; the last thing it finished: {}", s.name()));
            said.push(format!("{}: HANGS, nothing for {} s{}", w.name, HANGS.as_secs(), after.unwrap_or_default()));
        }
        if let Some(l) = loading.filter(|l| *l != self.loading.0) {
            self.loading = (l, now, false);
        }
        if !self.loading.0.is_empty() && !self.loading.2 && now - self.loading.1 >= LOADS_LONG {
            self.loading.2 = true;
            said.push(format!("{}: {} loading for {} s now", w.name, self.loading.0.join(", "), LOADS_LONG.as_secs()));
        }
        said
    }
}

/// Watches until it is dropped.
pub struct Watchdog {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}

pub fn start(watched: Vec<Watched>, log: Log) -> Watchdog {
    let stop = Arc::new(AtomicBool::new(false));
    let st = stop.clone();
    let thread = std::thread::Builder::new().name("watchdog".into()).spawn(move || {
        let mut seen: Vec<Seen> = watched.iter().map(|_| Seen::new(Instant::now())).collect();
        while !st.load(Ordering::Relaxed) {
            std::thread::park_timeout(Duration::from_secs(1));
            for (w, s) in watched.iter().zip(&mut seen) {
                // (not waited for: what hangs may hold it)
                let loading = w.view.as_ref().and_then(|v| v.try_lock().ok().map(|v| v.loading.clone()));
                for l in s.look(w, w.mark.load(Ordering::Relaxed), loading, Instant::now()) {
                    super::me::say(&log, l);
                }
            }
        }
    });
    Watchdog { stop, thread: thread.ok() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_once_what_hangs() {
        let w = Watched { name: "LED".into(), mark: Default::default(), view: Some(Default::default()) };
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut s = Seen::new(t0);
        let outputs = 0x100 | Stage::Outputs as u64;
        assert!(s.look(&w, outputs, None, at(1)).is_empty());
        assert!(s.look(&w, outputs, None, at(3)).is_empty());
        assert_eq!(s.look(&w, outputs, None, at(4)), ["LED: HANGS, nothing for 3 s; the last thing it finished: outputs"]);
        assert!(s.look(&w, outputs, None, at(9)).is_empty(), "once");
        assert_eq!(s.look(&w, outputs + 0x100, Some(vec!["a/b".into()]), at(11)), ["LED: goes on (it hung for 10 s)"]);
        assert_eq!(s.look(&w, outputs + 0x200, None, at(21)), ["LED: a/b loading for 10 s now"]);
        assert!(s.look(&w, outputs + 0x300, Some(vec![]), at(22)).is_empty());
    }
}
