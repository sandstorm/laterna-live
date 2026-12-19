//! The show's patches on disk: scene folders with a patch.json, directly below the root or below an ME folder.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::backend::Ctx;

/// The scene folders right below `dir` (hidden ones left out), with their names.
fn subdirs(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
    entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path()))
        .filter(|(name, _)| !name.starts_with('.'))
        .collect()
}

/// The show's patches: "<scene>" or "<ME folder>/<scene>", sorted case-insensitively.
pub(crate) fn patch_names(ctx: &Ctx) -> Vec<String> {
    let mut names = vec![];
    for (name, dir) in subdirs(&ctx.root) {
        if dir.join("patch.json").is_file() {
            names.push(name);
        } else {
            // an ME folder of a show
            let scenes = subdirs(&dir).into_iter().filter(|(_, scene)| scene.join("patch.json").is_file());
            names.extend(scenes.map(|(scene, _)| format!("{}/{}", name, scene)));
        }
    }
    names.sort_by_key(|s| s.to_lowercase());
    names
}

/// The folder of a patch name; None when there is no such patch or the name would leave the root.
pub(crate) fn patch_dir(ctx: &Ctx, name: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = name.split('/').collect();
    let unsafe_part = |part: &&str| part.is_empty() || *part == "." || *part == ".." || part.contains('\\');
    if parts.len() > 2 || parts.iter().any(unsafe_part) {
        return None;
    }
    let dir = parts.iter().fold(ctx.root.clone(), |dir, part| dir.join(part));
    dir.join("patch.json").is_file().then_some(dir)
}

/// The patch.json of a patch and its contents.
pub(crate) fn read_patch(ctx: &Ctx, name: &str) -> Result<(PathBuf, Value), String> {
    let dir = patch_dir(ctx, name).ok_or(format!("no such patch: {}", name))?;
    let f = dir.join("patch.json");
    let src = std::fs::read_to_string(&f).map_err(|e| format!("{}: {}", f.display(), e))?;
    let v: Value = serde_json::from_str(&src).map_err(|e| format!("{}: {}", f.display(), e))?;
    Ok((f, v))
}

/// "screenshot.png" (or .jpg, .webp) when the patch folder has one.
pub(crate) fn screenshot_of(ctx: &Ctx, name: &str) -> Option<String> {
    let file = |ext: &&str| format!("screenshot.{}", ext);
    ["png", "jpg", "webp"].iter().find(|ext| ctx.root.join(name).join(file(ext)).is_file()).map(file)
}
