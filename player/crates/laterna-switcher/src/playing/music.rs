//! `PlayingMusic`: the music player as the sound, the loader and the beat read it: which songs are heard from when to when on
//! the show clock. The command loop alone publishes it (switcher/music.rs).

use std::f64::consts::FRAC_PI_2;

use laterna_show_types::time::ShowSeconds;
use laterna_core::show::state::MusicSongId;

use laterna_show_timeline::FADE_OUT;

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
pub struct PlayingMusic {
    /// what is heard, was heard a moment ago, or follows without a gap; in the order they begin
    pub runs: Vec<MusicRun>,
    /// the files to be kept in memory, the most urgent first
    pub soon: Vec<String>,
}

impl PlayingMusic {
    /// The song that counts when the show clock is at `now`: of two that cross the new one.
    pub fn heard(&self, now: ShowSeconds) -> Option<MusicRun> {
        self.runs.iter().rfind(|run| run.begins() <= now && now < run.end()).cloned()
    }
}

/// What the player asks about the sound files of its playlist, which somebody else looks for and reads.
pub trait MusicFiles: Send + Sync {
    /// What is known of `file` (`MusicSong::file`). None: it cannot be played, or nobody looked for it yet.
    fn file(&self, file: &str) -> Option<MusicFile>;
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MusicFile {
    /// how long it is (None: not known yet)
    pub seconds: Option<f64>,
    /// its sound is in memory: it can start
    pub is_read: bool,
}
