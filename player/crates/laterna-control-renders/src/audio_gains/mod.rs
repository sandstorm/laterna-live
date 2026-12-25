//! How strongly each scene reacts to sound, and the audio gain that brings it to the strength of the others (the scene
//! look's `audioGain`, applied before the scene's "audio" fader): tools/audio-strength.ts, run by the show itself.
//!
//! Each scene renders the same 4 s several times with laterna-render (small, in a process of its own: laterna_render.rs),
//! hearing the same stretch of a song at different levels (its "audio" fader: 0, then `measure::LEVELS`), with the
//! show's attack and release. laterna-render knows no gain of the show's, so the gains are measured without one and
//! replace the ones set. The maths: measure.rs.

mod measure;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use laterna_show_types::ids::SceneId;
pub(crate) use measure::reactions;
use measure::{compare, motion, Measured, LEVELS};

use crate::laterna_render::render;

/// The stretch of the song each scene hears, s.
pub const SECONDS: f64 = 4.0;
/// ... at 60 frames a second
const FRAMES: u32 = 240;
/// ... beginning this far into the song (past a quiet intro)
const INTO_SONG: f64 = 0.4;
/// the pictures are this wide (small: what the sound does shows all the same)
const WIDTH: i32 = 192;
/// a render that takes longer is ended
const AT_MOST: Duration = Duration::from_secs(120);

/// What every scene hears.
pub struct Hearing {
    pub sound: PathBuf,
    /// where in it frame 0 is, s
    pub start: f64,
    /// the show's attack and release, s
    pub follow: (f64, f64),
}

/// Where the stretch begins in a song this long: 40 % in, and all of it in the song if it can be.
pub fn start_in(song: f64) -> f64 {
    (song * INTO_SONG).min(song - SECONDS).max(0.0)
}

/// The size of a picture of the measurement for scenes of an ME this large: WIDTH wide, as wide for its height.
pub fn size((w, h): (i32, i32)) -> (i32, i32) {
    let height = (WIDTH as f64 * h as f64 / w.max(1) as f64 / 2.0).round() as i32 * 2;
    (WIDTH, height.clamp(16, WIDTH * 4))
}

/// It hears sound: a patch with Web Audio ops, an ISF shader with an audio input (`text`: the file's).
pub fn hears_sound(file: &Path, text: &str) -> bool {
    match file.extension().and_then(|x| x.to_str()) {
        Some("json") => text.contains("\"Ops.WebAudio."),
        Some("fs") => {
            let plain: String = text.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
            plain.contains("\"type\":\"audio\"") || plain.contains("\"type\":\"audiofft\"")
        }
        _ => false,
    }
}

/// `scene` (its file `patch`) at every level, `size` large. Err: it does not render, or it was stopped.
pub fn measure(exe: &Path, scene: &SceneId, patch: &Path, size: (i32, i32), hearing: &Hearing, stop: &AtomicBool) -> Result<Measured, String> {
    let silent = frames(exe, patch, size, hearing, 0.0, stop)?;
    let still = motion(&silent);
    let mut measured = Measured { scene: scene.clone(), reaction: [0.0; LEVELS.len()], unrest: [0.0; LEVELS.len()] };
    for (k, &level) in LEVELS.iter().enumerate() {
        let heard = frames(exe, patch, size, hearing, level, stop)?;
        (measured.reaction[k], measured.unrest[k]) = compare(&silent, still, &heard);
    }
    Ok(measured)
}

/// The frames of `patch` hearing the sound at `level`, RGBA each.
fn frames(exe: &Path, patch: &Path, (w, h): (i32, i32), hearing: &Hearing, level: f64, stop: &AtomicBool) -> Result<Vec<Vec<u8>>, String> {
    let mut args: Vec<OsString> = vec!["--patch".into(), patch.into(), "--sound".into(), hearing.sound.clone().into()];
    let values = [
        ("--width", w.to_string()),
        ("--height", h.to_string()),
        ("--frames", format!("1-{}", FRAMES)),
        ("--sound-start", hearing.start.to_string()),
        ("--audio-level", level.to_string()),
        ("--sound-follow", format!("{},{}", hearing.follow.0, hearing.follow.1)),
    ];
    args.extend(values.into_iter().flat_map(|(name, value)| [name.into(), value.into()]));
    let (rendered, ended) = render(exe, &args, AT_MOST, stop);
    ended?;
    (1..=FRAMES).map(|k| rendered.rgba(k).map(|image| image.data).ok_or_else(|| format!("frame {} is missing", k))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stretch_lies_in_the_song() {
        assert_eq!(start_in(200.0), 80.0);
        assert_eq!(start_in(6.0), 2.0, "to its end");
        assert_eq!(start_in(3.0), 0.0, "shorter than the stretch: from the start");
    }

    #[test]
    fn pictures_are_small_and_as_wide_as_the_me() {
        assert_eq!(size((1920, 1080)), (192, 108));
        assert_eq!(size((768, 256)), (192, 64));
    }

    #[test]
    fn scenes_that_hear_sound() {
        assert!(hears_sound(Path::new("a/patch.json"), r#"{"ops": [{"objName": "Ops.WebAudio.AudioAnalyzer_v2"}]}"#));
        assert!(!hears_sound(Path::new("a/patch.json"), r#"{"ops": [{"objName": "Ops.Gl.MainLoop"}]}"#));
        assert!(hears_sound(Path::new("a/x.fs"), r#"/*{"INPUTS": [{"NAME": "fft", "TYPE" : "audioFFT"}]}*/"#));
        assert!(!hears_sound(Path::new("a/x.fs"), r#"/*{"INPUTS": [{"NAME": "level", "TYPE": "float"}]}*/"#));
        assert!(!hears_sound(Path::new("a/image.glsl"), "void mainImage() {}"));
    }
}
