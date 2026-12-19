//! How a scene is treated: its role (background or key), how often it renders (`FrameRateCap`) and at what size
//! (`RenderScale`).

use serde::{Deserialize, Serialize};

/// What a scene is for: a background (PVW / PGM rows) or a key (the key rows, restarting on take). Stored per scene
/// in `ShowState::roles`; a scene not named there is a background.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Role {
    #[default]
    Background,
    Key,
}

impl Role {
    pub fn parse(s: &str) -> Result<Role, String> {
        match s {
            "background" => Ok(Role::Background),
            "key" => Ok(Role::Key),
            _ => Err(format!("role {}: background or key", s)),
        }
    }
}

/// How often a scene renders.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FrameRateCap {
    /// at most this many frames a second (0: every tick)
    #[serde(default)]
    pub fps: f32,
    /// crossfade between renders (else hold the last one)
    #[serde(default = "yes")]
    pub blend: bool,
}

fn yes() -> bool {
    true
}

/// At what size a scene renders: the ME's size divided by `div` (1, 2, 4), scaled up again, with a fine noise against
/// banding (`dither`) or plain bilinear.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RenderScale {
    pub div: u8,
    pub dither: bool,
}

impl Default for RenderScale {
    fn default() -> RenderScale {
        RenderScale { div: 1, dither: false }
    }
}

impl RenderScale {
    /// The render size for an output of `w` x `h`.
    pub fn of(self, w: i32, h: i32) -> (i32, i32) {
        let d = self.div.max(1) as i32;
        ((w / d).max(1), (h / d).max(1))
    }
}
