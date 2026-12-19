//! Automix: an ME that runs itself, on the beat. It cues another background, takes it on the one of every n-th beat
//! (a CUT, every other time an AUTO that ends there), and at once when the bass comes back after a break. Without a
//! tempo it counts as if at 120 BPM. `Automix` is only when to do what; the ME picks the background and does it.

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
    /// the AUTO's seconds
    pub rate: f64,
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
pub struct Automix {
    /// beats between two takes
    every: u16,
    /// the last beat seen
    beat: f64,
    /// the stretch of `every` beats up to which there is a background
    stretch: i64,
    /// the beat of the last take
    taken: f64,
    /// preview has the next background
    cued: bool,
    hits: i64,
    /// the beat of the last hit
    hit: Option<f64>,
    takes: usize,
}

impl Automix {
    pub fn new(every: u16, cued: bool) -> Automix {
        Automix { every: every.max(1), beat: f64::NAN, stretch: 0, taken: f64::NEG_INFINITY, cued, hits: 0, hit: None, takes: 0 }
    }

    /// Beats between two takes.
    pub fn every(&self) -> u16 {
        self.every
    }

    /// Another background every `every` beats from now on (at least 1).
    pub fn set_every(&mut self, every: u16) {
        self.every = every.max(1);
    }

    fn stretch_of(&self, beat: f64) -> i64 {
        (beat / self.every as f64).floor() as i64
    }

    /// The operator put something on preview: that is next.
    pub fn operator_cued(&mut self) {
        self.cued = true;
    }

    /// The operator took something: it stays its time.
    pub fn operator_took(&mut self) {
        self.took(self.stretch_of(self.beat));
    }

    fn took(&mut self, stretch: i64) {
        // shortly before a one: it stays over that one
        let left = (stretch + 1) as f64 * self.every as f64 - self.beat;
        self.stretch = if left < self.every as f64 / 2.0 { stretch + 1 } else { stretch };
        self.taken = self.beat;
        self.cued = false;
        self.takes += 1;
    }

    /// What to do at this frame, given what the mixer sees.
    pub fn step(&mut self, sees: Sees) -> Option<Move> {
        let (beat, bpm) = sees.beat.unwrap_or((sees.secs * 2.0, 120.0));
        let last = std::mem::replace(&mut self.beat, beat);
        if !((-0.5..2.0).contains(&(beat - last))) {
            // the first time, or the count jumped (a tempo came or went, "1 = now"): from here on
            self.stretch = self.stretch_of(beat);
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
        // (the background that went off stays on preview for a moment: an operator may want it back)
        if !self.cued && beat - self.taken >= 2.0 {
            self.cued = true;
            return Some(Move::Cue);
        }
        if !self.cued || !sees.ready {
            return None;
        }
        // an AUTO starts this many beats before the one it ends on
        let lead = sees.rate * bpm / 60.0;
        let fades = self.takes % 2 == 1 && sees.rate > 0.0 && lead < self.every as f64 / 2.0;
        let (now, ahead) = (self.stretch_of(beat), self.stretch_of(beat + lead));
        let fill_black = sees.empty && on_beat;
        let after_break = bass_back && beat - self.taken >= BREAK;
        let cut_on_the_one = !fades && now > self.stretch && on_beat;
        if fill_black || after_break || cut_on_the_one {
            self.took(now);
            Some(Move::Cut)
        } else if fades && ahead > self.stretch {
            self.took(ahead);
            Some(Move::Auto)
        } else {
            None
        }
    }
}

/// Beats between two takes, unless chosen.
pub const BEATS: u16 = 16;

impl super::me::Me {
    /// Automix on (every so many beats), off (0), or toggled (None).
    pub(super) fn set_automix(&mut self, every: Option<u16>) {
        let every = every.unwrap_or(if self.automix.is_some() { 0 } else { BEATS });
        match &mut self.automix {
            _ if every == 0 => self.automix = None,
            Some(automix) => automix.set_every(every),
            None => self.automix = Some(Automix::new(every, self.program.pvw.is_some())),
        }
        log::info!("{}: {}", self.name, if every == 0 { "automix off".to_string() } else { format!("automix: another background every {} beats", every) });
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
            rate: program.transition.rate().secs(),
        };
        let command = match automix.step(sees) {
            Some(Move::Cue) => self.another_background(automix.takes).map(|index| MeCommand::Cue(SceneId(self.scenes[index].id.clone()))),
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

    /// 50 frames a second at `bpm`, a kick on each beat but for those in `quiet`: (beat, move) of what it does.
    fn run(a: &mut Automix, beats: std::ops::Range<f64>, bpm: f64, quiet: std::ops::Range<f64>) -> Vec<(f64, Move)> {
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
            if let Some(m) = a.step(Sees { beat: Some((b, bpm)), secs: t, hits, ready: true, empty: false, busy: false, rate: 1.0 }) {
                out.push((b, m));
            }
            t += 0.02;
        }
    }

    #[test]
    fn every_is_at_least_one_beat() {
        let mut a = Automix::new(0, false);
        assert_eq!(a.every(), 1);
        a.set_every(8);
        assert_eq!(a.every(), 8);
        a.set_every(0);
        assert_eq!(a.every(), 1, "as new has it");
    }

    #[test]
    fn takes_on_the_one() {
        let mut a = Automix::new(16, true);
        let takes: Vec<_> = run(&mut a, 3.0..66.0, 120.0, 0.0..0.0).into_iter().filter(|m| m.1 != Move::Cue).collect();
        assert_eq!(takes.iter().map(|t| t.1).collect::<Vec<_>>(), [Move::Cut, Move::Auto, Move::Cut, Move::Auto]);
        // the AUTOs (1 s: two beats) end there
        for ((b, _), at) in takes.iter().zip([16.0, 30.0, 48.0, 62.0]) {
            assert!((b - at).abs() < 0.06, "{} instead of {}", b, at);
        }
    }

    #[test]
    fn takes_at_once_after_a_break() {
        let mut a = Automix::new(32, true);
        let takes: Vec<_> = run(&mut a, 1.0..20.0, 128.0, 5.0..12.9).into_iter().filter(|m| m.1 == Move::Cut).collect();
        assert_eq!(takes.len(), 1);
        assert!((takes[0].0 - 13.0).abs() < 0.06, "{:?}", takes);
    }

    #[test]
    fn the_operator_is_first() {
        let mut a = Automix::new(16, true);
        run(&mut a, 1.0..15.0, 120.0, 0.0..0.0);
        a.operator_took();
        a.operator_cued();
        assert!(run(&mut a, 15.0..29.0, 120.0, 0.0..0.0).is_empty(), "theirs stays over the next one, and what they cued on preview");
        // waits for what loads, then goes on the next beat
        let mut b = Automix::new(4, true);
        let mut s = Sees { beat: Some((3.9, 120.0)), secs: 0.0, hits: 0, ready: false, empty: false, busy: false, rate: 0.0 };
        let mut at = |b: &mut Automix, beat: f64, ready: bool| {
            (s.beat, s.ready) = (Some((beat, 120.0)), ready);
            b.step(s)
        };
        assert_eq!(at(&mut b, 3.9, false), None);
        assert_eq!(at(&mut b, 4.0, false), None);
        assert_eq!(at(&mut b, 4.5, true), None);
        assert_eq!(at(&mut b, 5.01, true), Some(Move::Cut));
    }
}
