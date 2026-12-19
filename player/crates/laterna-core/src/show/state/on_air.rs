//! `MeOnAir`: what an ME had on air when the show last ran (`OnAir`: program and preview) and its brightness.

use serde::{Deserialize, Serialize};

use crate::api::command::SceneId;
use crate::show::brightness::Brightness;

/// What an ME has on program and preview (None: black).
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct OnAir {
    pub program: Option<SceneId>,
    pub preview: Option<SceneId>,
}

/// An ME as it was left. Its JSON: `{"program": id | null, "preview": id | null, "brightness": 0..1}`.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MeOnAir {
    /// what was on program (None: black, or nothing known)
    pub program: Option<SceneId>,
    /// what was on preview (None: black, or nothing known)
    pub preview: Option<SceneId>,
    /// as last set (full if never)
    pub brightness: Brightness,
}

impl MeOnAir {
    /// Program and preview (None: nothing known, both black).
    pub fn on_air(&self) -> Option<OnAir> {
        let on_air = OnAir { program: self.program.clone(), preview: self.preview.clone() };
        (on_air != OnAir::default()).then_some(on_air)
    }

    pub fn with_on_air(self, on_air: OnAir) -> MeOnAir {
        MeOnAir { program: on_air.program, preview: on_air.preview, ..self }
    }

    /// With the brightness rounded to 0.001.
    pub fn with_brightness(self, brightness: Brightness) -> MeOnAir {
        MeOnAir { brightness: brightness.rounded(), ..self }
    }
}
