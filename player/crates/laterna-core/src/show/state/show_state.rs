//! `ShowState`: what a show keeps between two runs, as one value of parts, and its JSON (`<show>/state.json`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use laterna_show_types::ids::{MeName, SceneId};
use super::arrangement::Arrangement;
use super::beat::BeatSettings;
use super::lenient;
use super::playlist::Playlist;
use super::on_air::{MeOnAir, OnAir};
use super::scene_controls::SceneControls;
use super::scene_look::{Role, SceneLook};
use super::song_folders::SongFolders;
use super::sound_outputs::SoundOutputs;

/// The format's version, written into every file; a file of another version is not read.
pub const VERSION: u32 = 4;

/// What a show keeps between two runs. Its JSON:
///
/// ```json
/// {"version": 4, "arrangement": {"order", "buttons", "banks"}, "scenes": {id: look}, "controls": {id: controls},
///  "onAir": {ME: {"program", "preview", "brightness", "palette"}}, "selected": id | null, "beat": {…} | null, "sound": {…} | null,
///  "timelinePositions": {id: seconds}, "songFolders": ["/music/set"], "music": {…}}
/// ```
/// A scene not in "scenes" is a background with nothing set. A value or animation that does not parse is left out
/// with a warning (`lenient`); so is a key this version does not know.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ShowState {
    version: u32,
    /// the grid's layout: columns' order, buttons, banks; the page edits it as a whole
    pub(super) arrangement: Arrangement,
    /// how the operator set up each scene (a scene not named: the default look)
    pub(super) scenes: BTreeMap<SceneId, SceneLook>,
    /// each scene's control values, animations and presets (a scene not named: all at their defaults)
    pub(super) controls: BTreeMap<SceneId, SceneControls>,
    /// per ME: what was on air, its brightness, the colours it keeps (an ME not named: black, full brightness)
    pub(super) on_air: BTreeMap<MeName, MeOnAir>,
    /// the SEL scene, whose controls a SEL strip and the faders show (None: none)
    pub(super) selected: Option<SceneId>,
    /// the beat's input and smoothing as last chosen (None: never)
    pub(super) beat: Option<BeatSettings>,
    /// where songs are heard, as last chosen (None: never)
    pub(super) sound: Option<SoundOutputs>,
    /// where each timeline was, in seconds (one not named: at its start)
    pub(super) timeline_positions: BTreeMap<SceneId, f64>,
    /// folders whose sound files the timelines and the music player may use
    pub(super) song_folders: SongFolders,
    /// the music player: its playlist, where it stands, how it plays
    pub(super) music: Playlist,
}

impl Default for ShowState {
    fn default() -> ShowState {
        ShowState {
            version: VERSION,
            arrangement: Arrangement::default(),
            scenes: BTreeMap::new(),
            controls: BTreeMap::new(),
            on_air: BTreeMap::new(),
            selected: None,
            beat: None,
            sound: None,
            timeline_positions: BTreeMap::new(),
            song_folders: SongFolders::default(),
            music: Playlist::default(),
        }
    }
}

static NO_LOOK: SceneLook = SceneLook { role: Role::Background, name: None, auto_restart: None, automix: None, frame_rate_cap: None, render_scale: None, audio_gain: None };
static NO_CONTROLS: SceneControls = SceneControls { values: BTreeMap::new(), harmony: None, animations: BTreeMap::new(), last_animations: BTreeMap::new(), presets: BTreeMap::new(), pinned: std::collections::BTreeSet::new() };

impl ShowState {
    /// From JSON (a file, a test) of this version; what is not understood is left out (`lenient`, `cleaned`).
    pub fn from_json(json: &Value) -> Result<ShowState, String> {
        let version = json.get("version").and_then(Value::as_u64);
        if version != Some(VERSION as u64) {
            return Err(format!("version {}: this program reads version {}", version.map_or("none".to_string(), |v| v.to_string()), VERSION));
        }
        let state = ShowState::deserialize(lenient::without_wrong(json.clone())).map_err(|e| e.to_string())?;
        Ok(state.cleaned())
    }

    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    /// Only what makes sense (each part's `cleaned`), and no scene or ME with nothing set.
    fn cleaned(self) -> ShowState {
        let scenes = self.scenes.into_iter().map(|(id, look)| (id, look.cleaned())).filter(|(_, look)| !look.is_default()).collect();
        let controls = self.controls.into_iter().map(|(id, controls)| (id, controls.cleaned())).filter(|(_, controls)| !controls.is_empty()).collect();
        let on_air = self.on_air.into_iter().map(|(me, on_air)| (me, MeOnAir { brightness: on_air.brightness.rounded(), ..on_air })).collect();
        let beat = self.beat.map(BeatSettings::cleaned);
        let sound = self.sound.map(SoundOutputs::cleaned);
        let timeline_positions = cleaned_positions(self.timeline_positions);
        let song_folders = self.song_folders.cleaned();
        let music = self.music.cleaned();
        ShowState { version: VERSION, arrangement: self.arrangement.cleaned(), scenes, controls, on_air, beat, sound, timeline_positions, song_folders, music, ..self }
    }

    /// The grid's layout.
    pub fn arrangement(&self) -> &Arrangement {
        &self.arrangement
    }

    /// With the page's arrangement; the rest (looks, controls, …) stays.
    pub fn with_arrangement(self, arrangement: Arrangement) -> ShowState {
        ShowState { arrangement: arrangement.cleaned(), ..self }
    }

    /// How the operator set up `scene`.
    pub fn look(&self, scene: &SceneId) -> &SceneLook {
        self.scenes.get(scene).unwrap_or(&NO_LOOK)
    }

    pub fn with_look(mut self, scene: &SceneId, look: SceneLook) -> ShowState {
        let look = look.cleaned();
        if look.is_default() {
            self.scenes.remove(scene);
        } else {
            self.scenes.insert(scene.clone(), look);
        }
        self
    }

    /// The controls of `scene` as set.
    pub fn controls(&self, scene: &SceneId) -> &SceneControls {
        self.controls.get(scene).unwrap_or(&NO_CONTROLS)
    }

    /// With the controls of `scene` as `change` makes them of what they are.
    pub fn with_controls(mut self, scene: &SceneId, change: impl FnOnce(SceneControls) -> SceneControls) -> ShowState {
        let changed = change(self.controls.remove(scene).unwrap_or_default());
        if !changed.is_empty() {
            self.controls.insert(scene.clone(), changed);
        }
        self
    }

    /// An ME as it was left (an ME not named: black, full brightness).
    pub fn on_air(&self, me: &MeName) -> MeOnAir {
        self.on_air.get(me).cloned().unwrap_or_default()
    }

    /// With an ME as `change` makes it of what it is.
    pub fn with_on_air(mut self, me: &MeName, change: impl FnOnce(MeOnAir) -> MeOnAir) -> ShowState {
        let changed = change(self.on_air(me));
        self.on_air.insert(me.clone(), changed);
        self
    }

    /// With nothing known on the MEs' programs and previews (their brightness stays).
    pub fn without_on_air(self) -> ShowState {
        let on_air = self.on_air.into_iter().map(|(me, on_air)| (me, MeOnAir { brightness: on_air.brightness, ..MeOnAir::default() })).collect();
        ShowState { on_air, ..self }
    }

    /// With nothing on the MEs' programs and previews; their brightness and the colours they keep stay.
    pub fn without_programs(self) -> ShowState {
        let on_air = self.on_air.into_iter().map(|(me, on_air)| (me, on_air.with_on_air(OnAir::default()))).collect();
        ShowState { on_air, ..self }
    }

    /// These MEs (old name, new name) keep their banks, buttons, brightness and what was on them.
    pub fn with_mes_renamed(mut self, renamed: &[(MeName, MeName)]) -> ShowState {
        let moved: Vec<_> = renamed.iter().filter_map(|(old, new)| Some((new.clone(), self.on_air.remove(old)?))).collect();
        self.on_air.extend(moved);
        ShowState { arrangement: self.arrangement.with_mes_renamed(renamed), ..self }
    }

    /// The SEL scene.
    pub fn selected(&self) -> Option<&SceneId> {
        self.selected.as_ref()
    }

    pub fn with_selected(self, selected: Option<SceneId>) -> ShowState {
        ShowState { selected, ..self }
    }

    /// The beat's input and smoothing, as last chosen (None: never).
    pub fn beat(&self) -> Option<&BeatSettings> {
        self.beat.as_ref()
    }

    pub fn with_beat(self, beat: BeatSettings) -> ShowState {
        ShowState { beat: Some(beat), ..self }
    }

    /// Where songs are heard.
    pub fn sound(&self) -> SoundOutputs {
        self.sound.clone().unwrap_or_default()
    }

    pub fn with_sound(self, sound: SoundOutputs) -> ShowState {
        ShowState { sound: Some(sound.cleaned()), ..self }
    }

    /// The folders whose sound files the timelines may use, beside those in their own.
    pub fn song_folders(&self) -> &SongFolders {
        &self.song_folders
    }

    pub fn with_song_folders(self, song_folders: SongFolders) -> ShowState {
        ShowState { song_folders, ..self }
    }

    /// The music player.
    pub fn music(&self) -> &Playlist {
        &self.music
    }

    pub fn with_music(self, music: Playlist) -> ShowState {
        ShowState { music, ..self }
    }

    /// Where each timeline was, in seconds (one not named: at its start).
    pub fn timeline_positions(&self) -> &BTreeMap<SceneId, f64> {
        &self.timeline_positions
    }

    pub fn with_timeline_positions(self, positions: BTreeMap<SceneId, f64>) -> ShowState {
        ShowState { timeline_positions: cleaned_positions(positions), ..self }
    }

    /// Whether `scene` has a button on `row` of ME `me` (`Buttons::shown`, by its role where not set).
    pub fn visible(&self, me: &MeName, row: super::buttons::Row, scene: &SceneId) -> bool {
        self.arrangement.buttons.shown(me, row, scene, self.look(scene).role)
    }
}

/// To the millisecond, without those at their start.
fn cleaned_positions(positions: BTreeMap<SceneId, f64>) -> BTreeMap<SceneId, f64> {
    let rounded = positions.into_iter().map(|(id, at)| (id, (at * 1000.0).round() / 1000.0));
    rounded.filter(|(_, at)| at.is_finite() && *at > 0.0).collect()
}

#[cfg(test)]
mod tests;
