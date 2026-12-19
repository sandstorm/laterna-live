//! The port through which scenes become pictures: which file of a scene folder is its content, of what kind, when it
//! last changed, which controls it has before it ran, and the `Content` it loads to. Every source loads its content
//! through it; tests pass a loader of their own (`source::testing`).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use laterna_base_gl::OffscreenGlContext;
use laterna_content::{Content, Param};

pub trait ContentLoader: Send + Sync {
    /// The file the folder `dir` shows (None: it shows nothing).
    fn find(&self, dir: &Path) -> Option<PathBuf>;
    /// The kind of content in `file`, as the control page names it ("cables", "isf", "shadertoy").
    fn kind(&self, file: &Path) -> &'static str;
    /// When the content of `file` last changed (its file, or the newest file it uses). A new time makes a new source.
    fn stamp(&self, file: &Path) -> Option<SystemTime>;
    /// Its controls as far as the file says without loading it (None: known once it ran).
    fn params(&self, _file: &Path) -> Option<Vec<Param>> {
        None
    }
    /// The content of `file` for the current GL context of `ctx`.
    fn load(&self, ctx: &OffscreenGlContext, file: &Path) -> Result<Box<dyn Content>, String>;
}
