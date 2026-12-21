//! `SceneLook`: how the operator set up one scene: its role (background or key), its name on the page, restart on
//! take, whether automix may pick it, how often it renders (`FrameRateCap`) and at what size (`RenderScale`).

use serde::{Deserialize, Serialize};

use crate::show::banks::clean_name;
use crate::show::settings::{AutoRestart, AutomixPicks};

/// How the operator set up one scene. Its JSON: `{"role": "key", "name": "Opener", "autoRestart": true, "automix": false,
/// "frameRateCap": {"fps": 10, "blend": true}, "renderScale": {"div": 2, "dither": false}}`, all but "role" left out
/// when not set. A scene with the default look (a background, nothing else set) is not stored.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub struct SceneLook {
    /// on the PVW / PGM rows (background) or the DSK rows (key); keys restart on take
    pub role: Role,
    /// what the page calls it (None: its folder's name)
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub name: Option<String>,
    /// restart on take (None: as its group says, else by role)
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub auto_restart: Option<AutoRestart>,
    /// automix may pick it (None: it may)
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub automix: Option<AutomixPicks>,
    /// renders at most this often (None: every frame)
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub frame_rate_cap: Option<FrameRateCap>,
    /// renders smaller and is scaled up (None: at the ME's size)
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub render_scale: Option<RenderScale>,
}

impl SceneLook {
    /// Only what makes sense: a cap above 0 fps (at most 240), a scale of a half or a quarter, a name of one short
    /// line.
    pub fn cleaned(self) -> SceneLook {
        SceneLook {
            name: self.name.as_deref().and_then(clean_name),
            automix: self.automix.filter(|picks| *picks != AutomixPicks::default()),
            frame_rate_cap: self.frame_rate_cap.filter(|cap| cap.fps > 0.0).map(|cap| FrameRateCap { fps: cap.fps.min(240.0), ..cap }),
            render_scale: self.render_scale.filter(|scale| scale.div == 2 || scale.div == 4),
            ..self
        }
    }

    pub fn with_role(self, role: Role) -> SceneLook {
        SceneLook { role, ..self }
    }

    /// Nothing set: not worth storing.
    pub(super) fn is_default(&self) -> bool {
        *self == SceneLook::default()
    }
}

/// What a scene is for: a background (PVW / PGM rows) or a key (the key rows, restarting on take).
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_makes_no_sense_is_left_out() {
        let look = |v| serde_json::from_value::<SceneLook>(v).unwrap().cleaned();
        let l = look(json!({"name": " Opener ", "frameRateCap": {"fps": 1000}, "renderScale": {"div": 3}}));
        assert_eq!((l.name.as_deref(), l.frame_rate_cap, l.render_scale), (Some("Opener"), Some(FrameRateCap { fps: 240.0, blend: true }), None));
        assert!(look(json!({"name": "", "frameRateCap": {"fps": 0}, "renderScale": {"div": 1}})).is_default());
        assert_eq!(serde_json::to_value(SceneLook::default().with_role(Role::Key)).unwrap(), json!({"role": "key"}));
    }
}
