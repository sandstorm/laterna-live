//! The state of the show as a page has it, in six parts. What changes by itself is apart from what stays until somebody
//! changes it: a page gets again what has changed (`parts`).

use std::collections::BTreeMap;

use laterna_show_types::ids::{ControlName, MeId, SceneId};
use laterna_core::api::command::ControllerView;
use laterna_core::api::speed_editor::SpeedEditorView;
use laterna_core::api::render_job::RenderJobView;
use laterna_core::api::snapshot::{BeatPage, Param, ParamKind, SceneInfo, Snapshot};
use laterna_core::ports::SourceKind;
use laterna_core::show::settings::{AutoRestart, EditorReload, ShowMode, WindowMode};
use laterna_show_types::controls::Values;
use laterna_core::show::state::{Arrangement, SceneControls, SceneLook};
use serde::Serialize;
use ts_rs::TS;

use super::me::Me;
use super::ms;
use super::music::{music, MusicPart};
use super::sound::{sound, SoundPart};
use super::timeline::TimelineState;
use crate::images::ImageLibrary;

/// What the UI knows besides the snapshot.
pub struct Extra<'a> {
    /// the editor is there (scenes of cables get an edit link; thumbnails are served)
    pub editor: bool,
    pub images: &'a ImageLibrary,
    /// which UI this program serves (an open one loads itself again when it meets another)
    pub build: &'a str,
    /// what the start before this one left to say: that it was a restart after a crash, or an Apply or another show that did not start, and why
    pub start_note: Option<String>,
}

/// The whole show.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UiState {
    pub show: ShowPart,
    pub controls: ControlsPart,
    pub live: LivePart,
    pub timelines: TimelinesPart,
    pub sound: SoundPart,
    pub music: MusicPart,
    pub log: LogPart,
}

/// What there is and how it is arranged: the scenes, the grid, the selection, the settings.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ShowPart {
    pub build: String,
    /// what the start before this one left to say: that it was a restart after a crash, or an Apply or another show that did not start, and why
    pub start_note: Option<String>,
    pub groups: Vec<Group>,
    /// the scenes (one column each), in the catalog's order
    pub scenes: Vec<Scene>,
    /// the grid's layout: columns' order, buttons, banks
    pub arrangement: Arrangement,
    /// the selected scene (SEL), shared with the APC
    pub selected: Option<SceneId>,
    /// the ME Operate works on (index into `LivePart.mes`)
    pub active_me: MeId,
    /// the cables editor is there
    pub editor: bool,
    /// the DeckLink setup runs and has taken the DeckLink outputs off air
    pub setup_off_air: bool,
    /// the installation can be changed, or not
    pub mode: ShowMode,
    /// a scene saved in the editor reloads on preview only, or on program too
    pub editor_reload: EditorReload,
    /// with windows, or without
    pub window_mode: WindowMode,
}

/// What is set in each scene: values, animations, presets (an empty one: nothing is).
#[derive(Serialize, TS)]
#[serde(transparent)]
pub struct ControlsPart(pub BTreeMap<SceneId, SceneControls>);

/// What changes by itself while the show runs.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LivePart {
    pub mes: Vec<Me>,
    pub beat: BeatPage,
    pub controller: ControllerView,
    /// the Speed Editor: what it reports, the page that edits with it, its lights
    pub speed_editor: SpeedEditorView,
    /// the render started from Setup ("Show"), as it last said (null: there was none)
    pub render_job: Option<RenderJobView>,
    /// only the scenes that have run, or have values that move or hues
    pub scenes: BTreeMap<SceneId, SceneActivity>,
}

/// The scenes that are timelines.
#[derive(Serialize, TS)]
#[serde(transparent)]
pub struct TimelinesPart(pub Vec<TimelineState>);

/// The log's last lines.
#[derive(Serialize, TS)]
#[serde(transparent)]
pub struct LogPart(pub Vec<String>);

/// A folder of scenes.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub name: String,
    /// its scenes restart on take, or not (null: by role)
    pub auto_restart: Option<AutoRestart>,
}

/// A scene of the catalog with what its source says about it.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Scene {
    pub id: SceneId,
    pub name: String,
    /// index into `ShowPart.groups`
    pub group: usize,
    /// how the operator set it up (role, name, restart on take, frame rate cap, render scale)
    pub look: SceneLook,
    /// restart on take, as the scene's folder says (its look may say otherwise)
    pub auto_restart: AutoRestart,
    /// why it does not run
    pub note: Option<String>,
    pub kind: SourceKind,
    pub params: Vec<Param>,
    /// an image control's choices (the files of the scene's folder and the show's images/); null without one
    pub images: Option<Vec<String>>,
    /// the controls are those its running source offers (a cables patch's: once it ran)
    pub params_known: bool,
    /// it has the laterna camera v1's eight controls: the camera pad and camera paths are for it
    pub camera: bool,
    /// the editor's address of a cables scene
    pub edit: Option<String>,
    /// its thumbnail's address
    pub thumbnail: Option<String>,
}

/// What changes by itself in a scene.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SceneActivity {
    /// what a frame takes (null: it has not run)
    pub cost: Option<Cost>,
    /// the values that follow something, as they are now
    pub animation_values: Values,
    /// where a colour's hue fader is, 0..1
    pub hues: BTreeMap<ControlName, f64>,
}

/// What a frame of a scene takes, in ms.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Cost {
    pub ms: f64,
    pub cpu_ms: f64,
    pub max_ms: f64,
    /// waiting for its turn on the GPU
    pub turn_ms: f64,
    pub fps: f32,
    pub gpu_ms: Option<f64>,
    /// measured in the last seconds (it runs)
    pub live: bool,
}

/// The state of the snapshot.
pub fn state(snapshot: &Snapshot, extra: &Extra) -> UiState {
    UiState {
        show: show(snapshot, extra),
        controls: ControlsPart(snapshot.scenes.iter().map(|scene| (scene.id.clone(), snapshot.state.controls(&scene.id).clone())).collect()),
        live: live(snapshot),
        timelines: TimelinesPart(snapshot.timelines.iter().map(TimelineState::of).collect()),
        sound: sound(snapshot),
        music: music(snapshot),
        log: LogPart(snapshot.log.clone()),
    }
}

fn show(snapshot: &Snapshot, extra: &Extra) -> ShowPart {
    ShowPart {
        build: extra.build.to_string(),
        start_note: extra.start_note.clone(),
        groups: snapshot.groups.iter().map(|group| Group { name: group.name.clone(), auto_restart: group.auto_restart }).collect(),
        scenes: snapshot.scenes.iter().zip(&snapshot.info).map(|(scene, info)| self::scene(snapshot, scene, info, extra)).collect(),
        arrangement: snapshot.state.arrangement().clone(),
        selected: snapshot.selected().cloned(),
        active_me: snapshot.active_me,
        editor: extra.editor,
        setup_off_air: snapshot.outputs.setup.as_ref().is_some_and(|setup| setup.off_air),
        mode: snapshot.mode,
        editor_reload: snapshot.editor_reload,
        window_mode: snapshot.window_mode,
    }
}

fn live(snapshot: &Snapshot) -> LivePart {
    let scenes = snapshot.scenes.iter().zip(&snapshot.info).filter_map(|(scene, info)| Some((scene.id.clone(), activity(info)?)));
    LivePart {
        mes: snapshot.mes.iter().map(|me| Me::of(me, snapshot)).collect(),
        beat: snapshot.beat.page.clone(),
        controller: snapshot.controller.clone(),
        speed_editor: snapshot.speed_editor.clone(),
        render_job: snapshot.render_job.as_deref().cloned(),
        scenes: scenes.collect(),
    }
}

/// A scene with what the show knows about it and its links (editor, thumbnail).
fn scene(snapshot: &Snapshot, scene: &laterna_core::show::catalog::Scene, info: &SceneInfo, extra: &Extra) -> Scene {
    let id = &scene.id;
    let url = id.as_str().replace(' ', "%20");
    let has_images = info.params.iter().any(|param| param.kind == ParamKind::Image);
    Scene {
        id: id.clone(),
        name: scene.name.clone(),
        group: scene.group,
        look: snapshot.state.look(id).clone(),
        auto_restart: info.auto_restart,
        note: info.note.clone(),
        kind: info.kind,
        params: info.params.clone(),
        images: has_images.then(|| extra.images.image_choices(&snapshot.scenes, id.as_str())),
        params_known: info.params_known,
        camera: info.camera,
        edit: (extra.editor && info.kind == SourceKind::Cables).then(|| format!("/edit/{}", url)),
        thumbnail: extra.editor.then(|| extra.images.thumbnail(&snapshot.scenes, id.as_str())).flatten().map(|(ext, saved)| format!("/patch/{}/thumbnail.{}?t={}", url, ext, saved)),
    }
}

/// None: it has not run, and nothing in it moves.
fn activity(info: &SceneInfo) -> Option<SceneActivity> {
    let none = info.cost.is_none() && info.animation_values.is_empty() && info.hues.is_empty();
    (!none).then(|| SceneActivity {
        cost: info.cost.map(|(cost, live)| Cost { ms: ms(cost.mean), cpu_ms: ms(cost.cpu), max_ms: ms(cost.max), turn_ms: ms(cost.turn), fps: cost.fps, gpu_ms: cost.gpu.map(ms), live }),
        animation_values: info.animation_values.clone(),
        hues: info.hues.clone(),
    })
}
