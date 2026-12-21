//! The state as it goes to a page: only what changed since the page's last message. A part goes whole, but of the controls
//! only the scenes whose controls changed: a fader moved in one scene does not send all the others. `StateJson` is the
//! state as JSON, built once per snapshot; `since` gives what a page does not have yet.

use std::collections::BTreeMap;

use laterna_core::api::command::SceneId;
use serde::Serialize;
use serde_json::value::{to_raw_value, RawValue};
use ts_rs::TS;

use super::music::MusicPart;
use super::operate::{ControlsPart, LivePart, LogPart, ShowPart, TimelinesPart, UiState};
use super::sound::SoundPart;

/// Each scene's controls as JSON.
type ControlsJson = BTreeMap<SceneId, Box<RawValue>>;

/// A `UiState` as JSON, in what is sent on its own.
pub struct StateJson {
    show: Box<RawValue>,
    controls: ControlsJson,
    live: Box<RawValue>,
    timelines: Box<RawValue>,
    sound: Box<RawValue>,
    music: Box<RawValue>,
    /// the music as `since` compares it
    music_without_time: Box<RawValue>,
    log: Box<RawValue>,
}

/// The parts of a `UiState` that changed; one that is not there is as it was.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StateParts {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<ShowPart>")]
    show: Option<Box<RawValue>>,
    /// only the scenes whose controls changed, each one's whole; which scenes there are says `show`
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<ControlsPart>")]
    controls: Option<ControlsJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<LivePart>")]
    live: Option<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<TimelinesPart>")]
    timelines: Option<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<SoundPart>")]
    sound: Option<Box<RawValue>>,
    /// not because a song plays on: the page counts
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<MusicPart>")]
    music: Option<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<LogPart>")]
    log: Option<Box<RawValue>>,
}

impl StateJson {
    pub fn of(state: &UiState) -> StateJson {
        StateJson {
            show: json(&state.show),
            controls: state.controls.0.iter().map(|(scene, controls)| (scene.clone(), json(controls))).collect(),
            live: json(&state.live),
            timelines: json(&state.timelines),
            sound: json(&state.sound),
            music: json(&state.music),
            music_without_time: json(&state.music.without_time()),
            log: json(&state.log),
        }
    }

    /// Everything: a page's first message.
    pub fn whole(&self) -> StateParts {
        StateParts {
            show: Some(self.show.clone()),
            controls: Some(self.controls.clone()),
            live: Some(self.live.clone()),
            timelines: Some(self.timelines.clone()),
            sound: Some(self.sound.clone()),
            music: Some(self.music.clone()),
            log: Some(self.log.clone()),
        }
    }

    /// What is not as in `last` (None: all of it is).
    pub fn since(&self, last: &StateJson) -> Option<StateParts> {
        let parts = StateParts {
            show: changed(&self.show, &last.show),
            controls: changed_controls(&self.controls, &last.controls),
            live: changed(&self.live, &last.live),
            timelines: changed(&self.timelines, &last.timelines),
            sound: changed(&self.sound, &last.sound),
            music: changed(&self.music_without_time, &last.music_without_time).map(|_| self.music.clone()),
            log: changed(&self.log, &last.log),
        };
        let any = parts.controls.is_some() || [&parts.show, &parts.live, &parts.timelines, &parts.sound, &parts.music, &parts.log].into_iter().any(Option::is_some);
        any.then_some(parts)
    }
}

/// (Its default, null, never comes about: these types all have JSON.)
fn json(value: &impl Serialize) -> Box<RawValue> {
    to_raw_value(value).unwrap_or_default()
}

fn changed(now: &RawValue, last: &RawValue) -> Option<Box<RawValue>> {
    (now.get() != last.get()).then(|| now.to_owned())
}

/// The scenes whose controls are others than in `last`, new scenes too.
fn changed_controls(now: &ControlsJson, last: &ControlsJson) -> Option<ControlsJson> {
    let same = |scene: &SceneId, controls: &RawValue| last.get(scene).is_some_and(|before| before.get() == controls.get());
    let changed: ControlsJson = now.iter().filter(|(scene, controls)| !same(scene, controls)).map(|(scene, controls)| (scene.clone(), controls.clone())).collect();
    (!changed.is_empty()).then_some(changed)
}
