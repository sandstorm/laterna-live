//! `State`: the show's state while the show runs: one owner, changed by calls, kept by the `Store` (which writes it
//! elsewhere, later). The MEs read what they need in every frame from a `PerFrame` that is swapped whenever it
//! changes: the frame loop never waits for the lock controllers take.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::Value;

use crate::ports::Store;
use crate::show::catalog::Scene;
use crate::show::settings::AutoRestart;
use laterna_show_mixing::{Brightness, MeOnAir, OnAir};
use crate::show::published::{Published, Reader};
use laterna_show_types::ids::{MeName, SceneId};
use laterna_show_types::controls::{Animations, PRESETS, Values};
use crate::show::state::{BeatSettings, PerFrame, SceneControls, SettingsCommand, ShowState};
use laterna_show_music::{Playlist, SoundOutputs};

/// Only the command loop changes it; any thread may read what it published.
pub struct State {
    /// the state as last changed, handed out whole (`shared`)
    state: Published<ShowState>,
    per_frame: Published<PerFrame>,
    sound_outputs: Published<SoundOutputs>,
    playlist: Published<Playlist>,
    store: Arc<dyn Store>,
    /// --auto-restart: every scene restarts on take, not only keys
    auto_restart_all: AutoRestart,
}

impl State {
    /// The state `store` kept; a SEL scene that is gone is none.
    pub fn load(store: Arc<dyn Store>, scenes: &[Scene], auto_restart_all: AutoRestart) -> Result<State, String> {
        let mut state = store.load()?;
        if state.selected().is_some_and(|selected| !scenes.iter().any(|scene| scene.id == *selected)) {
            state = state.with_selected(None);
        }
        Ok(State {
            per_frame: Published::new(state.per_frame(auto_restart_all)),
            sound_outputs: Published::new(state.sound()),
            playlist: Published::new(state.music().clone()),
            state: Published::new(state),
            store,
            auto_restart_all,
        })
    }

    /// What the frame loop reads (no lock).
    pub fn per_frame(&self) -> Arc<PerFrame> {
        self.per_frame.get()
    }

    /// For the threads that show scenes.
    pub fn per_frame_reader(&self) -> Reader<PerFrame> {
        self.per_frame.reader()
    }

    /// For the sound's thread: where songs are heard.
    pub fn sound_outputs_reader(&self) -> Reader<SoundOutputs> {
        self.sound_outputs.reader()
    }

    /// For the sound's thread: the music player's songs and settings.
    pub fn playlist_reader(&self) -> Reader<Playlist> {
        self.playlist.reader()
    }

    /// Reads the state.
    pub fn read<R>(&self, f: impl FnOnce(&ShowState) -> R) -> R {
        f(&self.state.get())
    }

    /// Replaces the state by what `f` makes of it: then published to the threads (what of it changed) and handed
    /// to the store.
    fn change(&self, f: impl FnOnce(&ShowState) -> ShowState) {
        let changed = f(&self.state.get());
        self.per_frame.set_if_new(changed.per_frame(self.auto_restart_all));
        self.sound_outputs.set_if_new(changed.sound());
        self.playlist.set_if_new(changed.music().clone());
        self.store.save(&changed);
        self.state.set(Arc::new(changed));
    }

    /// Writes what is not written yet (quitting).
    pub fn flush(&self) {
        self.store.flush();
    }

    /// The whole state as JSON (as state.json has it).
    pub fn to_json(&self) -> Value {
        self.read(|s| s.to_json())
    }

    /// Carries out what an operator sets. Err: it cannot be, and why; nothing changed.
    pub fn command(&self, command: SettingsCommand) -> Result<(), String> {
        match command {
            SettingsCommand::SetArrangement { arrangement } => self.change(|s| s.clone().with_arrangement(arrangement)),
            SettingsCommand::SetLook { scene, look } => self.change(|s| s.clone().with_look(&scene, look)),
            SettingsCommand::Select { scene } if scene == self.selected() => {}
            SettingsCommand::Select { scene } => self.change(|s| s.clone().with_selected(scene)),
            SettingsCommand::SetSoundOutputs { outputs } => self.change(|s| s.clone().with_sound(outputs)),
            SettingsCommand::LinkSongFolder { folder } => {
                let folders = self.shared().song_folders().with(folder)?;
                self.change(|s| s.clone().with_song_folders(folders));
            }
            SettingsCommand::UnlinkSongFolder { name } => {
                let folders = self.shared().song_folders().without(&name);
                self.change(|s| s.clone().with_song_folders(folders));
            }
        }
        Ok(())
    }

    /// The whole state, for the snapshot (the same `Arc` until it changes).
    pub fn shared(&self) -> Arc<ShowState> {
        self.state.get()
    }

    /// The SEL scene (whose controls are shown).
    pub fn selected(&self) -> Option<SceneId> {
        self.read(|s| s.selected().cloned())
    }

    /// What an ME had on program and preview when the show last ran (None: nothing known).
    pub fn on_air(&self, me: &MeName) -> Option<OnAir> {
        self.read(|s| s.on_air(me).on_air())
    }

    /// Keeps an ME as it is now, for the next start: what is on it, its brightness and its colours.
    pub fn keep_me(&self, me: &MeName, kept: MeOnAir) {
        if self.shared().on_air(me) != kept {
            self.change(|s| s.clone().with_on_air(me, |_| kept));
        }
    }

    /// Keeps where each timeline is, for the next start.
    pub fn keep_timeline_positions(&self, positions: BTreeMap<SceneId, f64>) {
        let changed = (*self.shared()).clone().with_timeline_positions(positions.clone());
        if changed.timeline_positions() != self.shared().timeline_positions() {
            self.change(|s| s.clone().with_timeline_positions(positions));
        }
    }

    /// The controls of `scene` as they are kept.
    pub fn controls(&self, scene: &SceneId) -> SceneControls {
        self.read(|s| s.controls(scene).clone())
    }

    /// Keeps the controls of `scene`. They are changed by the switcher's `Controls` alone.
    pub fn keep_controls(&self, scene: &SceneId, controls: SceneControls) {
        self.change(|s| s.clone().with_controls(scene, |_| controls));
    }

    /// Keeps what the beat listens to, and its tempo.
    pub fn keep_beat(&self, beat: BeatSettings) {
        self.change(|s| s.clone().with_beat(beat));
    }

    /// Keeps the music player's playlist, for the next start. It is changed by the player alone.
    pub fn keep_music(&self, playlist: &Playlist) {
        if self.shared().music() != playlist {
            self.change(|s| s.clone().with_music(playlist.clone()));
        }
    }

    /// These MEs (old name, new name) keep their banks, buttons, brightness and what was on them.
    pub fn rename_mes(&self, renamed: &[(MeName, MeName)]) {
        self.change(|s| s.clone().with_mes_renamed(renamed));
    }

    /// --fresh: starts with black programs, nothing selected, the timelines and the playlist at their start, as if the show
    /// never ran.
    pub fn forget_last(&self) {
        self.change(|s| {
            let music = s.music().clone().at_its_start();
            s.clone().without_on_air().with_selected(None).with_timeline_positions(BTreeMap::new()).with_music(music)
        });
    }

    /// An ME's brightness as last set (full if never).
    pub fn brightness(&self, me: &MeName) -> Brightness {
        self.read(|s| s.on_air(me).brightness)
    }

    /// The values set for `scene` ({name: value}; the rest are at their defaults).
    pub fn values(&self, scene: &SceneId) -> Values {
        self.read(|s| s.controls(scene).values().clone())
    }

    /// Which preset slots of `scene` hold something.
    pub fn presets(&self, scene: &SceneId) -> [bool; PRESETS] {
        self.read(|s| s.controls(scene).filled_slots())
    }

    /// What the values of `scene` follow, by name (the others are fixed).
    pub fn animations(&self, scene: &SceneId) -> Animations {
        self.read(|s| s.controls(scene).animations().clone())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::show::state::{FrameRateCap, SceneLook};
    use crate::testing::MemoryStore;

    /// A state in memory, and its store.
    pub fn in_memory(scenes: &[Scene]) -> (State, Arc<MemoryStore>) {
        let store = Arc::new(MemoryStore::default());
        (State::load(store.clone(), scenes, AutoRestart(false)).unwrap(), store)
    }

    #[test]
    fn changes_reach_the_store_and_the_frame_loop() {
        let (st, store) = in_memory(&[]);
        let before = st.per_frame();
        st.command(SettingsCommand::Select { scene: Some("x".into()) }).unwrap();
        assert!(Arc::ptr_eq(&before, &st.per_frame()), "nothing the MEs read: the same");
        assert_eq!(store.saved().selected(), Some(&"x".into()));
        let look = SceneLook { frame_rate_cap: Some(FrameRateCap { fps: 5.0, blend: true }), ..Default::default() };
        st.command(SettingsCommand::SetLook { scene: "g/a".into(), look }).unwrap();
        assert_eq!(st.per_frame().cap(&"g/a".into()).fps, 5.0);
        let n = store.saves();
        let preview = OnAir { program: None, preview: Some("y".into()) };
        st.keep_me(&"A".into(), MeOnAir::default().with_on_air(preview.clone()));
        st.keep_me(&"A".into(), MeOnAir::default().with_on_air(preview.clone()));
        assert_eq!(store.saves(), n + 1, "the same again: not saved again");
        assert_eq!(st.on_air(&"A".into()), Some(preview));
    }

    #[test]
    fn a_folder_that_cannot_be_linked_changes_nothing() {
        let (st, store) = in_memory(&[]);
        let link = |folder: &str| st.command(SettingsCommand::LinkSongFolder { folder: folder.into() });
        link("/music/set").unwrap();
        let saves = store.saves();
        assert!(link("/other/set").unwrap_err().contains("another folder called set"));
        assert_eq!((store.saves(), store.saved().song_folders().iter().count()), (saves, 1));
        st.command(SettingsCommand::UnlinkSongFolder { name: "set".into() }).unwrap();
        assert_eq!(store.saved().song_folders().iter().count(), 0);
    }

    #[test]
    fn where_the_timelines_were() {
        let (st, store) = in_memory(&[]);
        let at = |seconds: f64| BTreeMap::from([(SceneId::from("g/show"), seconds), (SceneId::from("g/other"), 0.0)]);
        st.keep_timeline_positions(at(12.34567));
        assert_eq!(store.saved().timeline_positions(), &BTreeMap::from([(SceneId::from("g/show"), 12.346)]), "one at its start is not named");
        assert_eq!(ShowState::from_json(&store.saved().to_json()).unwrap(), store.saved());
        let saves = store.saves();
        st.keep_timeline_positions(at(12.34567));
        assert_eq!(store.saves(), saves, "the same again: not saved again");
        st.forget_last();
        assert!(store.saved().timeline_positions().is_empty());
    }

    #[test]
    fn the_playlist_is_kept() {
        let (st, store) = in_memory(&[]);
        let playlist = Playlist::default().with_files(["a.mp3", "b.mp3"].map(String::from));
        let left = playlist.clone().at(Some(playlist.songs()[1].id), 12.5);
        let reader = st.playlist_reader();
        st.keep_music(&left);
        assert_eq!((store.saved().music(), &*reader.get()), (&left, &left));
        let saves = store.saves();
        st.keep_music(&left);
        assert_eq!(store.saves(), saves, "the same again: not saved again");
        st.forget_last();
        assert_eq!(store.saved().music(), &playlist, "at the first song's start");
    }

    #[test]
    fn sel_that_is_gone_is_none() {
        let store = MemoryStore::new(ShowState::default().with_selected(Some(SceneId::from("g/gone"))));
        assert_eq!(State::load(Arc::new(store), &[], AutoRestart(false)).unwrap().selected(), None);
    }
}
