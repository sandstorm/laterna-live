//! `Music`: the show's one music player while it runs: what plays, what comes next, how one song follows another. Its
//! `Playlist` is its own; the command loop keeps it with the show's state, and hands `PlayingMusic` to the sound, the loader
//! and the beat.

use std::sync::Arc;

use laterna_show_types::time::ShowSeconds;
use laterna_core::api::command::MusicCommand;
use laterna_show_types::ids::SceneId;
use laterna_core::api::music_view::{MusicTransport, MusicView};
use laterna_show_types::sound::linked_file;
use laterna_core::show::state::{AfterSong, Playlist, MusicSong, MusicSongId};

use crate::playing::music::{Leaves, MusicFiles, MusicRun, PlayingMusic, CROSSFADE};
use laterna_show_timeline::{FADE_OUT, SOUND_LEAD};

/// A song that follows without a gap is known this many seconds before: the device's queue and an earlier sound
/// (`SoundOutputs::delay`) ask for it.
const KNOWN_BEFORE: f64 = 1.0;
/// Seconds after its end that a song may still be heard (the largest `SoundOutputs::delay`, and the device's queue).
const HEARD_AFTER: f64 = 1.2;

pub(super) struct Music {
    /// as it is kept: the position is that of the last `keep_position`
    playlist: Playlist,
    files: Arc<dyn MusicFiles>,
    /// the current song (None: it stands)
    playing: Option<MusicRun>,
    /// begins when `playing` is over
    follows: Option<MusicRun>,
    /// still heard, or a moment ago
    past: Vec<MusicRun>,
    /// the song somebody chose to come next
    chosen: Option<MusicSongId>,
    /// begins as soon as it is read
    starts: Option<Start>,
    /// the timeline on air that plays its songs: with one, no music starts
    held_by: Option<SceneId>,
    /// music plays since a command, or will once it is read
    started: bool,
    /// a command changed the files of the playlist
    new_songs: bool,
}

#[derive(Clone, Copy)]
struct Start {
    song: MusicSongId,
    from: f64,
}

impl Music {
    /// It stands where `playlist` was left.
    pub(super) fn new(playlist: Playlist, files: Arc<dyn MusicFiles>) -> Music {
        Music { playlist, files, playing: None, follows: None, past: vec![], chosen: None, starts: None, held_by: None, started: false, new_songs: false }
    }

    /// The files of its playlist: in the show's folder of music, or linked (`SongSearch` finds them).
    pub(super) fn files(&self) -> Vec<String> {
        self.playlist.songs().iter().map(|song| song.file.clone()).collect()
    }

    /// Its playlist and settings, to be kept.
    pub(super) fn playlist(&self) -> &Playlist {
        &self.playlist
    }

    /// The timeline on air that plays its songs now (None: none does): with one, no music starts.
    pub(super) fn set_held_by(&mut self, timeline: Option<SceneId>) {
        self.held_by = timeline;
    }

    /// Whether a command since the last call started music (it plays, or will once it is read): no timeline is heard with it.
    pub(super) fn take_started(&mut self) -> bool {
        std::mem::take(&mut self.started)
    }

    /// Whether a command since the last call changed the files of the playlist.
    pub(super) fn take_new_songs(&mut self) -> bool {
        std::mem::take(&mut self.new_songs)
    }

    /// Carries out `command` when the show clock is at `now`. Err: why it did not.
    pub(super) fn command(&mut self, command: MusicCommand, now: ShowSeconds) -> Result<(), String> {
        let did = match command {
            MusicCommand::PlayMusic | MusicCommand::NextSong if self.held_by.is_some() => Err(self.held()),
            MusicCommand::PlayMusic => self.play(),
            MusicCommand::NextSong => self.go_to_next(),
            MusicCommand::ChooseSong { song } => self.choose(song),
            MusicCommand::PauseMusic => self.pause(now),
            MusicCommand::FadeOutMusic => {
                self.fade_out(now);
                Ok(())
            }
            MusicCommand::SeekMusic { at } => self.seek(at, now),
            MusicCommand::AddSongs { files } => self.add(files),
            MusicCommand::PlayFolder { folder, files } => self.play_folder(folder, files),
            MusicCommand::DropSong { song } => self.drop_song(song),
            MusicCommand::MoveSong { song, before } => self.set(|music| music.with_moved(song, before)),
            MusicCommand::SetMusicVolume { volume } => self.set(|music| music.with_volume(volume)),
            MusicCommand::SetAfterSong { after } => self.set(|music| music.with_after_song(after)),
            MusicCommand::MatchLoudness { on } => self.set(|music| music.with_match_loudness(on)),
            MusicCommand::SetMusicOutputs { outputs } => self.set(|music| music.with_outputs(outputs)),
        };
        self.settle(now);
        did
    }

    fn set(&mut self, change: impl FnOnce(Playlist) -> Playlist) -> Result<(), String> {
        self.change(change);
        Ok(())
    }

    fn change(&mut self, change: impl FnOnce(Playlist) -> Playlist) {
        self.playlist = change(std::mem::take(&mut self.playlist));
    }

    fn play(&mut self) -> Result<(), String> {
        if let Some(run) = &mut self.playing {
            // (one that fades out comes back)
            run.leaves = None;
            self.started = true;
            return Ok(());
        }
        let music = &self.playlist;
        let song = music.current().ok_or("the playlist is empty")?;
        let is_over = self.seconds(song).is_some_and(|seconds| music.position() >= seconds);
        self.starts = Some(Start { song: song.id, from: if is_over { 0.0 } else { music.position() } });
        self.started = true;
        Ok(())
    }

    fn go_to_next(&mut self) -> Result<(), String> {
        let song = self.next().ok_or("no song can be played")?;
        self.start_from_its_beginning(song);
        self.started = true;
        Ok(())
    }

    fn choose(&mut self, song: MusicSongId) -> Result<(), String> {
        self.playlist.find(song).ok_or("it is not in the playlist")?;
        if let Some(run) = &self.playing {
            self.chosen = Some(song).filter(|song| *song != run.song);
            self.starts = None;
            return Ok(());
        }
        if self.held_by.is_some() {
            self.change(|music| music.at(Some(song), 0.0));
            return Err(self.held());
        }
        self.start_from_its_beginning(song);
        self.started = true;
        Ok(())
    }

    fn start_from_its_beginning(&mut self, song: MusicSongId) {
        self.starts = Some(Start { song, from: 0.0 });
        if self.playing.is_none() {
            self.change(|music| music.at(Some(song), 0.0));
        }
    }

    fn pause(&mut self, now: ShowSeconds) -> Result<(), String> {
        self.starts = None;
        self.past.clear();
        self.stand(now);
        Ok(())
    }

    /// Nothing starts any more; what plays gets quieter, then it stands.
    pub(super) fn fade_out(&mut self, now: ShowSeconds) {
        self.starts = None;
        if let Some(run) = self.playing.as_mut().filter(|run| !run.fading_out()) {
            run.leaves = Some(Leaves::FadeOut(now + FADE_OUT));
        }
    }

    fn seek(&mut self, at: f64, now: ShowSeconds) -> Result<(), String> {
        if !at.is_finite() {
            return Err("no such position".into());
        }
        let at = at.max(0.0);
        if let Some(run) = &mut self.playing {
            let at = at.min(run.seconds);
            *run = MusicRun { origin: now - at, from: at, fades_in: false, ..run.clone() };
            return Ok(());
        }
        if let Some(start) = &mut self.starts {
            start.from = at;
        }
        self.set(|music| {
            let current = music.current().map(|song| song.id);
            music.at(current, at)
        })
    }

    fn add(&mut self, files: Vec<String>) -> Result<(), String> {
        let is_plain = |file: &str| !file.is_empty() && !file.starts_with('.') && !file.contains(['/', '\\', '\0']);
        if let Some(wrong) = files.iter().find(|file| linked_file(file).is_none() && !is_plain(file)) {
            return Err(format!("{:?} is no file of a linked folder or of the show's music", wrong));
        }
        self.change(|music| music.with_files(files));
        self.new_songs = true;
        Ok(())
    }

    fn play_folder(&mut self, folder: String, files: Vec<String>) -> Result<(), String> {
        if files.is_empty() {
            return Err(format!("there is no song in {folder}"));
        }
        if let Some(wrong) = files.iter().find(|file| linked_file(file).is_none_or(|(of, _)| of != folder)) {
            return Err(format!("{wrong:?} is no file of the linked folder {folder}"));
        }
        let playing = self.playing.as_ref().map(|run| run.song);
        self.change(|music| music.with_folder(folder, files, playing));
        let music = &self.playlist;
        self.starts = self.starts.filter(|start| music.find(start.song).is_some());
        self.new_songs = true;
        Ok(())
    }

    fn drop_song(&mut self, song: MusicSongId) -> Result<(), String> {
        if self.playing.as_ref().is_some_and(|run| run.song == song) {
            return Err("the song that plays stays in the playlist".into());
        }
        self.starts = self.starts.filter(|start| start.song != song);
        self.change(|music| music.without(song));
        self.new_songs = true;
        Ok(())
    }

    /// How long the song is, once that is known.
    fn seconds(&self, song: &MusicSong) -> Option<f64> {
        self.files.file(&song.file)?.seconds
    }

    fn can_play(&self, song: &MusicSong) -> bool {
        self.files.file(&song.file).is_some()
    }

    /// The song after the one it plays or stands at: the one that is on its way, the chosen one, or the next in the playlist
    /// that can be played.
    fn next(&self) -> Option<MusicSongId> {
        let music = &self.playlist;
        let on_its_way = self.starts.filter(|_| self.playing.is_some()).map(|start| start.song);
        let chosen = on_its_way.or(self.chosen).and_then(|id| music.find(id)).filter(|song| self.can_play(song));
        let current = self.playing.as_ref().map(|run| run.song).or(music.current().map(|song| song.id));
        let next = chosen.or_else(|| music.after(current).find(|song| self.can_play(song)));
        next.map(|song| song.id)
    }

    /// `song` from `from` seconds of it on, first heard at `begins` of the show clock. None: it is not read yet.
    fn run(&self, id: MusicSongId, from: f64, begins: ShowSeconds) -> Option<MusicRun> {
        let file = self.playlist.find(id)?.file.clone();
        let seconds = self.files.file(&file).filter(|known| known.is_read)?.seconds?;
        Some(MusicRun { song: id, file, origin: begins - from, from, seconds, fades_in: false, leaves: None })
    }

    /// What the time brings: called in every round of the command loop, and after every command.
    pub(super) fn settle(&mut self, now: ShowSeconds) {
        self.past.retain(|run| now < run.end() + HEARD_AFTER);
        if self.playing.as_ref().is_some_and(|run| now >= run.end()) {
            self.song_is_over(now);
        }
        self.start(now);
        self.follows = self.follower(now);
    }

    fn song_is_over(&mut self, now: ShowSeconds) {
        let Some(run) = self.playing.clone() else { return };
        let is_whole = now >= run.origin + run.seconds;
        let goes_on = !run.fading_out() && self.playlist.after_song() == AfterSong::KeepGoing;
        let (next, follows) = (self.next(), self.follows.take());
        self.stand(now);
        self.past.push(run);
        if !is_whole {
            return;
        }
        self.chosen = None;
        match follows.filter(|_| goes_on) {
            Some(follows) => self.begin(follows),
            None => {
                self.change(|music| music.at(next, 0.0));
                self.starts = next.filter(|_| goes_on).map(|song| Start { song, from: 0.0 });
            }
        }
    }

    /// The song that waits to begin does, once it is read; over the one that plays, if one does.
    fn start(&mut self, now: ShowSeconds) {
        let Some(Start { song, from }) = self.starts else { return };
        let begins = now + SOUND_LEAD;
        if let Some(run) = self.run(song, from, begins) {
            self.starts = None;
            self.chosen = self.chosen.filter(|chosen| *chosen != song);
            let before = self.playing.take();
            let fades_in = before.is_some();
            self.past.extend(before.map(|before| MusicRun { leaves: before.leaves.or(Some(Leaves::Crossfade(begins + CROSSFADE))), ..before }));
            self.begin(MusicRun { fades_in, ..run });
        } else if self.playlist.find(song).is_none_or(|song| !self.can_play(song)) {
            log::warn!("music: the song cannot be played");
            self.starts = None;
        }
    }

    fn begin(&mut self, run: MusicRun) {
        self.change(|music| music.at(Some(run.song), run.from));
        self.playing = Some(run);
    }

    /// It stands where it is.
    fn stand(&mut self, now: ShowSeconds) {
        self.keep_position(now);
        self.playing = None;
    }

    /// Where it is is kept: it stands there when the show starts again.
    pub(super) fn keep_position(&mut self, now: ShowSeconds) {
        if let Some((song, position)) = self.playing.as_ref().map(|run| (run.song, run.position(now))) {
            self.change(|music| music.at(Some(song), position));
        }
    }

    /// The song that begins when the one that plays is over, shortly before that.
    fn follower(&self, now: ShowSeconds) -> Option<MusicRun> {
        let run = self.playing.as_ref().filter(|run| run.leaves.is_none() && now > run.end() - KNOWN_BEFORE)?;
        let goes_on = self.starts.is_none() && self.playlist.after_song() == AfterSong::KeepGoing;
        self.run(self.next().filter(|_| goes_on)?, 0.0, run.end())
    }

    /// What the sound, the loader and the beat read, as of the last `settle`.
    pub(super) fn playing(&self) -> PlayingMusic {
        let music = &self.playlist;
        let file = |id: MusicSongId| music.find(id).map(|song| song.file.clone());
        let runs: Vec<MusicRun> = self.past.iter().chain(&self.playing).chain(&self.follows).cloned().collect();
        let first = self.starts.map(|start| start.song).or(music.current().map(|song| song.id));
        let mut soon: Vec<String> = first.and_then(file).into_iter().chain(runs.iter().map(|run| run.file.clone())).chain(self.next().and_then(file)).collect();
        let mut seen = std::collections::BTreeSet::new();
        soon.retain(|file| seen.insert(file.clone()));
        PlayingMusic { runs, soon }
    }

    pub(super) fn view(&self, now: ShowSeconds) -> MusicView {
        let transport = match &self.playing {
            Some(run) if run.fading_out() => MusicTransport::FadingOut { origin: run.origin },
            Some(run) => MusicTransport::Playing { origin: run.origin },
            None if self.starts.is_some() => MusicTransport::Starting,
            None => MusicTransport::Stopped,
        };
        let position = self.playing.as_ref().map_or_else(|| self.playlist.position(), |run| run.position(now));
        MusicView { transport, position, next: self.next(), held_by: self.held_by.clone() }
    }

    /// Why no music starts while a timeline holds it.
    fn held(&self) -> String {
        format!("the timeline {} is on air and plays its songs", self.held_by.as_ref().map_or("", SceneId::as_str))
    }
}

#[cfg(test)]
#[path = "music_tests.rs"]
mod tests;
