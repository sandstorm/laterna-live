//! Automix in the ME: on or off, the operator's takes and cues told to it, the background it cues next (none of the
//! last few).

use std::collections::VecDeque;

use laterna_core::api::command::{MeCommand, SceneId};
use laterna_core::show::automix::Automix;
use laterna_core::show::state::Row;

use super::automix::{Automixer, Move, Sees};
use super::me::Me;

/// The ME's automix: when to cue and take, and the backgrounds it had last.
#[derive(Default)]
pub(super) struct MeAutomix {
    /// When to cue and take. `None`: automix is off. Made when it goes on (`set_automix`), dropped when it goes off.
    automixer: Option<Automixer>,
    /// The backgrounds that were on program when automix cued the last ones, oldest first: the next pick is none of
    /// them. At most 4 (fewer when there are fewer to pick from); kept while automix is off.
    recent: VecDeque<String>,
}

impl MeAutomix {
    /// Its settings, `None` while it is off (for the view).
    pub(super) fn settings(&self) -> Option<Automix> {
        self.automixer.as_ref().map(Automixer::settings)
    }

    /// The operator's command `command`: automix steps back while the operator takes or cues.
    pub(super) fn operator(&mut self, command: &MeCommand) {
        let Some(automixer) = &mut self.automixer else { return };
        match command {
            MeCommand::Cut | MeCommand::Auto | MeCommand::Program { .. } => automixer.operator_took(),
            MeCommand::Cue { .. } => automixer.operator_cued(),
            _ => {}
        }
    }
}

impl Me {
    /// Automix on with these settings, or off (None).
    pub(super) fn set_automix(&mut self, settings: Option<Automix>) {
        match (&mut self.automix.automixer, settings) {
            (_, None) => self.automix.automixer = None,
            (Some(automixer), Some(settings)) => automixer.set(settings),
            (None, Some(settings)) => {
                self.automix.automixer = Some(Automixer::new(settings, format!("{} automix {:?}", self.name, self.age.started_at), self.program.pvw.is_some()))
            }
        }
        match settings {
            Some(settings) => log::info!("{}: automix {}", self.name, serde_json::to_string(&settings).unwrap_or_default()),
            None => log::info!("{}: automix off", self.name),
        }
    }

    /// What automix does now, if it is on and it is time. It waits while a timeline is on program or preview: the
    /// operator takes that.
    pub(super) fn automix_step(&mut self) -> Option<MeCommand> {
        let timelines = &self.show.parts.timelines;
        if [&self.program.pgm, &self.program.pvw].into_iter().flatten().any(|source| timelines.get(&SceneId(source.name.clone())).is_some()) {
            return None;
        }
        let mut automixer = self.automix.automixer.take()?;
        let now = self.show.parts.beat.now(self.show.parts.beat.time());
        let program = &self.program;
        let other_on_preview = program.pvw.as_ref().is_some_and(|pvw| program.pgm.as_ref().is_none_or(|pgm| pgm.name != pvw.name));
        let sees = Sees {
            beat: now.beat,
            secs: self.age.started_at.elapsed().as_secs_f64(),
            hits: now.hits[0].0,
            ready: other_on_preview && !program.cueing(),
            empty: program.pgm.is_none(),
            busy: program.transition.running(),
        };
        let command = match automixer.step(sees) {
            Some(Move::Cue) => self.another_background(automixer.takes()).map(|index| MeCommand::Cue { scene: SceneId(self.show.scenes[index].id.clone()) }),
            Some(Move::Cut) => Some(MeCommand::Cut),
            Some(Move::Auto) => Some(MeCommand::Auto),
            None => None,
        };
        self.automix.automixer = Some(automixer);
        command
    }

    /// A random background for automix: a scene (no timeline) with a PVW button on this ME, that automix may pick, none
    /// of the last few.
    /// `takes`: automix's takes so far, so that each pick is another draw.
    fn another_background(&mut self, takes: usize) -> Option<usize> {
        let recent = &mut self.automix.recent;
        if let Some(pgm) = &self.program.pgm {
            recent.push_back(pgm.name.clone());
        }
        let scenes = &self.show.scenes;
        let per_frame = &self.show.per_frame;
        let mut choices: Vec<usize> = self.show.parts.state.read(|state| (0..scenes.len()).filter(|&index| !self.show.parts.sources.is_timeline(&scenes[index])).filter(|&index| per_frame.automix(&scenes[index].id).0 && state.visible(&self.name, Row::Pvw, &scenes[index].id)).collect());
        while recent.len() > 4.min(choices.len().saturating_sub(1)) {
            recent.pop_front();
        }
        choices.retain(|&index| !recent.contains(&scenes[index].id));
        let seed = format!("{}{:?}", self.name, self.age.started_at);
        (!choices.is_empty()).then(|| choices[(crate::show::beat::chance(&seed, takes as i64) * choices.len() as f64) as usize])
    }
}
