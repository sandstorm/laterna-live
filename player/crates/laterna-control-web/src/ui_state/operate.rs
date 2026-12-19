//! Operate's state: the scenes (groups, controls, cost), the arrangement, the MEs, the controller, the beat, the log.

use std::collections::BTreeMap;

use laterna_core::api::command::{BankId, ControllerView, MeId, SceneId};
use laterna_core::api::snapshot::{BeatPage, Param, ParamKind, SceneInfo, Snapshot};
use laterna_core::ports::SourceKind;
use laterna_core::show::config::MeName;
use laterna_core::show::settings::{AlwaysOnTop, AutoRestart, EditorReload, WindowMode};
use laterna_core::show::state::{Animations, PRESETS, Role, ShowState, Values};
use serde::Serialize;
use ts_rs::TS;

use super::me::Me;
use super::ms;
use crate::images::ImageLibrary;

/// What the UI knows besides the snapshot.
pub struct Extra<'a> {
    /// the editor is there (scenes of cables get an edit link; thumbnails are served)
    pub editor: bool,
    pub images: &'a ImageLibrary,
    /// which UI this program serves (an open one loads itself again when it meets another)
    pub build: &'a str,
}

/// The whole show as Operate sees it.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UiState {
    pub build: String,
    pub groups: Vec<Group>,
    /// the scenes (one column each), in the catalog's order
    pub scenes: Vec<Scene>,
    /// the show's state; Operate reads its arrangement from it
    pub show_state: ShowState,
    pub mes: Vec<Me>,
    /// the ME Operate works on (index into `mes`)
    pub active_me: MeId,
    pub log: Vec<String>,
    /// the cables editor is there
    pub editor: bool,
    pub controller: Controller,
    /// the selected scene (SEL), shared with the APC
    pub selected: Option<SceneId>,
    pub beat: BeatPage,
    /// the DeckLink setup runs and has taken the DeckLink outputs off air
    pub setup_off_air: bool,
    /// a scene saved in the editor reloads on preview only, or on program too
    pub editor_reload: EditorReload,
    /// the multiview window floats above other windows
    pub always_on_top: AlwaysOnTop,
    /// with windows (the multiview, output windows), or without
    pub window_mode: WindowMode,
}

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
    /// index into `UiState.groups`
    pub group: usize,
    pub role: Role,
    /// restart on take, as the scene's folder says (the arrangement may say otherwise)
    pub auto_restart: AutoRestart,
    /// what a frame takes (null: it has not run)
    pub cost: Option<Cost>,
    /// why it does not run
    pub note: Option<String>,
    pub kind: SourceKind,
    pub params: Vec<Param>,
    /// an image control's choices (the files of the scene's folder and the show's images/); null without one
    pub images: Option<Vec<String>>,
    /// the values set (the others are at their defaults)
    pub values: Values,
    /// what moves a value (the beat or the sound)
    pub animations: Animations,
    /// the values that follow something, as they are now
    pub animation_values: Values,
    /// where a colour's hue fader is, 0..1
    pub hues: BTreeMap<String, f64>,
    /// which of the preset slots hold something
    pub presets: [bool; PRESETS],
    /// the controls are those its running source offers (a cables patch's: once it ran)
    pub params_known: bool,
    /// the editor's address of a cables scene
    pub edit: Option<String>,
    /// its screenshot's address
    pub thumb: Option<String>,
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

/// The hardware controller (the APC).
#[derive(Serialize, TS)]
pub struct Controller {
    /// the device's name; null: none connected
    pub device: Option<String>,
    pub me: MeName,
    pub bank: BankId,
    pub selected: Option<SceneId>,
    /// faders 1..9 (the last one the ME's brightness)
    pub faders: Vec<ControllerFader>,
}

#[derive(Serialize, TS)]
pub struct ControllerFader {
    pub label: String,
    /// the value it moves, 0..1 of its range
    pub value: f64,
    /// where the hardware fader is (null: not moved since it connected)
    pub hw: Option<f64>,
    /// it has picked up the value
    pub caught: bool,
}

/// Operate's state of the snapshot.
pub fn state(snapshot: &Snapshot, extra: &Extra) -> UiState {
    UiState {
        build: extra.build.to_string(),
        groups: snapshot.groups.iter().map(|group| Group { name: group.name.clone(), auto_restart: group.auto_restart }).collect(),
        scenes: snapshot.scenes.iter().zip(&snapshot.info).map(|(scene, info)| self::scene(snapshot, scene, info, extra)).collect(),
        show_state: (*snapshot.state).clone(),
        mes: snapshot.mes.iter().map(|me| Me::of(me, snapshot)).collect(),
        active_me: snapshot.active_me,
        log: snapshot.log.clone(),
        editor: extra.editor,
        controller: controller(&snapshot.controller),
        selected: snapshot.selected().map(SceneId::from),
        beat: snapshot.beat.page.clone(),
        setup_off_air: snapshot.outputs.setup.as_ref().is_some_and(|setup| setup.off_air),
        editor_reload: snapshot.editor_reload,
        always_on_top: snapshot.always_on_top,
        window_mode: snapshot.window_mode,
    }
}

/// A scene with what the show knows about it, its values and its links (editor, screenshot).
fn scene(snapshot: &Snapshot, scene: &laterna_core::show::catalog::Scene, info: &SceneInfo, extra: &Extra) -> Scene {
    let id = &scene.id;
    let url = id.replace(' ', "%20");
    let has_images = info.params.iter().any(|param| param.kind == ParamKind::Image);
    Scene {
        id: SceneId(id.clone()),
        name: scene.name.clone(),
        group: scene.group,
        role: snapshot.state.role(id),
        auto_restart: info.auto_restart,
        cost: info.cost.map(|(cost, live)| Cost { ms: ms(cost.mean), cpu_ms: ms(cost.cpu), max_ms: ms(cost.max), turn_ms: ms(cost.turn), fps: cost.fps, gpu_ms: cost.gpu.map(ms), live }),
        note: info.note.clone(),
        kind: info.kind,
        params: info.params.clone(),
        images: has_images.then(|| extra.images.image_choices(&snapshot.scenes, id)),
        values: snapshot.state.values(id),
        animations: snapshot.state.animations(id),
        animation_values: info.animation_values.clone(),
        hues: info.hues.clone(),
        presets: snapshot.state.presets(id),
        params_known: info.params_known,
        edit: (extra.editor && info.kind == SourceKind::Cables).then(|| format!("/edit/{}", url)),
        thumb: extra.editor.then(|| extra.images.screenshot(&snapshot.scenes, id)).flatten().map(|(ext, saved)| format!("/patch/{}/screenshot.{}?t={}", url, ext, saved)),
    }
}

/// The controller as Operate shows it (banks counted from 1).
pub fn controller(view: &ControllerView) -> Controller {
    Controller {
        device: view.device.clone(),
        me: view.me.clone(),
        bank: view.bank,
        selected: view.selected.clone(),
        faders: view.faders.iter().map(|fader| ControllerFader { label: fader.label.clone(), value: fader.value, hw: fader.hw, caught: fader.caught }).collect(),
    }
}
