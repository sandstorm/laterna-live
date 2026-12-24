//! `MusicFiles`: the port through which the player knows its sound files.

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
