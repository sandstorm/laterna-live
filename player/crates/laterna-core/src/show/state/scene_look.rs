//! `SceneLook`: how the operator set up one scene: its role (background or key), its name on the page, restart on
//! take, whether automix may pick it, how often it renders (`FrameRateCap`), at what size (`RenderScale`) and how
//! strongly it hears the sound before its "audio" fader (`AudioGain`).

use serde::{Deserialize, Serialize};

use crate::show::banks::clean_name;
use crate::show::settings::{AutoRestart, AutomixPicks};

/// How the operator set up one scene. Its JSON: `{"role": "key", "name": "Opener", "autoRestart": true, "automix": false,
/// "frameRateCap": {"fps": 10, "blend": true}, "renderScale": {"div": 2, "dither": false}, "audioGain": 0.6}`, all but "role" left out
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
    /// hears the sound this much stronger (None: as it is)
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub audio_gain: Option<AudioGain>,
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
            audio_gain: self.audio_gain.and_then(AudioGain::cleaned),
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

/// How strongly a scene hears the sound, before its "audio" fader: scenes react to the same sound very differently, and
/// this brings them to one strength (measured with tools/audio-strength.ts, which writes it). 1: as it is.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AudioGain(pub f64);

impl AudioGain {
    /// Beyond these a scene hears only noise or nothing: the measurement went wrong.
    const RANGE: std::ops::RangeInclusive<f64> = 0.05..=20.0;

    /// Within `RANGE`; None for 1 (as it is) and for what is no number.
    fn cleaned(self) -> Option<AudioGain> {
        Some(AudioGain(self.0.clamp(*Self::RANGE.start(), *Self::RANGE.end()))).filter(|gain| self.0.is_finite() && gain.0 != 1.0)
    }

    /// What the samples are multiplied by.
    pub fn factor(self) -> f64 {
        self.0
    }
}

impl Default for AudioGain {
    fn default() -> AudioGain {
        AudioGain(1.0)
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
        assert!(look(json!({"name": "", "frameRateCap": {"fps": 0}, "renderScale": {"div": 1}, "audioGain": 1.0})).is_default());
        assert_eq!(look(json!({"audioGain": 0.6})).audio_gain, Some(AudioGain(0.6)));
        assert_eq!(look(json!({"audioGain": 1000})).audio_gain, Some(AudioGain(20.0)));
        assert_eq!(serde_json::to_value(SceneLook::default().with_role(Role::Key)).unwrap(), json!({"role": "key"}));
    }
}
