//! What an ME shows of its mixing: the scenes on program and preview, its fade to black, its DSKs.

use std::time::Duration;

use laterna_show_types::ids::SceneId;
use serde::Serialize;

use crate::api::DskCommand;
use crate::settings::TransitionRate;

/// The scene on program.
#[derive(Clone, PartialEq, Debug)]
pub struct OnProgram {
    pub scene: SceneId,
    /// how long its frame took to render
    pub render_time: Duration,
}

/// The scene on preview.
#[derive(Clone, PartialEq, Debug)]
pub struct OnPreview {
    pub scene: SceneId,
    pub render_time: Duration,
    /// it waits at its first frame until taken (restart on take)
    pub held: bool,
}

/// The ME's fade to black.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FadeToBlack {
    /// how black now, 0..1
    pub level: f64,
    /// going (or gone) to black
    pub on: bool,
    pub rate: TransitionRate,
}

/// What a DSK (downstream key) does.
#[derive(Clone, Default, Debug)]
pub struct DskView {
    /// its scene
    pub source: Option<SceneId>,
    /// on air (or fading on)
    pub on_air: bool,
    /// 0..1 now
    pub level: f64,
    /// armed: goes on or off air with the next take
    pub tie: bool,
    pub rate: TransitionRate,
}

impl DskView {
    /// Its button for `scene` pressed: armed with it, or disarmed when it is armed with it already.
    pub fn arm(&self, scene: SceneId) -> DskCommand {
        let armed = !(self.tie && self.source.as_ref() == Some(&scene));
        DskCommand::Arm { scene, armed }
    }

    /// CUT pressed: off air when it is on, else on.
    pub fn cut(&self) -> DskCommand {
        DskCommand::Cut { on_air: !self.on_air }
    }

    /// AUTO pressed: fades off when it is on, else on.
    pub fn auto(&self) -> DskCommand {
        DskCommand::Auto { on_air: !self.on_air }
    }

    /// It shows (on air, or fading).
    pub fn shows(&self) -> bool {
        self.on_air || self.level > 0.0
    }
}
