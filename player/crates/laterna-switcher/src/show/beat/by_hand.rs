//! `ByHand`: the operator's tempo over that of the music player's song: TAP, a typed one, ×2 / ÷2, RESYNC.

use laterna_algo_audio_beat::{Grid, Tempo};
use laterna_core::api::command::BeatCommand;
use laterna_core::show::state::MusicSongId;

/// The tempo set by hand while `song` plays. The next song has its own again.
pub(super) struct ByHand {
    song: MusicSongId,
    tempo: Tempo,
    /// something was set (a first tap alone sets nothing)
    is_set: bool,
}

impl ByHand {
    pub(super) fn over(song: MusicSongId) -> ByHand {
        ByHand { song, tempo: Tempo::default(), is_set: false }
    }

    pub(super) fn is_over(&self, song: MusicSongId) -> bool {
        self.song == song
    }

    /// What was set, if something was.
    pub(super) fn grid(&self) -> Option<Grid> {
        self.tempo.grid().filter(|_| self.is_set)
    }

    /// Carries out `command` at `now`, when the song's own beat is `own`.
    pub(super) fn command(&mut self, command: &BeatCommand, now: f64, own: Grid) {
        if !self.is_set {
            self.tempo.go_on_from(own);
        }
        let before = self.tempo.grid();
        match *command {
            BeatCommand::Tap => self.tempo.tap(now),
            BeatCommand::Resync => self.tempo.resync(now),
            BeatCommand::Scale { scale } => self.tempo.scale(now, scale.factor()),
            BeatCommand::Bpm { bpm } if bpm > 0.0 => self.tempo.set(now, bpm),
            BeatCommand::AutoTempo { on } => {
                self.is_set = !on;
                return;
            }
            _ => {}
        }
        self.is_set |= self.tempo.grid() != before;
    }
}
