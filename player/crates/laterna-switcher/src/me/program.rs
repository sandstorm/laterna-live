//! Program and preview: what is on air and what is cued, AUTO / CUT / FTB (`Transition`), restart on take (a fresh
//! copy waiting at its first frame: `RestartCopy`), the scenes loading and where they go (`Dest`), reloading what was
//! saved. As on an ATEM: CUT swaps PGM and PVW, AUTO dissolves PVW over PGM at the rate and then swaps them, FTB fades
//! the program (and its keys) to black.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use laterna_show_types::ids::SceneId;
use laterna_core::show::settings::TransitionRate;
use laterna_core::show::state::RenderScale;

use crate::source::SourceThread;
use super::restart_copy::RestartCopy;
use super::transition::Transition;

/// Where a scene that is loading goes once it is ready.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dest {
    /// preview; `reloaded`: a save reloaded it (the multiview says so)
    Pvw { reloaded: bool },
    /// straight on air (hot cut, a save reloading the scene on air)
    Pgm,
    /// the source of DSK k
    Dsk(usize),
    /// restart on take: a fresh copy of the scene on preview, waiting at its first frame for the take
    RestartCopy,
    /// the same for key k's source (while the key is off air)
    RestartCopyDsk(usize),
}

impl Dest {
    /// what is there shows in the colours the ME keeps (a key has its own)
    pub fn colored(self) -> bool {
        !matches!(self, Dest::Dsk(_) | Dest::RestartCopyDsk(_))
    }

    /// a new load for the same place replaces the pending one
    pub fn same_place(self, o: Dest) -> bool {
        match (self, o) {
            (Dest::Pvw { .. }, Dest::Pvw { .. }) | (Dest::Pgm, Dest::Pgm) => true,
            (Dest::Dsk(a), Dest::Dsk(b)) | (Dest::RestartCopyDsk(a), Dest::RestartCopyDsk(b)) => a == b,
            (Dest::RestartCopy, Dest::RestartCopy) => true,
            _ => false,
        }
    }
}

/// What is on air and on preview, and what is on its way there.
pub struct Program {
    pub pgm: Option<Arc<SourceThread>>,
    pub pvw: Option<Arc<SourceThread>>,
    /// restart on take: a fresh copy of the scene on preview, waiting at its first frame (`arm`)
    pub restart_copy: RestartCopy,
    /// scenes loading on their threads, and where they go
    pub loading: Vec<(Arc<SourceThread>, Dest)>,
    pub transition: Transition,
    /// the program was saved in the editor while on air: loaded again once it is back on preview
    pub pgm_stale: bool,
    /// see MeView::reloaded
    pub reloaded_at: Option<Instant>,
    /// render scales already asked for, per scene (a load that fails is not tried again every frame)
    pub(super) rescaled: HashSet<(SceneId, RenderScale)>,
}

impl Program {
    pub fn new(rate: TransitionRate) -> Program {
        Program {
            pgm: None,
            pvw: None,
            restart_copy: RestartCopy::default(),
            loading: vec![],
            transition: Transition::new(rate),
            pgm_stale: false,
            reloaded_at: None,
            rescaled: HashSet::new(),
        }
    }

    /// Loading something for the preview (which automix waits for).
    pub fn cueing(&self) -> bool {
        self.loading.iter().any(|(_, d)| matches!(d, Dest::Pvw { .. }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_load_replaces_one_for_the_same_place() {
        assert!(Dest::Pvw { reloaded: true }.same_place(Dest::Pvw { reloaded: false }));
        assert!(Dest::Dsk(1).same_place(Dest::Dsk(1)));
        assert!(!Dest::Dsk(1).same_place(Dest::Dsk(2)));
        assert!(!Dest::Pgm.same_place(Dest::RestartCopy));
    }
}
