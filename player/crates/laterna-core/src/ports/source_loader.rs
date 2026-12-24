//! The port through which scenes become pictures: which file of a scene folder is its source, of what kind, when it
//! last changed, which controls it has before it ran, and the `Source` it loads to. Every source thread loads through
//! it; tests pass a loader of their own (`testing`).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use laterna_base_gl::OffscreenGlContext;
use laterna_source::{Param, Source};
use serde::Serialize;

/// What a scene's source is. As JSON: "cables", "isf", "shadertoy", "timeline".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub enum SourceKind {
    /// a cables patch
    #[default]
    Cables,
    /// an ISF shader
    Isf,
    /// Shadertoy code
    Shadertoy,
    /// a timeline of other scenes (laterna-show-timeline): the switcher plays it, no loader loads it
    Timeline,
}

pub trait SourceLoader: Send + Sync {
    /// The file the folder `dir` shows (None: it shows nothing).
    fn find(&self, dir: &Path) -> Option<PathBuf>;
    /// The kind of source in `file`.
    fn kind(&self, file: &Path) -> SourceKind;
    /// When the source in `file` last changed (its file, or the newest file it uses). A new time makes a new source.
    fn stamp(&self, file: &Path) -> Option<SystemTime>;
    /// Its controls as far as the file says without loading it (None: known once it ran).
    fn params(&self, _file: &Path) -> Option<Vec<Param>> {
        None
    }
    /// Its files are looked at for changes (`Show::changed_shaders`); a source saved another way says so itself.
    fn watched(&self, _file: &Path) -> bool {
        false
    }
    /// The source in `file` for the current GL context of `ctx`.
    fn load(&self, ctx: &OffscreenGlContext, file: &Path) -> Result<Box<dyn Source>, String>;
}
