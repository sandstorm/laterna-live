//! Automix: an ME that runs itself, on the beat. It cues another background and takes it on the beat once its gap
//! (`laterna_core::show::automix::Gap`) is over, with a CUT or an AUTO that starts there (`Take`); and at once when
//! the bass comes back after a break. Without a tempo it counts as if at 120 BPM. `Automixer` is only when to do
//! what; the ME picks the background and does it.

use laterna_core::show::automix::{Automix, Take};

use crate::show::beat::chance;

/// What the mixer sees now.
#[derive(Clone, Copy)]
pub struct Sees {
    /// the beat and the tempo (None: there is none)
    pub beat: Option<(f64, f64)>,
    /// seconds, going on steadily
    pub secs: f64,
    /// the hits in the bass so far
    pub hits: i64,
    /// something other than the program is ready on preview
    pub ready: bool,
    /// nothing is on air
    pub empty: bool,
    /// an AUTO is running
    pub busy: bool,
}

/// What automix does next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    /// another background to preview
    Cue,
    Cut,
    Auto,
}

/// A break: no bass for this many beats. The background on air stays at least as long.
const BREAK: f64 = 4.0;

/// When automix cues and takes.
pub struct Automixer {
    settings: Automix,
    /// its random draws (gaps, CUT or AUTO): the same for the same seed
    seed: String,
    draws: i64,
    /// the last beat seen
    beat: f64,
    /// the beat of the next take
    next: f64,
    /// the beat of the last take
    taken: f64,
    /// preview has the next background
    cued: bool,
    hits: i64,
    /// the beat of the last hit
    hit: Option<f64>,
    takes: usize,
}

impl Automixer {
    pub fn new(settings: Automix, seed: String, cued: bool) -> Automixer {
        Automixer { settings, seed, draws: 0, beat: f64::NAN, next: f64::INFINITY, taken: f64::NEG_INFINITY, cued, hits: 0, hit: None, takes: 0 }
    }

    pub fn settings(&self) -> Automix {
        self.settings
    }

    /// Other settings from now on (the gap after the next take is drawn from them).
    pub fn set(&mut self, settings: Automix) {
        self.settings = settings;
    }

    /// Takes so far.
    pub fn takes(&self) -> usize {
        self.takes
    }

    /// The next random number, 0..1.
    fn draw(&mut self) -> f64 {
        self.draws += 1;
        chance(&self.seed, self.draws)
    }

    /// Beats until the take after this one.
    fn gap(&mut self) -> f64 {
        let chance = self.draw();
        self.settings.gap.length(chance).beats() as f64
    }

    /// A CUT or an AUTO, as the settings say.
    fn take(&mut self) -> Move {
        let cut = match self.settings.take {
            Take::Cut => true,
            Take::Auto => false,
            Take::Random => self.draw() < 0.5,
        };
        if cut { Move::Cut } else { Move::Auto }
    }

    /// The operator put something on preview: that is next.
    pub fn operator_cued(&mut self) {
        self.cued = true;
    }

    /// The operator took something: it stays its time.
    pub fn operator_took(&mut self) {
        self.took(self.beat.round());
    }

    fn took(&mut self, at: f64) {
        self.next = at + self.gap();
        self.taken = at;
        self.cued = false;
        self.takes += 1;
    }

    /// What to do at this frame, given what the mixer sees.
    pub fn step(&mut self, sees: Sees) -> Option<Move> {
        let beat = sees.beat.map_or(sees.secs * 2.0, |(beat, _)| beat);
        let last = std::mem::replace(&mut self.beat, beat);
        if !((-0.5..2.0).contains(&(beat - last))) {
            // the first time, or the count jumped (a tempo came or went, "1 = now"): on the gap's grid from here on
            let gap = self.gap();
            self.next = ((beat / gap).floor() + 1.0) * gap;
            self.taken = if self.takes == 0 { f64::NEG_INFINITY } else { beat };
            self.hit = None;
            self.hits = sees.hits;
            return None;
        }
        let on_beat = beat.floor() > last.floor();
        let mut bass_back = false;
        if sees.hits != self.hits {
            bass_back = self.hit.is_some_and(|hit| beat - hit >= BREAK);
            self.hits = sees.hits;
            self.hit = Some(beat);
        }
        if sees.busy {
            return None;
        }
        // (the background that went off stays on preview for a moment, up to two beats: an operator may want it back)
        if !self.cued && beat - self.taken >= (self.next - self.taken).min(4.0) / 2.0 {
            self.cued = true;
            return Some(Move::Cue);
        }
        if !self.cued || !sees.ready || !on_beat {
            return None;
        }
        let at = beat.floor();
        if sees.empty {
            self.took(at);
            return Some(Move::Cut);
        }
        let after_break = bass_back && beat - self.taken >= BREAK;
        if after_break || at >= self.next {
            let take = self.take();
            self.took(at);
            return Some(take);
        }
        None
    }
}

impl super::me::Me {
    /// Automix on with these settings, or off (None).
    pub(super) fn set_automix(&mut self, settings: Option<Automix>) {
        match (&mut self.automix, settings) {
            (_, None) => self.automix = None,
            (Some(automix), Some(settings)) => automix.set(settings),
            (None, Some(settings)) => self.automix = Some(Automixer::new(settings, format!("{} automix {:?}", self.name, self.started), self.program.pvw.is_some())),
        }
        match settings {
            Some(settings) => log::info!("{}: automix {}", self.name, serde_json::to_string(&settings).unwrap_or_default()),
            None => log::info!("{}: automix off", self.name),
        }
    }

    /// What automix does now, if it is on and it is time.
    pub(super) fn automix_step(&mut self) -> Option<laterna_core::api::command::MeCommand> {
        use laterna_core::api::command::{MeCommand, SceneId};
        let mut automix = self.automix.take()?;
        let now = self.show.beat.now(self.show.beat.time());
        let program = &self.program;
        let other_on_preview = program.pvw.as_ref().is_some_and(|pvw| program.pgm.as_ref().is_none_or(|pgm| pgm.name != pvw.name));
        let sees = Sees {
            beat: now.beat.map(|beat| (beat, now.bpm)),
            secs: self.started.elapsed().as_secs_f64(),
            hits: now.hits[0].0,
            ready: other_on_preview && !program.cueing(),
            empty: program.pgm.is_none(),
            busy: program.transition.running(),
        };
        let command = match automix.step(sees) {
            Some(Move::Cue) => self.another_background(automix.takes()).map(|index| MeCommand::Cue(SceneId(self.scenes[index].id.clone()))),
            Some(Move::Cut) => Some(MeCommand::Cut),
            Some(Move::Auto) => Some(MeCommand::Auto),
            None => None,
        };
        self.automix = Some(automix);
        command
    }

    /// A random background for automix: one with a PVW button on this ME, none of the last few.
    /// `takes`: automix's takes so far, so that each pick is another draw.
    fn another_background(&mut self, takes: usize) -> Option<usize> {
        if let Some(pgm) = &self.program.pgm {
            self.recent.push_back(pgm.name.clone());
        }
        let mut choices: Vec<usize> = self.show.state.read(|state| (0..self.scenes.len()).filter(|&index| state.visible(&self.name, "pvw", &self.scenes[index])).collect());
        while self.recent.len() > 4.min(choices.len().saturating_sub(1)) {
            self.recent.pop_front();
        }
        choices.retain(|&index| !self.recent.contains(&self.scenes[index].id));
        let seed = format!("{}{:?}", self.name, self.started);
        (!choices.is_empty()).then(|| choices[(crate::show::beat::chance(&seed, takes as i64) * choices.len() as f64) as usize])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::show::automix::Gap;

    fn automix(gap: &str, take: Take) -> Automix {
        Automix { gap: gap.parse().unwrap(), take }
    }

    /// 50 frames a second at `bpm`, a kick on each beat but for those in `quiet`: (beat, move) of what it does.
    fn run(a: &mut Automixer, beats: std::ops::Range<f64>, bpm: f64, quiet: std::ops::Range<f64>) -> Vec<(f64, Move)> {
        let mut out = vec![];
        let (mut t, mut hits, mut last) = (beats.start * 60.0 / bpm, 0, beats.start.floor());
        loop {
            let b = t * bpm / 60.0;
            if b >= beats.end {
                return out;
            }
            if b.floor() > last && !quiet.contains(&b) {
                hits += 1;
            }
            last = b.floor();
            if let Some(m) = a.step(Sees { beat: Some((b, bpm)), secs: t, hits, ready: true, empty: false, busy: false }) {
                out.push((b, m));
            }
            t += 0.02;
        }
    }

    fn takes(moves: Vec<(f64, Move)>) -> Vec<(f64, Move)> {
        moves.into_iter().filter(|m| m.1 != Move::Cue).collect()
    }

    #[test]
    fn takes_on_the_beat_after_each_gap() {
        for (take, kind) in [(Take::Cut, Move::Cut), (Take::Auto, Move::Auto)] {
            let mut a = Automixer::new(automix("16", take), "a".into(), true);
            let taken = takes(run(&mut a, 3.0..66.0, 120.0, 0.0..0.0));
            assert!(taken.iter().all(|t| t.1 == kind), "{:?}", taken);
            for ((b, _), at) in taken.iter().zip([16.0, 32.0, 48.0, 64.0]) {
                assert!((b - at).abs() < 0.06, "{} instead of {} (an AUTO starts on the beat)", b, at);
            }
            assert_eq!(taken.len(), 4);
        }
    }

    #[test]
    fn random_gaps_and_takes_are_drawn_for_each_take() {
        let mixed = |seed: &str| {
            let mut a = Automixer::new(automix("2-16", Take::Random), seed.into(), true);
            takes(run(&mut a, 1.0..600.0, 120.0, 0.0..0.0))
        };
        let taken = mixed("seed");
        let gaps: Vec<f64> = taken.windows(2).map(|w| (w[1].0 - w[0].0).round()).collect();
        assert!(gaps.iter().all(|g| [2.0, 4.0, 8.0, 12.0, 16.0].contains(g)), "{:?}", gaps);
        for length in [2.0, 4.0, 8.0, 12.0, 16.0] {
            assert!(gaps.contains(&length), "{} beats drawn too: {:?}", length, gaps);
        }
        assert!(taken.iter().any(|t| t.1 == Move::Cut) && taken.iter().any(|t| t.1 == Move::Auto), "CUT and AUTO");
        assert_eq!(mixed("seed"), taken, "the same seed, the same show");
        assert_ne!(mixed("other"), taken);
        assert_eq!(Gap::Every("8".parse().unwrap()).lengths().len(), 1);
    }

    #[test]
    fn takes_at_once_after_a_break() {
        let mut a = Automixer::new(automix("32", Take::Cut), "a".into(), true);
        let taken = takes(run(&mut a, 1.0..20.0, 128.0, 5.0..12.9));
        assert_eq!(taken.len(), 1);
        assert!((taken[0].0 - 13.0).abs() < 0.06, "{:?}", taken);
    }

    #[test]
    fn the_operator_is_first() {
        let mut a = Automixer::new(automix("16", Take::Cut), "a".into(), true);
        run(&mut a, 1.0..15.0, 120.0, 0.0..0.0);
        a.operator_took();
        a.operator_cued();
        assert!(run(&mut a, 15.0..29.0, 120.0, 0.0..0.0).is_empty(), "theirs stays its gap, and what they cued on preview");
        // waits for what loads, then goes on the next beat
        let mut b = Automixer::new(automix("4", Take::Cut), "b".into(), true);
        let mut s = Sees { beat: Some((3.9, 120.0)), secs: 0.0, hits: 0, ready: false, empty: false, busy: false };
        let mut at = |b: &mut Automixer, beat: f64, ready: bool| {
            (s.beat, s.ready) = (Some((beat, 120.0)), ready);
            b.step(s)
        };
        assert_eq!(at(&mut b, 3.9, false), None);
        assert_eq!(at(&mut b, 4.0, false), None);
        assert_eq!(at(&mut b, 4.5, true), None);
        assert_eq!(at(&mut b, 5.01, true), Some(Move::Cut));
    }
}
