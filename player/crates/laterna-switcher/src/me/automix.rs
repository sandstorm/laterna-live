//! Automix: an ME that runs itself, on the beat. It cues another background, takes it on the one of every n-th beat (a CUT, every
//! other time an AUTO that ends there), and at once when the bass comes back after a break. Without a tempo it counts as if
//! at 120 BPM. This is only when to do what; the ME picks the background and does it.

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    /// another background to preview
    Cue,
    Cut,
    Auto,
}

/// A break: no bass for this many beats. The background on air stays at least as long.
const BREAK: f64 = 4.0;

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

    pub fn step(&mut self, s: Sees) -> Option<Move> {
        let (beat, bpm) = s.beat.unwrap_or((s.secs * 2.0, 120.0));
        let last = std::mem::replace(&mut self.beat, beat);
        if !((-0.5..2.0).contains(&(beat - last))) {
            // the first time, or the count jumped (a tempo came or went, "1 = now"): from here on
            self.stretch = self.stretch_of(beat);
            self.taken = if self.takes == 0 { f64::NEG_INFINITY } else { beat };
            self.hit = None;
            self.hits = s.hits;
            return None;
        }
        let on_beat = beat.floor() > last.floor();
        let mut drop = false;
        if s.hits != self.hits {
            drop = self.hit.is_some_and(|h| beat - h >= BREAK);
            self.hits = s.hits;
            self.hit = Some(beat);
        }
        if s.busy {
            return None;
        }
        // (the background that went off stays on preview for a moment: an operator may want it back)
        if !self.cued && beat - self.taken >= 2.0 {
            self.cued = true;
            return Some(Move::Cue);
        }
        if !self.cued || !s.ready {
            return None;
        }
        let lead = s.rate * bpm / 60.0;
        let fades = self.takes % 2 == 1 && s.rate > 0.0 && lead < self.every as f64 / 2.0;
        let (now, ahead) = (self.stretch_of(beat), self.stretch_of(beat + lead));
        if s.empty && on_beat || drop && beat - self.taken >= BREAK || !fades && now > self.stretch && on_beat {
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
            Some(m) => m.set_every(every),
            None => self.automix = Some(Automix::new(every, self.program.pvw.is_some())),
        }
        log::info!("{}: {}", self.name, if every == 0 { "automix off".to_string() } else { format!("automix: another background every {} beats", every) });
    }

    /// What automix does now, if it is on and it is time.
    pub(super) fn automix_step(&mut self) -> Option<laterna_core::api::command::MeCommand> {
        use laterna_core::api::command::{MeCommand, SceneId};
        let mut m = self.automix.take()?;
        let now = self.show.beat.now(self.show.beat.time());
        let p = &self.program;
        let other = p.pvw.as_ref().is_some_and(|v| p.pgm.as_ref().is_none_or(|g| g.name != v.name));
        let sees = Sees {
            beat: now.beat.map(|b| (b, now.bpm)),
            secs: self.started.elapsed().as_secs_f64(),
            hits: now.hits[0].0,
            ready: other && !p.cueing(),
            empty: p.pgm.is_none(),
            busy: p.transition.running(),
            rate: p.transition.rate(),
        };
        let act = match m.step(sees) {
            Some(Move::Cue) => self.another_background(m.takes).map(|i| MeCommand::Cue(SceneId(self.scenes[i].id.clone()))),
            Some(Move::Cut) => Some(MeCommand::Cut),
            Some(Move::Auto) => Some(MeCommand::Auto),
            None => None,
        };
        self.automix = Some(m);
        act
    }

    /// A random background for automix: one with a PVW button on this ME, none of the last few.
    fn another_background(&mut self, n: usize) -> Option<usize> {
        if let Some(p) = &self.program.pgm {
            self.recent.push_back(p.name.clone());
        }
        let mut of: Vec<usize> = self.show.state.read(|s| (0..self.scenes.len()).filter(|&i| s.visible(&self.name, "pvw", &self.scenes[i])).collect());
        while self.recent.len() > 4.min(of.len().saturating_sub(1)) {
            self.recent.pop_front();
        }
        of.retain(|&i| !self.recent.contains(&self.scenes[i].id));
        let seed = format!("{}{:?}", self.name, self.started);
        (!of.is_empty()).then(|| of[(crate::show::beat::chance(&seed, n as i64) * of.len() as f64) as usize])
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
