//! What a show folder can hold and how it becomes content: a cables patch (`patch.json`), an ISF shader
//! (`<name>.fs`) or Shadertoy code (`image.glsl`). Used by the switcher's source threads and by laterna-render (which
//! includes this file).

use laterna_content_cables::Patch;
use laterna_content::Content;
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
}

impl Kind {
    pub fn of(file: &std::path::Path) -> Kind {
        match file.file_name().and_then(|n| n.to_str()) {
            Some("image.glsl") => Kind::Shadertoy,
            Some(n) if n.ends_with(".fs") => Kind::Isf,
            _ => Kind::Cables,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Kind::Cables => "cables",
            Kind::Isf => "isf",
            Kind::Shadertoy => "shadertoy",
        }
    }
}

/// The file a folder shows: its `patch.json`, else `image.glsl`, else its first `*.fs` (by name).
pub fn content_file(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    for n in ["patch.json", "image.glsl"] {
        if dir.join(n).is_file() {
            return Some(dir.join(n));
        }
    }
    let mut fs: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "fs") && p.is_file()).collect();
    fs.sort();
    fs.into_iter().next()
}

/// When the content last changed: a cables patch's file; a shader's newest file in its folder (its .vs, pictures).
pub fn stamp(file: &std::path::Path) -> Option<std::time::SystemTime> {
    let mtime = |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if Kind::of(file) == Kind::Cables {
        return mtime(file);
    }
    let dir = file.parent()?;
    std::fs::read_dir(dir).ok()?.flatten().filter_map(|e| mtime(&e.path())).max()
}

/// The content of `file` (see content_file) for the current context of `ctx`.
pub fn open(ctx: &OffscreenGlContext, file: &str) -> Result<Box<dyn Content>, String> {
    let path = std::path::Path::new(file);
    Ok(match Kind::of(path) {
        Kind::Cables => Box::new(Patch::load(ctx, file, None, CLOCK_BASE)?.0),
        Kind::Isf => Box::new(laterna_content_isf::Isf::load(ctx, path)?),
        Kind::Shadertoy => Box::new(laterna_content_shadertoy::load(ctx, path)?),
    })
}
