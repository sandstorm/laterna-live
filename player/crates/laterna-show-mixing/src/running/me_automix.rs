//! Automix of an ME (`MeAutomix`): on or off, when it cues and takes (`Automixer`), which background it cues next (none of
//! the last few), and how it steps back for the operator. It is an operator itself: it looks at what the ME shows and sends
//! it `MeCommand`s. The ME does not know it.

use std::collections::VecDeque;

use laterna_show_types::chance::chance;
use laterna_show_types::ids::SceneId;

use super::automixer::{Automixer, Move, Sees};
use crate::api::MeCommand;
use crate::settings::Automix;

/// What automix sees now: the beat, and what the ME shows (its view may be a moment old).
#[derive(Clone, Copy)]
pub struct MeSees<'a> {
    /// the beat count (None: there is no tempo)
    pub beat: Option<f64>,
    /// seconds, going on steadily
    pub secs: f64,
    /// the hits in the bass so far
    pub hits: i64,
    pub program: Option<&'a SceneId>,
    pub preview: Option<&'a SceneId>,
    /// the scenes the ME is loading
    pub loading: &'a [SceneId],
    /// a transition is running
    pub busy: bool,
    /// a timeline is on program or preview
    pub timeline: bool,
}

/// The ME's automix: when to cue and take, and the backgrounds it had last.
pub struct MeAutomix {
    /// its random draws: the same for the same seed
    seed: String,
    /// When to cue and take. None: automix is off.
    automixer: Option<Automixer>,
    /// The backgrounds that were on program when automix cued the last ones, oldest first: the next pick is none of
    /// them. At most 4 (fewer when there are fewer to pick from); kept while automix is off.
    recent: VecDeque<SceneId>,
    /// The scene last cued (by whom ever) and when (`MeSees::secs`), until it is on preview: what is there before is the old
    /// one, not to be taken.
    coming: Option<(SceneId, f64)>,
    /// `MeSees::secs` as last seen
    secs: f64,
}

/// A scene cued that neither loads nor is on preview after this long (seconds) does not come: it failed.
const FAILED: f64 = 1.0;

impl MeAutomix {
    /// Off.
    pub fn new(seed: String) -> MeAutomix {
        MeAutomix { seed, automixer: None, recent: VecDeque::new(), coming: None, secs: 0.0 }
    }

    /// Its settings, None while it is off.
    pub fn settings(&self) -> Option<Automix> {
        self.automixer.as_ref().map(Automixer::settings)
    }

    /// On with these settings, or off (None). `cued`: something is on preview already, which it takes first.
    pub fn set(&mut self, settings: Option<Automix>, cued: bool) {
        match (&mut self.automixer, settings) {
            (_, None) => self.automixer = None,
            (Some(automixer), Some(settings)) => automixer.set(settings),
            (None, Some(settings)) => self.automixer = Some(Automixer::new(settings, format!("{} automix", self.seed), cued)),
        }
    }

    /// The operator's command `command`: automix steps back while the operator takes or cues.
    pub fn operator(&mut self, command: &MeCommand) {
        let Some(automixer) = &mut self.automixer else { return };
        match command {
            MeCommand::Cut | MeCommand::Auto | MeCommand::Program { .. } => automixer.operator_took(),
            MeCommand::Cue { scene } => {
                automixer.operator_cued();
                self.coming = Some((scene.clone(), self.secs));
            }
            _ => {}
        }
    }

    /// What it asks of the ME now, if it is on and it is time. It waits while a timeline is on program or preview: the
    /// operator takes that. `backgrounds`: those it may pick.
    pub fn step(&mut self, sees: MeSees, backgrounds: impl FnOnce() -> Vec<SceneId>) -> Option<MeCommand> {
        self.secs = sees.secs;
        if sees.timeline {
            return None;
        }
        let automixer = self.automixer.as_mut()?;
        self.coming.take_if(|(scene, cued)| sees.preview == Some(scene) || (!sees.loading.contains(scene) && sees.secs - *cued > FAILED));
        let ready = sees.preview.is_some() && sees.preview != sees.program && self.coming.is_none();
        match automixer.step(Sees { beat: sees.beat, secs: sees.secs, hits: sees.hits, ready, empty: sees.program.is_none(), busy: sees.busy })? {
            Move::Cue => {
                let takes = automixer.takes();
                let scene = self.another_background(sees.program, backgrounds(), takes)?;
                self.coming = Some((scene.clone(), sees.secs));
                Some(MeCommand::Cue { scene })
            }
            Move::Cut => Some(MeCommand::Cut),
            Move::Auto => Some(MeCommand::Auto),
        }
    }

    /// A random one of `choices`, none of the last few. `takes`: automix's takes so far, so that each pick is another draw.
    fn another_background(&mut self, program: Option<&SceneId>, mut choices: Vec<SceneId>, takes: usize) -> Option<SceneId> {
        self.recent.extend(program.cloned());
        while self.recent.len() > 4.min(choices.len().saturating_sub(1)) {
            self.recent.pop_front();
        }
        choices.retain(|scene| !self.recent.contains(scene));
        let drawn = (chance(&self.seed, takes as i64) * choices.len() as f64) as usize;
        (!choices.is_empty()).then(|| choices.swap_remove(drawn))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Take;

    fn scenes(names: &[&str]) -> Vec<SceneId> {
        names.iter().map(|name| SceneId::from(*name)).collect()
    }

    /// Automix every 4 beats with CUTs for `beats` at 120 BPM: what came on program, in order.
    fn plays(automix: &mut MeAutomix, backgrounds: &[SceneId], beats: f64) -> Vec<SceneId> {
        let (mut program, mut preview, mut played) = (None::<SceneId>, None::<SceneId>, vec![]);
        for frame in 0..(beats * 25.0) as i64 {
            let beat = frame as f64 / 25.0;
            let sees = MeSees { beat: Some(beat), secs: beat / 2.0, hits: beat as i64, program: program.as_ref(), preview: preview.as_ref(), loading: &[], busy: false, timeline: false };
            match automix.step(sees, || backgrounds.to_vec()) {
                Some(MeCommand::Cue { scene }) => preview = Some(scene),
                Some(MeCommand::Cut) => {
                    std::mem::swap(&mut program, &mut preview);
                    played.extend(program.clone());
                }
                Some(other) => panic!("{:?}", other),
                None => {}
            }
        }
        played
    }

    fn on() -> MeAutomix {
        let mut automix = MeAutomix::new("LED".into());
        automix.set(Some(Automix { gap: "4".parse().unwrap(), take: Take::Cut }), false);
        automix
    }

    #[test]
    fn none_of_the_last_four() {
        let all = scenes(&["a", "b", "c", "d", "e", "f"]);
        let played = plays(&mut on(), &all, 200.0);
        assert!(played.len() > 30, "{:?}", played);
        assert!(played.windows(5).all(|five| (1..5).all(|k| !five[..k].contains(&five[k]))), "{:?}", played);
        let two = plays(&mut on(), &scenes(&["a", "b"]), 40.0);
        assert!(two.len() > 5 && two.windows(2).all(|pair| pair[0] != pair[1]), "with two it goes back and forth: {:?}", two);
        assert!(plays(&mut on(), &[], 40.0).is_empty(), "nothing to pick");
    }

    /// It sees the ME a moment late: what was on preview before a cue is not taken, however long the new one loads; one that
    /// fails is not waited for.
    #[test]
    fn it_takes_what_was_cued() {
        let (on_air, old, new, loading) = (SceneId::from("on air"), SceneId::from("old"), SceneId::from("new"), scenes(&["new"]));
        // from beat 1 on, "old" on preview and "new" just cued: whether it takes within four seconds
        let takes = |preview: &SceneId, loading: &[SceneId]| {
            let mut automix = on();
            automix.operator(&MeCommand::Cue { scene: new.clone() });
            (25..225).any(|frame| {
                let beat = frame as f64 / 25.0;
                let sees = MeSees { beat: Some(beat), secs: beat / 2.0, hits: 0, program: Some(&on_air), preview: Some(preview), loading, busy: false, timeline: false };
                automix.step(sees, Vec::new) == Some(MeCommand::Cut)
            })
        };
        assert!(!takes(&old, &loading), "it loads still");
        assert!(takes(&new, &loading), "it is there");
        assert!(takes(&old, &[]), "it failed");
    }

    #[test]
    fn it_waits_for_a_timeline_and_when_off() {
        let mut automix = on();
        let backgrounds = scenes(&["a", "b"]);
        let cues = |automix: &mut MeAutomix, timeline: bool| {
            (0..1000).any(|frame| {
                let beat = frame as f64 / 25.0;
                let sees = MeSees { beat: Some(beat), secs: beat / 2.0, hits: 0, program: Some(&backgrounds[0]), preview: None, loading: &[], busy: false, timeline };
                automix.step(sees, || backgrounds.clone()).is_some()
            })
        };
        assert!(!cues(&mut automix, true), "the operator takes a timeline");
        assert!(cues(&mut automix, false));
        automix.set(None, false);
        assert!(!cues(&mut automix, false) && automix.settings().is_none());
    }
}
