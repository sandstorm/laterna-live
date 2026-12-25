//! Automix: an ME that runs itself. It is an operator as the APC is one: it looks at what the ME shows and sends it commands
//! (laterna-show-mixing's `MeAutomix`, one per ME). It is asked once a round of the loop.

use std::time::Instant;

use laterna_core::show::catalog::Scene;
use laterna_core::show::state::Row;
use laterna_show_mixing::{Automix, MeAutomix, MeSees};
use laterna_show_types::ids::{MeId, MeName};

use crate::me::Cmd;
use super::desk::Desk;

/// The automix of the ME `name`, just started: on with `settings`, or off (None).
pub(super) fn new_automix(name: &MeName, settings: Option<Automix>) -> MeAutomix {
    let mut automix = MeAutomix::new(format!("{}{:?}", name, Instant::now()));
    automix.set(settings, false);
    log_settings(name, settings, false);
    automix
}

/// `off`: that it is off is worth a line too.
fn log_settings(name: &MeName, settings: Option<Automix>, off: bool) {
    match settings {
        Some(settings) => log::info!("{}: automix {}", name, serde_json::to_string(&settings).unwrap_or_default()),
        None if off => log::info!("{}: automix off", name),
        None => {}
    }
}

impl Desk {
    /// Automix of ME `me` on with these settings, or off (None).
    pub(super) fn set_automix(&mut self, me: MeId, settings: Option<Automix>) {
        let Some(slot) = self.mes.get_mut(me.index()) else { return };
        let Some(handle) = &slot.me else { return };
        slot.automix.set(settings, handle.view().preview.is_some());
        log_settings(&handle.name, settings, true);
    }

    /// The MEs that run themselves: what is due now.
    pub(super) fn run_automix(&mut self) {
        let (now, secs) = (self.beat.now(), self.clock.clock().seconds().0);
        let (scenes, per_frame, timelines) = (self.catalog.scenes(), self.state.per_frame(), self.playing_timelines.get());
        let sources = &self.sources;
        for slot in &mut self.mes {
            let Some(me) = slot.me.as_ref().filter(|_| slot.automix.settings().is_some()) else { continue };
            let view = me.view();
            let (program, preview) = (view.program.as_ref().map(|on| &on.scene), view.preview.as_ref().map(|on| &on.scene));
            let timeline = [program, preview].into_iter().flatten().any(|scene| timelines.get(scene).is_some());
            let sees = MeSees { beat: now.beat, secs, hits: now.hits[0].0, program, preview, loading: &view.loading, busy: view.transition_position.is_some(), timeline };
            // the scenes (no timeline) with a PVW button on this ME that automix may pick
            let may = |scene: &&Scene| !sources.is_timeline(scene) && per_frame.automix(&scene.id).0 && per_frame.visible(&me.name, Row::Pvw, &scene.id);
            if let Some(command) = slot.automix.step(sees, || scenes.iter().filter(may).map(|scene| scene.id.clone()).collect()) {
                me.send(Cmd::Me(command));
            }
        }
    }
}
