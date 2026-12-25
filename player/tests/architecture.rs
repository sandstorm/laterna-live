//! The rules of docs/ARCHITECTURE.md that Cargo does not enforce by itself, read from the `Cargo.toml` files and the
//! `use` lines. No sizes. An exception is a line in a list here, with what ends it; the lists only shrink.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn crates_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("crates")
}

/// The crates of ours a crate depends on, by its Cargo.toml (dev-dependencies too).
fn dependencies() -> BTreeMap<String, Vec<String>> {
    let mut all = BTreeMap::new();
    for entry in fs::read_dir(crates_folder()).unwrap() {
        let folder = entry.unwrap().path();
        let Ok(toml) = fs::read_to_string(folder.join("Cargo.toml")) else { continue };
        let name = folder.file_name().unwrap().to_string_lossy().to_string();
        let ours = toml
            .lines()
            .filter_map(|line| line.split(['=', ' ', '.']).next())
            .filter(|dependency| dependency.starts_with("laterna") && *dependency != name)
            .map(String::from)
            .collect();
        all.insert(name, ours);
    }
    all
}

/// A crate's group: `laterna-<group>-<what>`; the three without a `<what>` by name.
fn group(name: &str) -> &str {
    match name {
        "laterna-source" => "source",
        "laterna-core" => "core",
        "laterna-switcher" => "switcher",
        _ => name.split('-').nth(1).unwrap_or(""),
    }
}

/// The groups a group may depend on, and whether on other crates of its own group.
fn allowed(group: &str) -> Option<(&'static [&'static str], bool)> {
    Some(match group {
        "algo" => (&[], false),
        "base" => (&["algo"], true),
        "source" => (&["algo", "base"], true),
        "show" => (&["algo", "source"], true),
        "core" => (&["algo", "base", "source", "show"], false),
        "switcher" => (&["algo", "base", "source", "show", "core"], false),
        "store" | "io" | "control" => (&["algo", "base", "show", "core"], false),
        _ => return None,
    })
}

#[test]
fn a_crate_depends_only_on_groups_above_it() {
    let dependencies = dependencies();
    assert!(dependencies.len() >= 22, "the crates were not found: {:?}", dependencies.keys());
    let mut broken = Vec::new();
    for (name, ours) in &dependencies {
        let Some((above, own)) = allowed(group(name)) else {
            broken.push(format!("{name}: its group `{}` is not in docs/ARCHITECTURE.md", group(name)));
            continue;
        };
        for dependency in ours {
            let of = group(dependency);
            if !(above.contains(&of) || own && of == group(name)) {
                broken.push(format!("{name} depends on {dependency}"));
            }
        }
    }
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

/// laterna-switcher's modules in their order (its lib.rs): a module uses only those before it. `testing` is last: it
/// may use all of them.
const SWITCHER_ORDER: [&str; 13] =
    ["clock", "timing", "frames", "playing", "render", "source", "sound", "controls", "outputs", "me", "multiview", "switcher", "testing"];

/// The `.rs` files below `folder`.
fn rust_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// A file's code without its tests: files of tests are empty, a `mod tests` ends the file.
fn without_tests(path: &Path) -> String {
    let name = path.file_name().unwrap().to_string_lossy();
    if name == "tests.rs" || name.ends_with("_tests.rs") {
        return String::new();
    }
    let text = fs::read_to_string(path).unwrap();
    let end = text.find("#[cfg(test)]\nmod tests").unwrap_or(text.len());
    text[..end].to_string()
}

/// The modules of the crate that `code` names as `crate::<module>`.
fn modules_used(code: &str) -> Vec<&str> {
    code.match_indices("crate::")
        .map(|(at, found)| &code[at + found.len()..])
        .map(|rest| &rest[..rest.find(|c: char| !(c.is_ascii_lowercase() || c == '_')).unwrap_or(rest.len())])
        .collect()
}

#[test]
fn a_switcher_module_uses_only_those_before_it() {
    let src = crates_folder().join("laterna-switcher/src");
    let place = |module: &str| SWITCHER_ORDER.iter().position(|known| *known == module);
    let mut broken = Vec::new();
    let mut seen = 0;
    for (at, module) in SWITCHER_ORDER.iter().enumerate() {
        let mut files = Vec::new();
        let (folder, file) = (src.join(module), src.join(format!("{module}.rs")));
        if folder.is_dir() {
            rust_files(&folder, &mut files);
        } else {
            files.push(file);
        }
        for path in files {
            seen += 1;
            for used in modules_used(&without_tests(&path)) {
                if place(used).is_some_and(|its| its > at) {
                    broken.push(format!("{}: `{module}` uses `{used}`", path.strip_prefix(&src).unwrap().display()));
                }
            }
        }
    }
    assert!(seen > 100, "the switcher's files were not found");
    broken.sort();
    broken.dedup();
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

/// What the crates of the show's concepts do not name: their rules are pure (docs/ARCHITECTURE.md, R2).
const NOT_IN_RULES: [&str; 3] = ["std::thread", "Mutex", "laterna_base_gl"];

/// The crates of the group `show`, but for their `testing/` (what tests of others use may lock).
#[test]
fn the_rules_are_pure() {
    let mut broken = Vec::new();
    let mut seen = 0;
    for name in dependencies().keys().filter(|name| group(name) == "show") {
        let src = crates_folder().join(name).join("src");
        let mut files = Vec::new();
        rust_files(&src, &mut files);
        for path in files.iter().filter(|path| !path.starts_with(src.join("testing"))) {
            seen += 1;
            let code = without_tests(path);
            let named = NOT_IN_RULES.iter().filter(|word| code.contains(**word));
            broken.extend(named.map(|word| format!("{name}/{}: `{word}`", path.strip_prefix(&src).unwrap().display())));
        }
    }
    // the show's state as well, which the command loop changes and the threads read
    let state = crates_folder().join("laterna-core/src/show/state");
    let mut files = Vec::new();
    rust_files(&state, &mut files);
    for path in &files {
        let code = without_tests(path);
        let named = NOT_IN_RULES.iter().filter(|word| code.contains(**word));
        broken.extend(named.map(|word| format!("{}: `{word}`", path.display())));
    }
    assert!(seen > 10 && !files.is_empty(), "the crates were not found");
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

#[test]
fn every_switcher_module_has_its_place_in_the_order() {
    let src = crates_folder().join("laterna-switcher/src");
    for entry in fs::read_dir(src).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        assert!(name == "lib" || SWITCHER_ORDER.contains(&name.as_str()), "`{name}` is not in SWITCHER_ORDER");
    }
}

/// Folders that only put parts side by side, each with a head and a name of its own: their files are reached one by one.
const SIDE_BY_SIDE: [&str; 4] = ["crates/laterna-core/src/api", "crates/laterna-core/src/show", "src/process", "src/wiring"];

/// Files that are still reached past their folder's `mod.rs`. Each ends when the `mod.rs` exports what is used of it.
const PAST_THE_ENTRY: [&str; 8] = [
    "crates/laterna-base-media/src/video/colour.rs",
    "crates/laterna-control-renders/src/audio_gains/measure.rs",
    "crates/laterna-show-types/src/colour/hue.rs",
    "crates/laterna-switcher/src/frames/frame_ring.rs",
    "crates/laterna-switcher/src/playing/songs/loader.rs",
    "crates/laterna-switcher/src/render/gpu_timer.rs",
    "crates/laterna-switcher/src/render/multiview.rs",
    "crates/laterna-switcher/src/source/registry.rs",
];

/// The files a `mod.rs` lets others reach by themselves (`pub mod`), relative to `player/`. A folder in a folder has an entry
/// of its own; the ops of cables are a tree of namespaces, not of entries.
fn files_past_the_entry() -> Vec<String> {
    let player = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&crates_folder(), &mut files);
    rust_files(&player.join("src"), &mut files);
    let entries = files.iter().filter(|path| path.ends_with("mod.rs") && !path.starts_with(crates_folder().join("laterna-source-cables/src/ops")));
    let mut found = Vec::new();
    for entry in entries {
        let folder = entry.parent().unwrap();
        let text = fs::read_to_string(entry).unwrap();
        for line in text.lines().filter(|line| line.starts_with("pub")) {
            let Some(name) = line.split_once(" mod ").and_then(|(_, rest)| rest.strip_suffix(';')) else { continue };
            let file = folder.join(format!("{name}.rs"));
            if name != "tests" && file.is_file() {
                found.push(file.strip_prefix(player).unwrap().display().to_string());
            }
        }
    }
    found.sort();
    found
}

#[test]
fn nobody_imports_past_a_folders_entry() {
    let found = files_past_the_entry();
    let side_by_side = |file: &str| SIDE_BY_SIDE.iter().any(|folder| Path::new(file).parent() == Some(Path::new(folder)));
    assert!(found.iter().any(|file| side_by_side(file)), "the folders were not found");
    let past: Vec<&str> = found.iter().map(String::as_str).filter(|file| !side_by_side(file)).collect();
    assert_eq!(past, PAST_THE_ENTRY, "left: reached past the entry, right: the exceptions known");
}
