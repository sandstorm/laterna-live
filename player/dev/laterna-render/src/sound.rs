//! `--sound <file>`: the scene hears a sound file as its sound input, frame k the file at `--sound-start` + k/60 s, the
//! same on every run (no device). The file goes to an input of this program (`audio::Feed`) that every reader hears (`audio::select`).

use std::path::Path;

use laterna_base_media::audio::{self, Feed, SoundFile};
use laterna_source::{Env, SoundFollow};

use crate::cli::Hearing;

/// What the input is called among the devices.
const NAME: &str = "@laterna-render sound";

/// What the scene hears while it renders: a sound file or silence, how strongly, how its spectrums follow it.
pub struct Heard {
    sound: Option<HeardSound>,
    pub level: f32,
    pub follow: Option<SoundFollow>,
}

impl Heard {
    /// Before the scene loads: its sound input opens when it loads.
    pub fn new(h: &Hearing) -> Result<Heard, String> {
        Ok(Heard {
            sound: h.sound.as_deref().map(|file| HeardSound::open(file, h.sound_start)).transpose()?,
            level: h.audio_level,
            follow: h.sound_follow.as_deref().map(sound_follow).transpose()?,
        })
    }

    /// `env` with the sound inputs open when there is a sound.
    pub fn env(&self, env: Env) -> Env {
        if self.sound.is_some() {
            env.with_sound_inputs()
        } else {
            env
        }
    }

    /// The sound up to `seconds` after the start (the frame's time without `CLOCK_BASE`).
    pub fn play_to(&mut self, seconds: f64) {
        if let Some(sound) = &mut self.sound {
            sound.play_to(seconds);
        }
    }
}

/// A sound file played into the sound input as the frames go on.
struct HeardSound {
    /// mono, at `Feed::RATE`
    samples: Vec<f32>,
    feed: Feed,
    /// samples written so far
    written: usize,
}

impl HeardSound {
    /// Reads `file` from `start` seconds on, mono at the input's rate, and makes it the input every reader hears.
    fn open(file: &str, start: f64) -> Result<HeardSound, String> {
        let sound = SoundFile::read(Path::new(file)).map_err(|e| format!("--sound {}: {}", file, e))?;
        let mut samples = resampled(&sound.mono(), sound.rate(), Feed::RATE);
        samples.drain(..((start.max(0.0) * Feed::RATE) as usize).min(samples.len()));
        let feed = Feed::new(NAME);
        audio::select(Some(NAME))?;
        Ok(HeardSound { samples, feed, written: 0 })
    }

    /// Writes the file up to `seconds` from its start (after its end: silence).
    fn play_to(&mut self, seconds: f64) {
        let until = (seconds * Feed::RATE).round().max(0.0) as usize;
        if until <= self.written {
            return;
        }
        let next: Vec<f32> = (self.written..until).map(|k| self.samples.get(k).copied().unwrap_or(0.0)).collect();
        self.feed.write(&next);
        self.written = until;
    }
}

/// `samples` at `from` samples a second as `to` a second, by straight lines between them (good enough to measure by).
fn resampled(samples: &[f32], from: f64, to: f64) -> Vec<f32> {
    if from == to || samples.is_empty() {
        return samples.to_vec();
    }
    let count = (samples.len() as f64 * to / from).floor() as usize;
    (0..count)
        .map(|k| {
            let at = k as f64 * from / to;
            let (i, part) = (at.floor() as usize, (at.fract()) as f32);
            let next = samples.get(i + 1).copied().unwrap_or(samples[i]);
            samples[i] + (next - samples[i]) * part
        })
        .collect()
}

/// `--sound-follow 0.01,0.25`: attack and release in seconds.
fn sound_follow(spec: &str) -> Result<SoundFollow, String> {
    let bad = || format!("--sound-follow {}: attack,release in seconds", spec);
    let (attack, release) = spec.split_once(',').ok_or_else(bad)?;
    let seconds = |s: &str| s.trim().parse::<f64>().ok().filter(|v| *v >= 0.0).ok_or_else(bad);
    Ok(SoundFollow { attack: seconds(attack)?, release: seconds(release)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampled_keeps_the_length_in_seconds() {
        let one_second: Vec<f32> = (0..44100).map(|k| k as f32 / 44100.0).collect();
        let at48 = resampled(&one_second, 44100.0, 48000.0);
        assert_eq!(at48.len(), 48000);
        assert!((at48[24000] - 0.5).abs() < 1e-4);
    }

    #[test]
    fn follow_spec() {
        assert_eq!(sound_follow("0.01, 0.25").unwrap(), SoundFollow { attack: 0.01, release: 0.25 });
        assert!(sound_follow("0.01").is_err() && sound_follow("-1,1").is_err());
    }

    /// A 16-bit mono WAV of `samples` at 44.1 kHz.
    fn wav(samples: &[f32]) -> Vec<u8> {
        let data: Vec<u8> = samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
        let mut out = b"RIFF".to_vec();
        out.extend((36 + data.len() as u32).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend([1u16, 1].iter().flat_map(|v| v.to_le_bytes()));
        out.extend([44100u32, 44100 * 2].iter().flat_map(|v| v.to_le_bytes()));
        out.extend([2u16, 16].iter().flat_map(|v| v.to_le_bytes()));
        out.extend(b"data");
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    /// MainLoop -> AudioAnalyzer (from AudioInput) -> ClearColor, its red the analyser's average volume.
    const PATCH: &str = r#"{"ops": [
        {"objName": "Ops.Gl.MainLoop_v2", "id": "loop"},
        {"objName": "Ops.WebAudio.AudioInput_v3", "id": "in"},
        {"objName": "Ops.WebAudio.AudioAnalyzer_v2", "id": "an", "portsIn": [
            {"name": "FFT size", "value": 32},
            {"name": "Audio In", "links": [{"portIn": "Audio In", "portOut": "Audio Out", "objIn": "an", "objOut": "in"}]},
            {"name": "Trigger In", "links": [{"portIn": "Trigger In", "portOut": "trigger", "objIn": "an", "objOut": "loop"}]}]},
        {"objName": "Ops.Gl.ClearColor", "id": "clear", "portsIn": [
            {"name": "g", "value": 0}, {"name": "b", "value": 0}, {"name": "a", "value": 1},
            {"name": "r", "links": [{"portIn": "r", "portOut": "Average Volume", "objIn": "clear", "objOut": "an"}]},
            {"name": "render", "links": [{"portIn": "render", "portOut": "Trigger Out", "objIn": "clear", "objOut": "an"}]}]}
    ], "settings": {}}"#;

    /// Given a sound, the patch's analyser hears it, at the level asked for; without one, silence.
    #[test]
    fn a_patch_hears_the_sound() {
        let dir = std::env::temp_dir().join(format!("laterna-render-sound-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // noise, so that every band of the spectrum has some
        let mut x = 1u32;
        let noise: Vec<f32> = (0..44100).map(|_| { x = x.wrapping_mul(1664525).wrapping_add(1013904223); (x >> 8) as f32 / (1 << 24) as f32 - 0.5 }).collect();
        std::fs::write(dir.join("noise.wav"), wav(&noise)).unwrap();
        std::fs::write(dir.join("patch.json"), PATCH).unwrap();
        let red = |sound: Option<&str>, level: f32| {
            let hearing = Hearing { sound: sound.map(|s| dir.join(s).to_string_lossy().into_owned()), audio_level: level, ..Default::default() };
            let mut heard = Heard::new(&hearing).unwrap();
            let patch = dir.join("patch.json");
            let (mut e, ctx, _) = crate::render::load(patch.to_str().unwrap(), None, 4, 4, false, heard.env(Env::render(Env::PROTOCOL_SEED))).unwrap();
            e.audio_level = heard.level;
            ctx.bind_default();
            e.loading = false;
            for k in 1..=10 {
                heard.play_to(crate::frames::seconds(k));
                e.frame(crate::source_kinds::CLOCK_BASE + crate::frames::seconds(k));
            }
            ctx.read_rgba_from(ctx.fbo)[0]
        };
        assert_eq!(red(None, 1.0), 0, "silence");
        assert!(red(Some("noise.wav"), 1.0) > 50, "heard");
        assert_eq!(red(Some("noise.wav"), 0.0), 0, "at level 0");
        std::fs::remove_dir_all(&dir).ok();
    }
}
