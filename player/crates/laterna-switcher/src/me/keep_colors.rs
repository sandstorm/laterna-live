//! The colours the ME keeps (laterna-core's `Palette`), on every background it shows: program, preview, those loading.

use std::sync::Arc;

use crate::source::SourceThread;
use super::me::Me;
use super::program::Dest;

impl Me {
    /// The palette to the ME's own backgrounds, once a frame. One that another ME shows too is made its own first: the
    /// scene on preview is loaded again; the one on program stays as it is until the other ME lets go of it.
    pub(super) fn keep_colors(&mut self) {
        let palette = self.show.per_frame.palette(self.name.as_str()).cloned();
        let on_key = |source: &Arc<SourceThread>| self.dsks.iter().any(|key| key.src.as_ref().is_some_and(|shown| Arc::ptr_eq(shown, source)));
        let program = &self.program;
        let loading = program.loading.iter().filter(|(_, dest)| dest.colored()).map(|(source, _)| source);
        let shown = [&program.pgm, &program.pvw, &program.restart_copy.src].into_iter().flatten();
        for source in shown.chain(loading).filter(|source| !self.show.per_frame.is_key(&source.name)) {
            if palette.is_some() && !source.own() && !on_key(source) {
                self.show.parts.sources.take_over(source, self.reader);
            }
            if source.own() {
                source.set_palette(palette.clone());
            }
        }
        // on preview in its own colours still: loaded again (AUTO takes it on air as it is)
        let shared = |source: &&Arc<SourceThread>| !source.own() && source.healthy() && !self.show.per_frame.is_key(&source.name);
        let on_program = |source: &&Arc<SourceThread>| program.pgm.as_ref().is_some_and(|pgm| Arc::ptr_eq(pgm, source));
        if let Some(pvw) = program.pvw.as_ref().filter(|pvw| palette.is_some() && shared(pvw) && !on_program(pvw)) {
            if program.transition.auto.is_none() && !program.cueing() {
                if let Some(index) = self.index_of(&pvw.name) {
                    self.load(index, Dest::Pvw { reloaded: false }, false);
                }
            }
        }
    }
}
