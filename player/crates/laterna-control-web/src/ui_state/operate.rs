//! Operate's state: the scenes (groups, controls, cost), the layout, the MEs, the controller, the beat, the log.

use std::collections::BTreeMap;

use laterna_core::api::command::ControllerView;
use laterna_core::api::snapshot::{BeatPage, Param, ParamKind, SceneInfo, Snapshot};
use laterna_core::show::state::{Follows, Role, ShowState, Values, PRESETS};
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
    pub entries: Vec<Scene>,
    /// the show's state; Operate reads its layout (`Layout`) from it
    pub layout: ShowState,
    pub mes: Vec<Me>,
    /// the ME Operate works on (index into `mes`)
    pub active: usize,
    pub log: Vec<String>,
    /// the cables editor is there
    pub editor: bool,
    pub controller: Controller,
    /// the selected scene (SEL), shared with the APC
    pub sel: Option<String>,
    pub beat: BeatPage,
    /// the DeckLink setup runs and has taken the DeckLink outputs off air
    pub setup_off_air: bool,
    /// a scene saved in the editor reloads on air too
    pub reload_pgm: bool,
    /// the multiview window floats above other windows
    pub on_top: bool,
    /// there is a multiview window
    pub multiview: bool,
}

/// A folder of scenes.
#[derive(Serialize, TS)]
pub struct Group {
    pub name: String,
    /// restart on take for its scenes (null: by role)
    pub restart: Option<bool>,
}

/// A scene of the catalog with what its source says about it.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Scene {
    pub id: String,
    pub name: String,
    /// index into `UiState.groups`
    pub group: usize,
    pub role: Role,
    /// restart on take, as the scene's folder says (the layout may say otherwise)
    pub restart: bool,
    /// what a frame takes (null: it has not run)
    pub cost: Option<Cost>,
    /// why it does not run
    pub note: Option<String>,
    /// "cables", "isf", "shadertoy"
    pub kind: String,
    pub params: Vec<Param>,
    /// an image control's choices (the files of the scene's folder and the show's images/); null without one
    pub images: Option<Vec<String>>,
    /// the values set (the others are at their defaults)
    pub values: Values,
    /// what a value follows (the beat or the sound)
    pub anims: Follows,
    /// the values that follow something, as they are now
    pub anim_values: Values,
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
    pub me: String,
    /// counted from 1
    pub bank: usize,
    pub sel: Option<String>,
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
pub fn state(s: &Snapshot, x: &Extra) -> UiState {
    UiState {
        build: x.build.to_string(),
        groups: s.groups.iter().map(|g| Group { name: g.name.clone(), restart: g.restart }).collect(),
        entries: s.scenes.iter().zip(&s.info).map(|(scene, info)| self::scene(s, scene, info, x)).collect(),
        layout: (*s.state).clone(),
        mes: s.mes.iter().map(|m| Me::of(m, s)).collect(),
        active: s.active,
        log: s.log.clone(),
        editor: x.editor,
        controller: controller(&s.controller),
        sel: s.sel().map(String::from),
        beat: s.beat.page.clone(),
        setup_off_air: s.outputs.setup.as_ref().is_some_and(|w| w.off_air),
        reload_pgm: s.reload_on_air,
        on_top: s.on_top,
        multiview: s.multiview,
    }
}

fn scene(s: &Snapshot, scene: &laterna_core::show::catalog::Scene, info: &SceneInfo, x: &Extra) -> Scene {
    let id = &scene.id;
    let url = id.replace(' ', "%20");
    let has_images = info.params.iter().any(|p| p.kind == ParamKind::Image);
    Scene {
        id: id.clone(),
        name: scene.name.clone(),
        group: scene.group,
        role: s.state.role(id),
        restart: info.restart,
        cost: info.cost.map(|(c, live)| Cost { ms: ms(c.mean), cpu_ms: ms(c.cpu), max_ms: ms(c.max), turn_ms: ms(c.turn), fps: c.fps, gpu_ms: c.gpu.map(ms), live }),
        note: info.note.clone(),
        kind: info.kind.to_string(),
        params: info.params.clone(),
        images: has_images.then(|| x.images.image_choices(&s.scenes, id)),
        values: s.state.values(id),
        anims: s.state.follows(id),
        anim_values: info.follow_values.clone(),
        hues: info.hues.clone(),
        presets: s.state.presets(id),
        params_known: info.params_known,
        edit: (x.editor && info.kind == "cables").then(|| format!("/edit/{}", url)),
        thumb: x.editor.then(|| x.images.screenshot(&s.scenes, id)).flatten().map(|(ext, t)| format!("/patch/{}/screenshot.{}?t={}", url, ext, t)),
    }
}

pub fn controller(c: &ControllerView) -> Controller {
    Controller {
        device: c.device.clone(),
        me: c.me.clone(),
        bank: c.bank + 1,
        sel: c.sel.clone(),
        faders: c.faders.iter().map(|f| ControllerFader { label: f.label.clone(), value: f.value, hw: f.hw, caught: f.caught }).collect(),
    }
}
