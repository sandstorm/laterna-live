//! The pages and their styles and scripts, compiled in and served at /ui/<path> (nothing else under /ui/). The
//! scripts are the bundles of src/ui/**/*.ts (build.ts, committed: building needs no Node). Which build of them this
//! is (`ui_build`): an open Operate loads itself again when it meets another.

use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) const OPERATE_HTML: &str = include_str!("ui/operate.html");
pub(crate) const SETUP_HTML: &str = include_str!("ui/setup.html");

macro_rules! ui_files {
    ($($path:literal),* $(,)?) => { &[$(($path, include_str!(concat!("ui/", $path)))),*] };
}

/// Served at /ui/<path>.
pub(crate) const UI_FILES: &[(&str, &str)] = ui_files![
    "common.css",
    "operate/base.css",
    "operate/grid.css",
    "operate/strip.css",
    "operate/timeline.css",
    "setup/setup.css",
    "bundle/operate.js",
    "bundle/setup.js",
];

/// MEs saved from Setup in this run (those that changed were started again in place).
static MES_SAVED: AtomicU64 = AtomicU64::new(0);

/// MEs were saved: the run id changes.
pub(crate) fn mes_saved() {
    MES_SAVED.fetch_add(1, Ordering::Relaxed);
}

/// This run of the process and its MEs: Setup, waiting for new MEs (the next process, or MEs started again in
/// place) sees it change.
pub(crate) fn run_id() -> u64 {
    static ID: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let start = *ID.get_or_init(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64));
    start + MES_SAVED.load(Ordering::Relaxed)
}

/// Which UI this program serves.
pub(crate) fn ui_build() -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    OPERATE_HTML.hash(&mut hasher);
    UI_FILES.hash(&mut hasher);
    // (started again: the MEs may be others)
    run_id().hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::mime;

    /// The files under /ui/ the pages name.
    fn named_files() -> Vec<(&'static str, String)> {
        let mut named = vec![];
        for (page, text) in [("operate.html", OPERATE_HTML), ("setup.html", SETUP_HTML)] {
            for part in text.split("\"/ui/").skip(1) {
                named.push((page, part.split('"').next().unwrap_or_default().to_string()));
            }
        }
        named
    }

    #[test]
    fn every_ui_file_is_served() {
        let served: Vec<&str> = UI_FILES.iter().map(|(f, _)| *f).collect();
        for (page, file) in named_files() {
            assert!(served.contains(&file.as_str()), "{page} names /ui/{file}, which is not in UI_FILES");
        }
        // and no style or bundle on disk is left out (the TypeScript sources are bundled, not served)
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
        let mut dirs = vec![root.clone()];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p);
                } else {
                    let name = p.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
                    if !(name.ends_with(".css") || name.starts_with("bundle/")) {
                        continue;
                    }
                    assert!(served.contains(&name.as_str()), "src/ui/{name} is not in UI_FILES");
                }
            }
        }
        assert_eq!(mime("/ui/bundle/operate.js"), "text/javascript; charset=utf-8");
        assert_eq!(mime("/ui/common.css"), "text/css; charset=utf-8");
    }

    /// Runs one of the UI's build tools in the crate's folder, where `npm ci` installed them (mise r ui:install);
    /// None (and a note) without them.
    fn ui_tool(program: &str, args: &[&str]) -> Option<std::process::Output> {
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        if !crate_dir.join("node_modules/.package-lock.json").exists() {
            eprintln!("skipped: the UI's build tools are not installed (mise r ui:install)");
            return None;
        }
        let out = std::process::Command::new(program).args(args).current_dir(crate_dir).output();
        match out {
            Ok(out) => Some(out),
            Err(e) => {
                eprintln!("skipped: {program}: {e}");
                None
            }
        }
    }

    /// The UI's TypeScript type-checks (strict).
    #[test]
    fn ui_type_checks() {
        let Some(out) = ui_tool("node", &["node_modules/typescript/bin/tsc", "-p", "."]) else { return };
        assert!(out.status.success(), "tsc (mise r ui:check):\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }

    /// The committed bundles are those of the sources as they are.
    #[test]
    fn ui_bundles_are_current() {
        let Some(out) = ui_tool("node", &["build.ts", "--check"]) else { return };
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }
}
