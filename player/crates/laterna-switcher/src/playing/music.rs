//! `LiveMusic`: the music player as the sound, the loader and the beat read it: which songs are heard from when to when on
//! the show clock. The command loop alone changes it (switcher/music.rs).

use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;

use arc_swap::ArcSwap;
use laterna_core::show::show_seconds::ShowSeconds;
use laterna_core::show::state::MusicSongId;

use crate::playing::timelines::FADE_OUT;

/// Seconds two songs are heard together when "next" is pressed.
pub const CROSSFADE: f64 = 2.0;

/// A song of the playlist as it is heard once: moved or played again it is another run.
#[derive(Clone, PartialEq, Debug)]
pub struct MusicRun {
    pub song: MusicSongId,
    pub file: String,
    /// when its file's start would be, in seconds of the show clock
    pub origin: ShowSeconds,
    /// where in the file it begins, seconds
    pub from: f64,
    /// how long the file is
    pub seconds: f64,
    /// it comes in over another song
    pub fades_in: bool,
    pub leaves: Option<Leaves>,
}

/// How a song goes before it is over; the second of the show clock at which it is gone.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Leaves {
    /// the music ends (`FADE_OUT`)
    FadeOut(ShowSeconds),
    /// another song comes in over it (`CROSSFADE`)
    Crossfade(ShowSeconds),
}

impl MusicRun {
    /// Seconds in the file when the show clock is at `now`.
    pub fn position(&self, now: ShowSeconds) -> f64 {
        (now.min(self.end()) - self.origin).max(self.from)
    }

    /// When it is over, by itself or because it leaves.
    pub fn end(&self) -> ShowSeconds {
        let over = self.origin + self.seconds;
        match self.leaves {
            Some(Leaves::FadeOut(gone) | Leaves::Crossfade(gone)) => over.min(gone),
            None => over,
        }
    }

    pub fn begins(&self) -> ShowSeconds {
        self.origin + self.from
    }

    pub fn fading_out(&self) -> bool {
        matches!(self.leaves, Some(Leaves::FadeOut(_)))
    }

    /// 0..1 at `now`. Two songs that cross are as loud together as one alone; one that ends fades as a timeline does.
    pub fn level(&self, now: ShowSeconds) -> f32 {
        let part = |seconds: f64, of: f64| (seconds / of).clamp(0.0, 1.0);
        let rises = if self.fades_in { (part(now - self.begins(), CROSSFADE) * FRAC_PI_2).sin() } else { 1.0 };
        let falls = match self.leaves {
            Some(Leaves::FadeOut(gone)) => part(gone - now, FADE_OUT).powi(2),
            Some(Leaves::Crossfade(gone)) => (part(gone - now, CROSSFADE) * FRAC_PI_2).sin(),
            None => 1.0,
        };
        (rises * falls) as f32
    }
}

/// What the player plays, and what it may play soon.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct MusicNow {
    /// what is heard, was heard a moment ago, or follows without a gap; in the order they begin
    pub runs: Vec<MusicRun>,
    /// the files to be kept in memory, the most urgent first
    pub soon: Vec<String>,
}

#[derive(Default)]
pub struct LiveMusic(ArcSwap<MusicNow>);

impl LiveMusic {
    pub fn now(&self) -> Arc<MusicNow> {
        self.0.load_full()
    }

    pub fn set(&self, now: MusicNow) {
        if **self.0.load() != now {
            self.0.store(Arc::new(now));
        }
    }

    /// The song that counts when the show clock is at `now`: of two that cross the new one.
    pub fn heard(&self, now: ShowSeconds) -> Option<MusicRun> {
        self.0.load().runs.iter().rfind(|run| run.begins() <= now && now < run.end()).cloned()
    }
}
