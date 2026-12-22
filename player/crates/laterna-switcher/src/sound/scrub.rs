//! `Scrub`: the editor's playhead as the monitor hears it while it is moved by hand, as in Resolve: a tape under a head. The page
//! says where the playhead is about every 20 ms (`ScrubMark`s); the sound follows a little behind, so that the way between two marks is
//! known. Slow is pitched down, fast up, backwards is backwards; standing, it fades out. A step (a frame, a beat, an arrow key) plays a
//! short snippet at the new place. Out come `Stretch`es: the ways of the read heads through the timeline in the next block, which
//! `tape` reads from the songs.

use std::collections::VecDeque;

/// Seconds the sound is behind the marks (besides the device's queue): the next mark is there by then.
pub(super) const FOLLOW: f64 = 0.025;
/// Marks further apart than this (s) are no movement: the playhead stood, then stepped.
const GAP: f64 = 0.12;
/// Faster than this (times as fast as it plays) is a jump, not a movement.
const FASTEST: f64 = 24.0;
/// After its last mark a movement goes on at its speed this long (s): a mark may come late.
const COASTS: f64 = 0.04;
/// Standing this long (s), the sound fades out.
pub(super) const STANDSTILL: f64 = 0.08;
/// A step's snippet (s): it comes in, then goes, without a click.
pub(super) const SNIPPET: f64 = 0.06;
const SNIPPET_IN: f64 = 0.003;
const SNIPPET_OUT: f64 = 0.015;
/// A head that gives way fades out in this (s); one that comes in fades in in it.
const LEAVE: f64 = 0.005;
/// Standing, the sound fades out in this (s).
const STAND_FADE: f64 = 0.02;
/// Tape has some weight (s): the steps between marks are not heard as steps of pitch.
const WEIGHT: f64 = 0.012;
/// A head beside the playhead closes the gap in about this (s).
const CATCH_UP: f64 = 0.03;
/// Older marks are let go (s).
const KEEP: f64 = 1.0;
/// A page whose marks come this much later than before (s) is another page, or its clock jumped.
const OTHER_CLOCK: f64 = 0.3;
/// How fast the delay of the marks is learned anew, a part per mark.
const LEARN: f64 = 0.01;
/// A block that would begin this far (s) from where the last one ended begins where it is asked to.
const OFF_THE_CLOCK: f64 = 0.05;
/// Otherwise it goes this part of the way there, a block at a time.
const TOWARDS_THE_CLOCK: f64 = 0.05;

/// Where an editor's playhead was (`at`, seconds of the timeline) at `moment` (seconds of the page's clock); `arrived`: seconds of the
/// sound's clock when it came.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct ScrubMark {
    pub(super) at: f64,
    pub(super) moment: f64,
    pub(super) arrived: f64,
}

/// A read head's way through the timeline in one block: from `from` to `to` (seconds of the timeline), its level going from `level.0`
/// to `level.1`. Its speed is the pitch.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Stretch {
    pub(super) from: f64,
    pub(super) to: f64,
    pub(super) level: (f32, f32),
}

#[derive(Clone, Copy, Debug)]
struct Mark {
    at: f64,
    /// seconds of the sound's clock
    when: f64,
    /// the playhead stood, or jumped, before it
    step: bool,
}

/// Where the playhead is at a moment.
#[derive(Clone, Copy, Debug)]
struct Place {
    at: f64,
    /// it moves, or moved less than `STANDSTILL` ago
    moving: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// goes with the playhead
    Follows,
    /// plays a step's snippet; seconds played
    Snippet(f64),
    /// fades out where it goes
    Leaves,
}

#[derive(Clone, Copy, Debug)]
struct Head {
    at: f64,
    speed: f64,
    level: f64,
    kind: Kind,
}

#[derive(Default)]
pub(super) struct Scrub {
    marks: VecDeque<Mark>,
    heads: Vec<Head>,
    /// the page's clock to the sound's: what is added to a moment (None: no mark yet)
    offset: Option<f64>,
    /// up to here (seconds of the sound's clock) the marks were heard (None: not yet)
    heard: Option<f64>,
}

impl Scrub {
    pub(super) fn mark(&mut self, mark: ScrubMark) {
        let delay = mark.arrived - mark.moment;
        let offset = match self.offset {
            Some(offset) if delay >= offset && delay < offset + OTHER_CLOCK => offset + (delay - offset) * LEARN,
            _ => delay,
        };
        self.offset = Some(offset);
        let when = mark.moment + offset;
        // (another page: what was before is not its way)
        if self.marks.back().is_some_and(|last| when < last.when) {
            self.marks.clear();
        }
        let step = self.marks.back().is_none_or(|last| {
            let apart = when - last.when;
            apart > GAP || (mark.at - last.at).abs() > FASTEST * apart.max(1e-3)
        });
        self.marks.push_back(Mark { at: mark.at, when, step });
        while self.marks.len() > 2 && self.marks.front().is_some_and(|first| first.when < when - KEEP) {
            self.marks.pop_front();
        }
    }

    /// Nothing is heard, and nothing will be until the next mark.
    pub(super) fn is_silent(&self) -> bool {
        self.heads.is_empty() && self.marks.back().is_none_or(|last| self.heard.is_some_and(|heard| last.when <= heard))
    }

    /// Everything forgotten: another timeline, or it plays.
    pub(super) fn reset(&mut self) {
        *self = Scrub { offset: self.offset, ..Scrub::default() };
    }

    /// The heads' ways in the next block, `dt` seconds long, which begins about at `near` (seconds of the sound's clock, `FOLLOW`
    /// behind). A device takes its queue in chunks, so `near` jitters: the blocks go on one after another, and only slowly towards it.
    pub(super) fn advance(&mut self, near: f64, dt: f64) -> Vec<Stretch> {
        let t = match self.heard {
            Some(heard) if (near - heard).abs() < OFF_THE_CLOCK => heard + (near - heard) * TOWARDS_THE_CLOCK,
            _ => near,
        };
        let end = t + dt;
        let new = |mark: &&Mark| self.heard.is_none_or(|heard| mark.when > heard) && mark.when <= end;
        let stepped = self.marks.iter().rev().filter(|mark| mark.step).find(new).map(|step| step.at);
        if let Some(at) = stepped {
            self.leave();
            self.heads.push(Head { at, speed: 1.0, level: 0.0, kind: Kind::Snippet(0.0) });
        }
        self.heard = Some(end);
        let (start, place) = (self.place(t), self.place(end));
        // (moving on from a step: the snippet gives way to the tape)
        if let Some(place) = place.filter(|place| place.moving) {
            self.follow(stepped.or(start.map(|start| start.at)).unwrap_or(place.at));
        }
        let way = start.zip(place);
        let stretches = self.heads.iter_mut().map(|head| head.go(way, dt)).collect();
        self.heads.retain(|head| !head.gone());
        stretches
    }

    /// A head that goes with the playhead, from `at` on; a snippet gives way to it.
    fn follow(&mut self, at: f64) {
        if self.heads.iter().any(|head| head.kind == Kind::Follows) {
            return;
        }
        self.leave();
        self.heads.push(Head { at, speed: 0.0, level: 0.0, kind: Kind::Follows });
    }

    fn leave(&mut self) {
        for head in &mut self.heads {
            head.kind = Kind::Leaves;
        }
    }

    /// Where the playhead is at `t` (None: no mark before it).
    fn place(&self, t: f64) -> Option<Place> {
        let i = self.marks.iter().rposition(|mark| mark.when <= t)?;
        let a = self.marks[i];
        let since_move = |t: f64| self.last_move(i).is_some_and(|moved| t - moved < STANDSTILL);
        match self.marks.get(i + 1).filter(|b| !b.step) {
            Some(b) => {
                let along = (t - a.when) / (b.when - a.when).max(1e-9);
                Some(Place { at: a.at + (b.at - a.at) * along, moving: b.at != a.at || since_move(t) })
            }
            None => {
                let before = (i > 0 && !a.step).then(|| self.marks[i - 1]);
                let speed = before.map_or(0.0, |before| (a.at - before.at) / (a.when - before.when).max(1e-9));
                Some(Place { at: a.at + speed * (t - a.when).min(COASTS), moving: since_move(t) })
            }
        }
    }

    /// When the playhead last moved, up to the `i`-th mark and since the last step (a step is no movement: its snippet is its sound).
    fn last_move(&self, i: usize) -> Option<f64> {
        let since_step = (1..=i).rev().map(|k| (self.marks[k - 1], self.marks[k])).take_while(|(_, b)| !b.step);
        since_step.filter(|(a, b)| a.at != b.at).map(|(_, b)| b.when).next()
    }
}

impl Head {
    /// Its way in a block of `dt` seconds, the playhead's in it `way` (where it is at its start and at its end).
    fn go(&mut self, way: Option<(Place, Place)>, dt: f64) -> Stretch {
        let (from, level_from) = (self.at, self.level);
        match self.kind {
            Kind::Follows => {
                let here = Place { at: self.at, moving: false };
                let (start, end) = way.unwrap_or((here, here));
                // at the playhead's pace, and closer to it; never backwards when it goes forwards: that would be heard
                let pace = (end.at - start.at) / dt;
                let wanted = pace + (end.at - self.at) / CATCH_UP;
                let wanted = if pace == 0.0 || wanted.signum() != pace.signum() { 0.0 } else { wanted.clamp(-FASTEST, FASTEST) };
                self.speed += (wanted - self.speed) * (1.0 - (-dt / WEIGHT).exp());
                let fade = if end.moving { dt / LEAVE } else { -dt / STAND_FADE };
                self.level = (self.level + fade).clamp(0.0, 1.0);
            }
            Kind::Snippet(played) => {
                let played = played + dt;
                self.level = (played / SNIPPET_IN).min((SNIPPET - played) / SNIPPET_OUT).clamp(0.0, 1.0);
                self.kind = Kind::Snippet(played);
            }
            Kind::Leaves => self.level = (self.level - dt / LEAVE).max(0.0),
        }
        self.at += self.speed * dt;
        Stretch { from, to: self.at, level: (level_from as f32, self.level as f32) }
    }

    fn gone(&self) -> bool {
        match self.kind {
            Kind::Follows | Kind::Leaves => self.level <= 0.0,
            Kind::Snippet(played) => played >= SNIPPET,
        }
    }
}

#[cfg(test)]
#[path = "scrub_tests.rs"]
mod tests;
