//! The page with its style and script, compiled in and served at / and /ui/<file> (nothing else under /ui/). They are
//! what web-ui/build.ts makes of web-ui/src/ (web-ui/dist/, committed: building needs no Node). Which build of them this
//! is (`ui_build`): an open page loads itself again when it meets another.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// The one page: Live, Edit, Timelines and Setup are its screens.
pub(crate) const INDEX_HTML: &str = include_str!("../../../../web-ui/dist/index.html");

/// Served at /ui/<name>.
pub(crate) const UI_FILES: &[(&str, &str)] = &[
    ("app.js", include_str!("../../../../web-ui/dist/app.js")),
    ("app.css", include_str!("../../../../web-ui/dist/app.css")),
];

/// The Web UI's folder in the repository.
pub(crate) fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(3).unwrap_or(Path::new("")).join("web-ui")
}

/// How often an ME was started again in place in this run.
static MES_CHANGED: AtomicU64 = AtomicU64::new(0);

/// An ME was started again in place with other settings: the run id changes.
pub(crate) fn me_changed() {
    MES_CHANGED.fetch_add(1, Ordering::Relaxed);
}

/// This run of the process and its MEs: Setup, waiting for new MEs (the next process, or MEs started again in
/// place) sees it change.
pub(crate) fn run_id() -> u64 {
    static ID: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let start = *ID.get_or_init(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64));
    start + MES_CHANGED.load(Ordering::Relaxed)
}

/// Which UI this program serves.
pub(crate) fn ui_build() -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    INDEX_HTML.hash(&mut hasher);
    UI_FILES.hash(&mut hasher);
    // (started again: the MEs may be others)
    run_id().hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::mime;

    #[test]
    fn what_the_page_names_is_served() {
        let named: Vec<&str> = INDEX_HTML.split("\"/ui/").skip(1).filter_map(|part| part.split('"').next()).collect();
        for file in named {
            assert!(UI_FILES.iter().any(|(served, _)| *served == file), "index.html names /ui/{file}, which is not in UI_FILES");
        }
        assert_eq!(mime("/ui/app.js"), "text/javascript; charset=utf-8");
        assert_eq!(mime("/ui/app.css"), "text/css; charset=utf-8");
    }

    /// Runs one of the UI's build tools in web-ui/, where `npm ci` installed them (mise r ui:install); None (and a note)
    /// without them.
    fn ui_tool(args: &[&str]) -> Option<std::process::Output> {
        if !folder().join("node_modules/.package-lock.json").exists() {
            eprintln!("skipped: the UI's build tools are not installed (mise r ui:install)");
            return None;
        }
        match std::process::Command::new("node").args(args).current_dir(folder()).output() {
            Ok(out) => Some(out),
            Err(e) => {
                eprintln!("skipped: node: {e}");
                None
            }
        }
    }

    /// The UI's TypeScript type-checks (strict).
    #[test]
    fn ui_type_checks() {
        let Some(out) = ui_tool(&["node_modules/typescript/bin/tsc", "-p", "."]) else { return };
        assert!(out.status.success(), "tsc (mise r ui:check):\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }

    /// The committed dist/ is that of the sources as they are.
    #[test]
    fn ui_dist_is_current() {
        let Some(out) = ui_tool(&["build.ts", "--check"]) else { return };
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }
}
