//! What the show tells its supervisor, in a folder of the supervisor's (named in the show's environment): `show`, the
//! show's folder once it runs (another one may have been opened in Setup), and `crash`, what the crash handler wrote
//! (crash_report.rs).

use std::fs::{File, OpenOptions};
use std::os::fd::IntoRawFd;
use std::path::{Path, PathBuf};

/// In the show's environment: the supervisor's folder. A process with it runs the show; one without may supervise.
const FOLDER: &str = "LATERNA_SUPERVISOR";
const SHOW: &str = "show";
const CRASH: &str = "crash";

/// The supervisor's side: the folder, removed at the end.
pub struct Handover {
    dir: PathBuf,
}

impl Handover {
    pub fn new() -> std::io::Result<Handover> {
        let dir = std::env::temp_dir().join(format!("laterna-supervisor-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        Ok(Handover { dir })
    }

    /// For the show's environment.
    pub fn env(&self) -> (&'static str, &Path) {
        (FOLDER, &self.dir)
    }

    /// The show's folder the last show ran with.
    pub fn show(&self) -> Option<PathBuf> {
        let text = std::fs::read_to_string(self.dir.join(SHOW)).ok()?;
        Some(text.trim_end_matches('\n')).filter(|t| !t.is_empty()).map(PathBuf::from)
    }

    /// What the crash handler wrote: the first line says what and where, the stack follows. Taken: the next crash
    /// writes its own.
    pub fn take_crash(&self) -> Option<String> {
        let path = self.dir.join(CRASH);
        let text = std::fs::read_to_string(&path).ok();
        let _ = std::fs::remove_file(path);
        text.map(|t| t.trim_end().to_string()).filter(|t| !t.is_empty())
    }
}

impl Drop for Handover {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn folder() -> Option<PathBuf> {
    std::env::var_os(FOLDER).map(PathBuf::from)
}

/// This process runs the show for a supervisor.
pub fn supervised() -> bool {
    folder().is_some()
}

/// The show's side: it runs the show in `dir`.
pub fn show_runs(dir: &Path) {
    if let Some(folder) = folder() {
        let _ = std::fs::write(folder.join(SHOW), format!("{}\n", dir.display()));
    }
}

/// The show's side: the file a crash is written to, open from now on (a crash handler may not open files).
pub fn crash_file() -> Option<i32> {
    let file: File = OpenOptions::new().write(true).create(true).truncate(true).open(folder()?.join(CRASH)).ok()?;
    Some(file.into_raw_fd())
}
