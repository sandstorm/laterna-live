//! What laterna logs, kept for a test to read.

use parking_lot::Mutex;

/// The log from now on kept for `log_lines` (the lines of every test in this process).
pub fn capture_log() {
    if log::set_logger(&CAPTURE).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

/// The lines logged since `capture_log`, as a person reads them.
pub fn log_lines() -> String {
    CAPTURE.0.lock().join("\n")
}

/// laterna's lines at info and above, a warning or an error said so.
struct Capture(Mutex<Vec<String>>);

static CAPTURE: Capture = Capture(Mutex::new(Vec::new()));

impl log::Log for Capture {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info && m.target().starts_with("laterna")
    }

    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let line = match r.level() {
            log::Level::Error => format!("error: {}", r.args()),
            log::Level::Warn => format!("warning: {}", r.args()),
            _ => r.args().to_string(),
        };
        self.0.lock().push(line);
    }

    fn flush(&self) {}
}
