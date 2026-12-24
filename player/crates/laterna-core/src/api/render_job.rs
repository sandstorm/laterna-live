//! A render started from Setup ("Show"): new thumbnails for every scene, or how strongly each scene reacts to a song and
//! the audio gains that even them out. It runs outside the show (in the binary); this is what it says of itself
//! (`InternalCommand::RenderJob`), and every controller reads it in `Snapshot::render_job`.

use serde::Serialize;

use laterna_show_types::ids::SceneId;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum RenderJobKind {
    /// the pictures on the PVW buttons, all of them anew
    Thumbnails,
    /// how strongly each scene that hears sound reacts to a song, and the gain that evens it out
    AudioGains,
}

/// How far it is. JSON: `{"state": "running", "scene": "led/x"}`, `{"state": "done"}`, …
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum RenderProgress {
    /// `scene`: the one it renders now (None: between two)
    Running { scene: Option<SceneId> },
    Done,
    /// somebody stopped it
    Stopped,
    /// it could not start or go on
    Failed { error: String },
}

/// A render, as it says of itself.
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RenderJobView {
    pub kind: RenderJobKind,
    /// scenes finished ...
    pub done: usize,
    /// ... of this many
    pub of: usize,
    pub progress: RenderProgress,
    /// the scenes that gave nothing, and why
    pub failed: Vec<SceneFailure>,
    /// what the audio measurement found (with `AudioGains`, once it ended)
    pub audio: Option<AudioMeasurement>,
}

#[derive(Clone, PartialEq, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SceneFailure {
    pub scene: SceneId,
    pub why: String,
}

/// How strongly the scenes react to the same stretch of a song.
#[derive(Clone, PartialEq, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AudioMeasurement {
    /// the song, as the music player names it
    pub song: String,
    /// where the stretch begins in it, s
    pub start: f64,
    /// how long it is, s
    pub seconds: f64,
    pub scenes: Vec<AudioReaction>,
}

/// One scene's reaction at its "audio" fader's 1, and the gains that bring it to the others'.
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub struct AudioReaction {
    pub scene: SceneId,
    /// how much the picture differs from the silent run, % of full scale
    pub reaction: f64,
    /// how much more it changes from frame to frame than the silent run (flicker), % of full scale
    pub unrest: f64,
    /// the gain that brings its reaction to the median one (None: it does not react)
    pub by_reaction: Option<f64>,
    /// the gain that brings its unrest to the median one (None: it does not react)
    pub by_unrest: Option<f64>,
}

impl RenderJobView {
    /// Begun, with `of` scenes to do.
    pub fn start(kind: RenderJobKind, of: usize) -> RenderJobView {
        RenderJobView { kind, done: 0, of, progress: RenderProgress::Running { scene: None }, failed: vec![], audio: None }
    }

    pub fn is_running(&self) -> bool {
        matches!(self.progress, RenderProgress::Running { .. })
    }

    /// It renders `scene` now.
    pub fn at(self, scene: SceneId) -> RenderJobView {
        RenderJobView { progress: RenderProgress::Running { scene: Some(scene) }, ..self }
    }

    /// The scene it rendered is finished (`Err`: it gave nothing, and why).
    pub fn finished(mut self, outcome: Result<(), String>) -> RenderJobView {
        if let (Err(why), RenderProgress::Running { scene: Some(scene) }) = (outcome, &self.progress) {
            self.failed.push(SceneFailure { scene: scene.clone(), why });
        }
        RenderJobView { done: (self.done + 1).min(self.of), progress: RenderProgress::Running { scene: None }, ..self }
    }

    pub fn ended(self, progress: RenderProgress) -> RenderJobView {
        RenderJobView { progress, ..self }
    }

    pub fn with_audio(self, audio: AudioMeasurement) -> RenderJobView {
        RenderJobView { audio: Some(audio), ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_scenes_and_keeps_what_failed() {
        let job = RenderJobView::start(RenderJobKind::Thumbnails, 2).at("a/1".into());
        assert_eq!(job.progress, RenderProgress::Running { scene: Some("a/1".into()) });
        let job = job.finished(Ok(())).at("a/2".into()).finished(Err("black".into()));
        assert_eq!((job.done, job.of, job.is_running()), (2, 2, true));
        assert_eq!(job.failed, [SceneFailure { scene: "a/2".into(), why: "black".into() }]);
        let job = job.ended(RenderProgress::Done);
        assert!(!job.is_running());
        let json = serde_json::to_value(&job).unwrap();
        assert_eq!((json["kind"].as_str(), json["progress"]["state"].as_str()), (Some("thumbnails"), Some("done")));
    }
}
