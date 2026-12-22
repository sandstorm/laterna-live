//! The 3D view of a clip with a camera (the laterna camera v1): its scene seen from an editor camera, with the shot camera, its path
//! and keys drawn into the picture. Asked for again and again while a page shows it (`ShowCommand::ViewScene`, it holds for
//! `VIEWED_FOR`); its newest picture is in the snapshot (`ScenePicture`). Never on an output: it is rendered apart from the MEs.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::api::command::SceneId;
use crate::show::timeline::ClipId;

/// How long a request holds: a page that is gone (or closed the view) asks nothing more, and the view stops.
pub const VIEWED_FOR: Duration = Duration::from_secs(2);

/// A camera as its eight values (laterna-algo-camera's `Camera`): where it is, the point it looks at, its roll and vertical field
/// of view in degrees.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CameraView {
    pub pos: [f64; 3],
    pub target: [f64; 3],
    pub roll: f64,
    pub fov: f64,
}

/// What the 3D view shows: the clip `clip` of the timeline `timeline` at the moment `at` (seconds of the timeline), seen from `eye`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub struct SceneViewRequest {
    pub timeline: SceneId,
    pub clip: ClipId,
    pub at: f64,
    /// the editor camera; None: through the shot camera, as the clip shows it
    pub eye: Option<CameraView>,
    /// the camera key that is selected (seconds after the clip's start): drawn brighter
    #[serde(default)]
    pub selected: Option<f64>,
    /// a ground grid under the subject
    #[serde(default)]
    pub grid: bool,
}

/// The 3D view's newest picture.
#[derive(Clone, PartialEq, Debug)]
pub struct ScenePicture {
    /// counts up with every picture
    pub number: u64,
    pub jpeg: Vec<u8>,
    pub size: (u32, u32),
    /// what it shows
    pub request: SceneViewRequest,
}
