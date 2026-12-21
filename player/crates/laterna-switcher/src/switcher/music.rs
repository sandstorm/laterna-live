//! `MusicPlayer`: the show's one music player while it runs: what plays, what comes next, how one song follows another. Its
//! playlist and settings are in the show's state (`Music`); the sound, the loader and the beat read `LiveMusic`.

use std::path::Path;
use std::sync::Arc;

use laterna_core::api::command::{MusicCommand, SceneId};
use laterna_core::api::music_view::{MusicTransport, MusicView};
use laterna_core::ports::TimelineStore;
use laterna_core::show::state::{linked_file, AfterSong, Music, MusicSong, MusicSongId, SongFolders, State, MUSIC_FOLDER};

use crate::show::music::{Leaves, LiveMusic, MusicNow, MusicRun, CROSSFADE};
use crate::show::songs::{SongPlace, Songs};
use crate::show::timelines::FADE_OUT;
use super::timelines::SOUND_LEAD;

/// A song that follows without a gap is known this many seconds before: the device's queue and an earlier sound
/// (`SoundOutputs::delay`) ask for it.
const KNOWN_BEFORE: f64 = 1.0;
/// Seconds after its end that a song may still be heard (the largest `SoundOutputs::delay`, and the device's queue).
const HEARD_AFTER: f64 = 1.2;

pub(super) struct MusicPlayer {
    state: Arc<State>,
    songs: Arc<Songs>,
    live: Arc<LiveMusic>,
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
}

#[derive(Clone, Copy)]
struct Start {
    song: MusicSongId,
    from: f64,
}

/// What a command did besides.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Did {
    /// music plays from now on, or will once it is read: no timeline is heard with it
    Start,
    /// the playlist has other files
    Files,
    Nothing,
}

impl MusicPlayer {
    pub(super) fn new(state: Arc<State>, songs: Arc<Songs>, live: Arc<LiveMusic>) -> MusicPlayer {
        MusicPlayer { state, songs, live, playing: None, follows: None, past: vec![], chosen: None, starts: None }
    }

    /// The files of its playlist: those in the `show`'s folder of music, and the linked ones.
    pub(super) fn places(&self, show: &Path, folders: &SongFolders, store: &dyn TimelineStore) -> Vec<SongPlace> {
        let place = |song: &MusicSong| {
            let path = match linked_file(&song.file) {
                Some((folder, below)) => folders.find(folder).and_then(|folder| store.linked_song(folder, below)),
                None => store.linked_song(&show.join(MUSIC_FOLDER), &song.file),
            };
            SongPlace { name: song.file.clone(), path }
        };
        self.state.shared().music().songs().iter().map(place).collect()
    }

    /// Carries out `command` when the show clock is at `now`. `held_by`: the timeline on air that plays its songs; with one,
    /// no music starts. Err: why it did not.
    pub(super) fn command(&mut self, command: MusicCommand, now: f64, held_by: Option<&SceneId>) -> Result<Did, String> {
        let did = match command {
            MusicCommand::PlayMusic | MusicCommand::NextSong if held_by.is_some() => Err(held(held_by)),
            MusicCommand::PlayMusic => self.play(),
            MusicCommand::NextSong => self.go_to_next(),
            MusicCommand::ChooseSong { song } => self.choose(song, held_by),
            MusicCommand::PauseMusic => self.pause(now),
            MusicCommand::FadeOutMusic => {
                self.fade_out(now);
                Ok(Did::Nothing)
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

    fn set(&self, change: impl FnOnce(Music) -> Music) -> Result<Did, String> {
        self.state.change_music(change);
        Ok(Did::Nothing)
    }

    fn play(&mut self) -> Result<Did, String> {
        if let Some(run) = &mut self.playing {
            // (one that fades out comes back)
            run.leaves = None;
            return Ok(Did::Start);
        }
        let music = self.music();
        let song = music.current().ok_or("the playlist is empty")?;
        let is_over = self.seconds(song).is_some_and(|seconds| music.position() >= seconds);
        self.starts = Some(Start { song: song.id, from: if is_over { 0.0 } else { music.position() } });
        Ok(Did::Start)
    }

    fn go_to_next(&mut self) -> Result<Did, String> {
        let song = self.next().ok_or("no song can be played")?;
        self.start_from_its_beginning(song);
        Ok(Did::Start)
    }

    fn choose(&mut self, song: MusicSongId, held_by: Option<&SceneId>) -> Result<Did, String> {
        self.music().find(song).ok_or("it is not in the playlist")?;
        if let Some(run) = &self.playing {
            self.chosen = Some(song).filter(|song| *song != run.song);
            self.starts = None;
            return Ok(Did::Nothing);
        }
        if held_by.is_some() {
            self.state.change_music(|music| music.at(Some(song), 0.0));
            return Err(held(held_by));
        }
        self.start_from_its_beginning(song);
        Ok(Did::Start)
    }

    fn start_from_its_beginning(&mut self, song: MusicSongId) {
        self.starts = Some(Start { song, from: 0.0 });
        if self.playing.is_none() {
            self.state.change_music(|music| music.at(Some(song), 0.0));
        }
    }

    fn pause(&mut self, now: f64) -> Result<Did, String> {
        self.starts = None;
        self.past.clear();
        self.stand(now);
        Ok(Did::Nothing)
    }

    /// Nothing starts any more; what plays gets quieter, then it stands.
    pub(super) fn fade_out(&mut self, now: f64) {
        self.starts = None;
        if let Some(run) = self.playing.as_mut().filter(|run| !run.fading_out()) {
            run.leaves = Some(Leaves::FadeOut(now + FADE_OUT));
        }
    }

    fn seek(&mut self, at: f64, now: f64) -> Result<Did, String> {
        if !at.is_finite() {
            return Err("no such position".into());
        }
        let at = at.max(0.0);
        if let Some(run) = &mut self.playing {
            let at = at.min(run.seconds);
            *run = MusicRun { origin: now - at, from: at, fades_in: false, ..run.clone() };
            return Ok(Did::Nothing);
        }
        if let Some(start) = &mut self.starts {
            start.from = at;
        }
        self.set(|music| {
            let current = music.current().map(|song| song.id);
            music.at(current, at)
        })
    }

    fn add(&mut self, files: Vec<String>) -> Result<Did, String> {
        let is_plain = |file: &str| !file.is_empty() && !file.starts_with('.') && !file.contains(['/', '\\', '\0']);
        if let Some(wrong) = files.iter().find(|file| linked_file(file).is_none() && !is_plain(file)) {
            return Err(format!("{:?} is no file of a linked folder or of the show's music", wrong));
        }
        self.state.change_music(|music| music.with_files(files));
        Ok(Did::Files)
    }

    fn play_folder(&mut self, folder: String, files: Vec<String>) -> Result<Did, String> {
        if files.is_empty() {
            return Err(format!("there is no song in {folder}"));
        }
        if let Some(wrong) = files.iter().find(|file| linked_file(file).is_none_or(|(of, _)| of != folder)) {
            return Err(format!("{wrong:?} is no file of the linked folder {folder}"));
        }
        let playing = self.playing.as_ref().map(|run| run.song);
        self.state.change_music(|music| music.with_folder(folder, files, playing));
        let music = self.music();
        self.starts = self.starts.filter(|start| music.find(start.song).is_some());
        Ok(Did::Files)
    }

    fn drop_song(&mut self, song: MusicSongId) -> Result<Did, String> {
        if self.playing.as_ref().is_some_and(|run| run.song == song) {
            return Err("the song that plays stays in the playlist".into());
        }
        self.starts = self.starts.filter(|start| start.song != song);
        self.state.change_music(|music| music.without(song));
        Ok(Did::Files)
    }

    fn music(&self) -> Music {
        self.state.shared().music().clone()
    }

    /// How long the song is, once that is known.
    fn seconds(&self, song: &MusicSong) -> Option<f64> {
        self.songs.music(&song.file)?.facts().map(|facts| facts.seconds)
    }

    fn can_play(&self, song: &MusicSong) -> bool {
        self.songs.music(&song.file).is_some_and(|file| !file.failed())
    }

    /// The song after the one it plays or stands at: the one that is on its way, the chosen one, or the next in the playlist
    /// that can be played.
    fn next(&self) -> Option<MusicSongId> {
        let music = self.music();
        let on_its_way = self.starts.filter(|_| self.playing.is_some()).map(|start| start.song);
        let chosen = on_its_way.or(self.chosen).and_then(|id| music.find(id)).filter(|song| self.can_play(song));
        let current = self.playing.as_ref().map(|run| run.song).or(music.current().map(|song| song.id));
        let next = chosen.or_else(|| music.after(current).find(|song| self.can_play(song)));
        next.map(|song| song.id)
    }

    /// `song` from `from` seconds of it on, first heard at `begins` of the show clock. None: it is not read yet.
    fn run(&self, id: MusicSongId, from: f64, begins: f64) -> Option<MusicRun> {
        let file = self.music().find(id)?.file.clone();
        let known = self.songs.music(&file)?;
        known.sound.as_ref()?;
        let seconds = known.facts()?.seconds;
        Some(MusicRun { song: id, file, origin: begins - from, from, seconds, fades_in: false, leaves: None })
    }

    /// What the time brings: called in every round of the command loop, and after every command.
    pub(super) fn settle(&mut self, now: f64) {
        self.past.retain(|run| now < run.end() + HEARD_AFTER);
        if self.playing.as_ref().is_some_and(|run| now >= run.end()) {
            self.song_is_over(now);
        }
        self.start(now);
        self.follows = self.follower(now);
        self.show();
    }

    fn song_is_over(&mut self, now: f64) {
        let Some(run) = self.playing.clone() else { return };
        let is_whole = now >= run.origin + run.seconds;
        let goes_on = !run.fading_out() && self.music().after_song() == AfterSong::KeepGoing;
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
                self.state.change_music(|music| music.at(next, 0.0));
                self.starts = next.filter(|_| goes_on).map(|song| Start { song, from: 0.0 });
            }
        }
    }

    /// The song that waits to begin does, once it is read; over the one that plays, if one does.
    fn start(&mut self, now: f64) {
        let Some(Start { song, from }) = self.starts else { return };
        let begins = now + SOUND_LEAD;
        if let Some(run) = self.run(song, from, begins) {
            self.starts = None;
            self.chosen = self.chosen.filter(|chosen| *chosen != song);
            let before = self.playing.take();
            let fades_in = before.is_some();
            self.past.extend(before.map(|before| MusicRun { leaves: before.leaves.or(Some(Leaves::Crossfade(begins + CROSSFADE))), ..before }));
            self.begin(MusicRun { fades_in, ..run });
        } else if self.music().find(song).is_none_or(|song| !self.can_play(song)) {
            log::warn!("music: the song cannot be played");
            self.starts = None;
        }
    }

    fn begin(&mut self, run: MusicRun) {
        self.state.set_music_position(run.song, run.from);
        self.playing = Some(run);
    }

    /// It stands where it is.
    fn stand(&mut self, now: f64) {
        self.keep_position(now);
        self.playing = None;
    }

    /// Where it is is kept: it stands there when the show starts again.
    pub(super) fn keep_position(&self, now: f64) {
        if let Some(run) = &self.playing {
            self.state.set_music_position(run.song, run.position(now));
        }
    }

    /// The song that begins when the one that plays is over, shortly before that.
    fn follower(&self, now: f64) -> Option<MusicRun> {
        let run = self.playing.as_ref().filter(|run| run.leaves.is_none() && now > run.end() - KNOWN_BEFORE)?;
        let goes_on = self.starts.is_none() && self.music().after_song() == AfterSong::KeepGoing;
        self.run(self.next().filter(|_| goes_on)?, 0.0, run.end())
    }

    fn show(&self) {
        let music = self.music();
        let file = |id: MusicSongId| music.find(id).map(|song| song.file.clone());
        let runs: Vec<MusicRun> = self.past.iter().chain(&self.playing).chain(&self.follows).cloned().collect();
        let first = self.starts.map(|start| start.song).or(music.current().map(|song| song.id));
        let mut soon: Vec<String> = first.and_then(file).into_iter().chain(runs.iter().map(|run| run.file.clone())).chain(self.next().and_then(file)).collect();
        let mut seen = std::collections::BTreeSet::new();
        soon.retain(|file| seen.insert(file.clone()));
        self.live.set(MusicNow { runs, soon });
    }

    pub(super) fn view(&self, now: f64, held_by: Option<&SceneId>) -> MusicView {
        let transport = match &self.playing {
            Some(run) if run.fading_out() => MusicTransport::FadingOut { origin: run.origin },
            Some(run) => MusicTransport::Playing { origin: run.origin },
            None if self.starts.is_some() => MusicTransport::Starting,
            None => MusicTransport::Stopped,
        };
        let position = self.playing.as_ref().map_or_else(|| self.music().position(), |run| run.position(now));
        MusicView { transport, position, next: self.next(), held_by: held_by.cloned() }
    }
}

fn held(by: Option<&SceneId>) -> String {
    format!("the timeline {} is on air and plays its songs", by.map_or("", SceneId::as_str))
}

#[cfg(test)]
#[path = "music_tests.rs"]
mod tests;
