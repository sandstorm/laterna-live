//! What a show folder can hold and how it becomes a source: a cables patch (`patch.json`), an ISF shader
//! (`<name>.fs`) or Shadertoy code (`image.glsl`); or a timeline of other scenes (`timeline.json`), which the switcher
//! plays itself. Used by the switcher's source threads and by laterna-render (which
//! includes this file).

use laterna_source_cables::Patch;
use laterna_source::{Env, Source};
use laterna_base_gl::OffscreenGlContext;

/// The frame protocol's clock base for cables patches: frame k runs at 10 s + k/60 s (the reference page starts
/// its clock at 10 s; docs/protocol.md).
pub const CLOCK_BASE: f64 = 10.0;

/// What a scene folder holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// a cables patch (`patch.json`)
    Cables,
    /// an ISF shader (`<name>.fs`)
    Isf,
    /// Shadertoy code (`image.glsl`)
    Shadertoy,
    /// a timeline (`timeline.json`)
    Timeline,
}

impl Kind {
    pub fn of(file: &std::path::Path) -> Kind {
        match file.file_name().and_then(|n| n.to_str()) {
            Some("image.glsl") => Kind::Shadertoy,
            Some("timeline.json") => Kind::Timeline,
            Some(n) if n.ends_with(".fs") => Kind::Isf,
            _ => Kind::Cables,
        }
    }
}

/// The file a folder shows: its `patch.json`, else `image.glsl`, else `timeline.json`, else its first `*.fs` (by name).
pub fn source_file(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    for n in ["patch.json", "image.glsl", "timeline.json"] {
        if dir.join(n).is_file() {
            return Some(dir.join(n));
        }
    }
    let mut fs: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "fs") && p.is_file()).collect();
    fs.sort();
    fs.into_iter().next()
}

/// When the source last changed: a cables patch's or a timeline's file; a shader's newest file in its folder (its .vs, pictures).
pub fn stamp(file: &std::path::Path) -> Option<std::time::SystemTime> {
    let mtime = |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if matches!(Kind::of(file), Kind::Cables | Kind::Timeline) {
        return mtime(file);
    }
    let dir = file.parent()?;
    std::fs::read_dir(dir).ok()?.flatten().filter_map(|e| mtime(&e.path())).max()
}

/// The source in `file` (see source_file) for the current context of `ctx`, running in `env`.
pub fn open(ctx: &OffscreenGlContext, file: &str, env: Env) -> Result<Box<dyn Source>, String> {
    let path = std::path::Path::new(file);
    Ok(match Kind::of(path) {
        Kind::Cables => Box::new(Patch::load(ctx, file, None, CLOCK_BASE, env)?.0),
        Kind::Isf => Box::new(laterna_source_isf::Isf::load(ctx, path, env)?),
        Kind::Shadertoy => Box::new(laterna_source_shadertoy::load(ctx, path, env)?),
        Kind::Timeline => return Err("a timeline: only the switcher plays it".into()),
    })
}
