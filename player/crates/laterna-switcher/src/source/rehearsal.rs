//! `rehearse`: a scene that this process has not shown yet is loaded and drawn once where nobody waits for it. The graphics
//! driver translates a shader for the GPU at its first draw, and no context of the share group can do anything meanwhile: every ME
//! would stand still (0.2 s for one long shader). In a context that shares nothing only this thread waits, and
//! the driver keeps the result: the scene's own first draw then takes less than a millisecond
//! (`cargo run --release -p laterna-base-gl --example compile-stall`).

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::SystemTime;

use laterna_base_gl::{self as gl, OffscreenGlContext, RenderTarget, ShareGroup};
use laterna_core::ports::SourceKind;
use laterna_show_types::ids::ControlName;
use laterna_source::ParamValue;
use parking_lot::Mutex;

use super::catch::catch;
use super::source_thread::SourceSpec;

/// The picture's size does not matter to the driver.
const SIZE: (i32, i32) = (64, 36);

/// The scene files drawn by this process, as they were saved.
static SEEN: Mutex<Option<HashSet<(PathBuf, SystemTime)>>> = Mutex::new(None);

/// Loads and draws the scene of `spec` with `values`, once per saved file, on the calling thread; no context is current afterwards.
/// What goes wrong is left to the scene's own loading to say. A timeline's clips are scenes of their own.
pub(super) fn rehearse(spec: &SourceSpec, group: &ShareGroup, values: &[(ControlName, ParamValue)]) {
    // (one thread at a time in GL: the others would wait here too)
    if gl::SERIALIZE.load(Ordering::Relaxed) || spec.loader.kind(&spec.file) == SourceKind::Timeline {
        return;
    }
    let Some(saved) = spec.loader.stamp(&spec.file) else { return };
    if !SEEN.lock().get_or_insert_with(HashSet::new).insert((spec.file.clone(), saved)) {
        return;
    }
    let Ok(ctx) = OffscreenGlContext::new_apart(group, SIZE.0, SIZE.1) else { return };
    let drawn = catch(|| -> Result<(), String> {
        let mut source = spec.loader.load(&ctx, &spec.file)?;
        let target = RenderTarget::new(&ctx.gl, SIZE.0, SIZE.1)?;
        for (name, value) in values {
            source.set_param(name.as_str(), value);
        }
        source.frame(0.0, target.fbo);
        Ok(())
    });
    if let Err(e) = drawn.and_then(|drawn| drawn) {
        log::debug!("{}: rehearsal: {}", spec.name, e);
    }
    ctx.destroy();
}
