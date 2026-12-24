//! `State`: the show's state while the show runs: one owner, changed by calls, kept by the `Store` (which writes it
//! elsewhere, later). The MEs read what they need in every frame from a `PerFrame` that is swapped whenever it
//! changes: the frame loop never waits for the lock controllers take.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use arc_swap::ArcSwap;
use parking_lot::Mutex;
use serde_json::Value;

use crate::ports::Store;
use crate::show::catalog::Scene;
use crate::show::settings::AutoRestart;
use crate::show::brightness::Brightness;
use crate::show::palette::Palette;
use laterna_show_types::ids::{BankId, MeName, SceneId};
use laterna_show_types::controls::{Animations, PRESETS, Values};
use crate::show::state::{Arrangement, BeatSettings, MusicSongId, OnAir, PerFrame, Playlist, SceneControls, SceneLook, ShowState, SongFolders, SoundOutputs};

pub struct State {
    /// the state as last changed, handed out whole (`shared`)
    state: Mutex<Arc<ShowState>>,
    per_frame: ArcSwap<PerFrame>,
    store: Box<dyn Store>,
    /// --auto-restart: every scene restarts on take, not only keys
    auto_restart_all: AutoRestart,
    /// a measuring run: what was on air last is neither used nor changed
    measuring: AtomicBool,
    /// the bank shown, per ME (not kept)
    bank: Mutex<HashMap<MeName, BankId>>,
}

impl State {
    /// The state `store` kept; a SEL scene that is gone is none.
    pub fn load(store: Box<dyn Store>, scenes: &[Scene], auto_restart_all: AutoRestart) -> Result<State, String> {
        let mut state = store.load()?;
        if state.selected().is_some_and(|selected| !scenes.iter().any(|scene| scene.id == *selected)) {
            state = state.with_selected(None);
        }
        Ok(State {
            per_frame: ArcSwap::from_pointee(state.per_frame(auto_restart_all)),
            state: Mutex::new(Arc::new(state)),
            store,
            auto_restart_all,
            measuring: AtomicBool::new(false),
            bank: Default::default(),
        })
    }

    /// What the frame loop reads (no lock).
    pub fn per_frame(&self) -> Arc<PerFrame> {
        self.per_frame.load_full()
    }

    /// Reads the state.
    pub fn read<R>(&self, f: impl FnOnce(&ShowState) -> R) -> R {
        f(&self.state.lock())
    }

    /// Replaces the state by what `f` makes of it: then published to the MEs (if what they read changed) and handed
    /// to the store.
    fn change(&self, f: impl FnOnce(&ShowState) -> ShowState) {
        let mut state = self.state.lock();
        let changed = f(&state);
        let per_frame = changed.per_frame(self.auto_restart_all);
        if *self.per_frame.load().as_ref() != per_frame {
            self.per_frame.store(Arc::new(per_frame));
        }
        self.store.save(&changed);
        *state = Arc::new(changed);
    }

    /// Writes what is not written yet (quitting).
    pub fn flush(&self) {
        self.store.flush();
    }

    /// The whole state as JSON (as state.json has it).
    pub fn to_json(&self) -> Value {
        self.read(|s| s.to_json())
    }

    /// A new arrangement, in effect at once; the control values, presets and the rest stay.
    pub fn set_arrangement(&self, arrangement: Arrangement) {
        self.change(|s| s.clone().with_arrangement(arrangement));
    }

    /// How `scene` is set up from now on.
    pub fn set_look(&self, scene: &SceneId, look: SceneLook) {
        self.change(|s| s.clone().with_look(scene, look));
    }

    /// The whole state, for the snapshot (the same `Arc` until it changes).
    pub fn shared(&self) -> Arc<ShowState> {
        self.state.lock().clone()
    }

    /// The bank (`banks`) an ME shows on controllers.
    pub fn bank(&self, me: &MeName) -> BankId {
        self.bank.lock().get(me).copied().unwrap_or_default()
    }
    pub fn set_bank(&self, me: &MeName, bank: BankId) {
        self.bank.lock().insert(me.clone(), BankId(bank.0.min(crate::show::banks::BANKS as u8 - 1)));
    }

    /// The SEL scene (whose controls are shown).
    pub fn selected(&self) -> Option<SceneId> {
        self.read(|s| s.selected().cloned())
    }
    pub fn set_selected(&self, scene: Option<SceneId>) {
        if self.selected() != scene {
            self.change(|s| s.clone().with_selected(scene));
        }
    }

    /// A measuring run starts: what was on air last is neither used nor changed until it stops.
    pub fn start_measuring(&self) {
        self.measuring.store(true, Ordering::Relaxed);
    }

    pub fn stop_measuring(&self) {
        self.measuring.store(false, Ordering::Relaxed);
    }

    /// What an ME had on program and preview when the show last ran (None: nothing known).
    pub fn on_air(&self, me: &MeName) -> Option<OnAir> {
        if self.measuring.load(Ordering::Relaxed) {
            return None;
        }
        self.read(|s| s.on_air(me).on_air())
    }

    /// Keeps what an ME has on program and preview, for the next start.
    pub fn set_on_air(&self, me: &MeName, on_air: OnAir) {
        let kept = self.read(|s| s.on_air(me));
        if self.measuring.load(Ordering::Relaxed) || (kept.program == on_air.program && kept.preview == on_air.preview) {
            return;
        }
        self.change(|s| s.clone().with_on_air(me, |kept| kept.with_on_air(on_air)));
    }

    /// Keeps where each timeline is, for the next start.
    pub fn set_timeline_positions(&self, positions: BTreeMap<SceneId, f64>) {
        if self.measuring.load(Ordering::Relaxed) {
            return;
        }
        let changed = (*self.shared()).clone().with_timeline_positions(positions.clone());
        if changed.timeline_positions() != self.shared().timeline_positions() {
            self.change(|s| s.clone().with_timeline_positions(positions));
        }
    }

    /// The controls of `scene` as they are kept.
    pub fn controls(&self, scene: &SceneId) -> SceneControls {
        self.read(|s| s.controls(scene).clone())
    }
    pub fn set_controls(&self, scene: &SceneId, controls: SceneControls) {
        self.change(|s| s.clone().with_controls(scene, |_| controls));
    }

    /// What the beat listens to from now on, and its tempo.
    pub fn set_beat(&self, beat: BeatSettings) {
        self.change(|s| s.clone().with_beat(beat));
    }

    /// Where songs are heard from now on.
    pub fn set_sound_outputs(&self, outputs: SoundOutputs) {
        self.change(|s| s.clone().with_sound(outputs));
    }

    /// The folders whose sound files the timelines and the music player may use from now on.
    pub fn set_song_folders(&self, folders: SongFolders) {
        self.change(|s| s.clone().with_song_folders(folders));
    }

    /// The music player as `change` makes it of what it is.
    pub fn change_music(&self, change: impl FnOnce(Playlist) -> Playlist) {
        let before = self.shared();
        let changed = change(before.music().clone());
        if changed != *before.music() {
            self.change(|s| s.clone().with_music(changed));
        }
    }

    /// Keeps where the music player is, for the next start.
    pub fn set_music_position(&self, song: MusicSongId, position: f64) {
        if !self.measuring.load(Ordering::Relaxed) {
            self.change_music(|music| music.at(Some(song), position));
        }
    }

    /// These MEs (old name, new name) keep their banks, buttons, brightness and what was on them.
    pub fn rename_mes(&self, renamed: &[(MeName, MeName)]) {
        self.change(|s| s.clone().with_mes_renamed(renamed));
    }

    /// --fresh: starts with black programs, nothing selected, the timelines and the playlist at their start, as if the show
    /// never ran.
    pub fn forget_last(&self) {
        self.change_music(|music| {
            let first = music.songs().first().map(|song| song.id);
            music.at(first, 0.0)
        });
        self.change(|s| s.clone().without_on_air().with_selected(None).with_timeline_positions(BTreeMap::new()));
    }

    /// An ME's brightness as last set (full if never).
    pub fn brightness(&self, me: &MeName) -> Brightness {
        self.read(|s| s.on_air(me).brightness)
    }
    pub fn set_brightness(&self, me: &MeName, brightness: Brightness) {
        self.change(|s| s.clone().with_on_air(me, |kept| kept.with_brightness(brightness)));
    }

    /// The colours an ME keeps from now on (None: each scene in its own again).
    pub fn set_palette(&self, me: &MeName, palette: Option<Palette>) {
        self.change(|s| s.clone().with_on_air(me, |kept| kept.with_palette(palette)));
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
    use crate::testing::MemoryStore;

    /// A state in memory, and its store.
    pub fn in_memory(scenes: &[Scene]) -> (State, Arc<MemoryStore>) {
        let store = Arc::new(MemoryStore::default());
        (State::load(Box::new(store.clone()), scenes, AutoRestart(false)).unwrap(), store)
    }

    #[test]
    fn changes_reach_the_store_and_the_frame_loop() {
        let (st, store) = in_memory(&[]);
        let before = st.per_frame();
        st.set_selected(Some("x".into()));
        assert!(Arc::ptr_eq(&before, &st.per_frame()), "nothing the MEs read: the same");
        assert_eq!(store.saved().selected(), Some(&"x".into()));
        st.set_look(&"g/a".into(), SceneLook { frame_rate_cap: Some(crate::show::state::FrameRateCap { fps: 5.0, blend: true }), ..Default::default() });
        assert_eq!(st.per_frame().cap(&"g/a".into()).fps, 5.0);
        let n = store.saves();
        let preview = OnAir { program: None, preview: Some("y".into()) };
        st.set_on_air(&"A".into(), preview.clone());
        st.set_on_air(&"A".into(), preview.clone());
        assert_eq!(store.saves(), n + 1, "the same again: not saved again");
        st.start_measuring();
        st.set_on_air(&"A".into(), OnAir { program: Some("x".into()), preview: None });
        assert_eq!(st.on_air(&"A".into()), None, "measuring: neither used nor changed");
        st.stop_measuring();
        assert_eq!(st.on_air(&"A".into()), Some(preview));
    }

    #[test]
    fn where_the_timelines_were() {
        let (st, store) = in_memory(&[]);
        let at = |seconds: f64| BTreeMap::from([(SceneId::from("g/show"), seconds), (SceneId::from("g/other"), 0.0)]);
        st.set_timeline_positions(at(12.34567));
        assert_eq!(store.saved().timeline_positions(), &BTreeMap::from([(SceneId::from("g/show"), 12.346)]), "one at its start is not named");
        assert_eq!(ShowState::from_json(&store.saved().to_json()).unwrap(), store.saved());
        let saves = store.saves();
        st.set_timeline_positions(at(12.34567));
        assert_eq!(store.saves(), saves, "the same again: not saved again");
        st.start_measuring();
        st.set_timeline_positions(at(50.0));
        assert_eq!(store.saves(), saves, "a measuring run changes nothing");
        st.stop_measuring();
        st.forget_last();
        assert!(store.saved().timeline_positions().is_empty());
    }

    #[test]
    fn sel_that_is_gone_is_none() {
        let store = MemoryStore::new(ShowState::default().with_selected(Some(SceneId::from("g/gone"))));
        assert_eq!(State::load(Box::new(store), &[], AutoRestart(false)).unwrap().selected(), None);
    }
}
