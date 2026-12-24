//! `TrackSource`: a track of a timeline as a `Source`, so that an ME cues, takes and mixes it like any scene. Every clip
//! runs as a copy of its scene on a thread of its own, which no controller reaches: the clip's look alone sets it.
//! The clip after the ones shown is loaded ahead and waits at its first frame. In a fade or a dissolve two clips are seen, mixed
//! as an ME's AUTO mixes. A scene's time is the timeline's since its clip is seen (its start, or before it in a dissolve):
//! it stands while the timeline stands and jumps with it. Then a scene renders only when it is set anew.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use laterna_base_gl::{Gl, OffscreenGlContext, ShareGroup};
use laterna_show_types::ids::SceneId;
use laterna_core::ports::{SourceKind, SourceLoader};
use laterna_core::show::published::Reader;
use laterna_core::show::catalog::Catalog;
use laterna_show_types::colour::Harmony;
use laterna_show_types::controls::{Animations, Values, for_source};
use laterna_core::show::state::{FrameRateCap, RenderScale, State};
use laterna_show_timeline::{Clip, ClipId, ClipLook, PlayingTimeline, PlayingTimelines, Timeline, TrackTarget};
use laterna_source::{Param, ParamKind, ParamValue, Source};

use crate::clock::{Clock, Tick};
use crate::render::mixer::Mixer;
use crate::playing::beat::{Beat, Now};
use crate::playing::songs::Songs;
use super::fresh_frames::FreshFrames;
use super::link::{Status, AUDIO};
use super::source_thread::{SourceSpec, SourceThread};

/// What a track takes of the show.
#[derive(Clone)]
pub struct TrackParts {
    pub catalog: Arc<Catalog>,
    pub state: Arc<State>,
    pub beat: Arc<Beat>,
    pub clock: Arc<Clock>,
    pub timelines: Reader<PlayingTimelines>,
    pub songs: Arc<Songs>,
    /// loads the clips' scenes
    pub loader: Arc<dyn SourceLoader>,
}

/// Loads the track `target` of the timeline `scene`, whatever file it is asked for.
pub struct TrackLoader {
    pub parts: TrackParts,
    pub scene: SceneId,
    pub target: TrackTarget,
    /// the size it renders at
    pub size: (i32, i32),
}

impl SourceLoader for TrackLoader {
    fn find(&self, _dir: &Path) -> Option<PathBuf> {
        None
    }
    fn kind(&self, _file: &Path) -> SourceKind {
        SourceKind::Timeline
    }
    fn stamp(&self, _file: &Path) -> Option<SystemTime> {
        None
    }
    fn load(&self, context: &OffscreenGlContext, _file: &Path) -> Result<Box<dyn Source>, String> {
        Ok(Box::new(TrackSource {
            gl: context.gl,
            mixer: Mixer::new(&context.gl)?,
            group: context.share_group(),
            size: self.size,
            parts: self.parts.clone(),
            scene: self.scene.clone(),
            target: self.target.clone(),
            clips: BTreeMap::new(),
            fresh_frames: FreshFrames::default(),
            reported: BTreeSet::new(),
            log: vec![],
        }))
    }
}

struct TrackSource {
    gl: Gl,
    mixer: Mixer,
    group: ShareGroup,
    size: (i32, i32),
    parts: TrackParts,
    scene: SceneId,
    target: TrackTarget,
    /// the clips shown and the next one
    clips: BTreeMap<ClipId, RunningClip>,
    /// whether it waits for the frames it asks the clips for
    fresh_frames: FreshFrames,
    /// clips whose failure the log has already
    reported: BTreeSet<ClipId>,
    log: Vec<String>,
}

/// The one who reads a clip's frames: its track.
const READER: usize = 0;

impl Source for TrackSource {
    /// `time` is not used: where the timeline is, is the show clock's matter.
    fn frame(&mut self, _time: f64, fbo: u32) {
        let tick = self.parts.clock.tick();
        let Some(live) = self.parts.timelines.get().get(&self.scene).cloned() else { return self.draw(fbo, &[]) };
        let position = live.transport.position(tick.seconds());
        let playing = live.transport.playing();
        let timeline = &*live.timeline;
        let track = timeline.track(&self.target);
        let shown = track.and_then(|track| track.at(position));
        let next = track.and_then(|track| track.next(position));
        let (clip, over) = (shown.map(|shown| shown.clip), shown.and_then(|shown| shown.over));
        self.keep_only(&[clip, over, next]);
        for clip in [clip, over, next].into_iter().flatten() {
            self.load(clip, timeline);
        }
        let heard = self.heard(&live, position);
        for clip in [clip, over].into_iter().flatten() {
            self.run(clip, timeline, At { position, playing, tick, heard });
        }
        let Some(shown) = shown else { return self.draw(fbo, &[]) };
        let on = [clip, over].into_iter().flatten().filter_map(|clip| self.clips.get(&clip.id));
        // (the ME that shows the track waits half a frame for it: `Me::wait_for_frames`)
        self.fresh_frames.wait(on.map(|running| &running.source), tick.at.rate.period().mul_f64(0.4));
        if self.clips.get(&shown.clip.id).is_some_and(|running| running.source.status() == Status::Loading) {
            // (after a jump) what was there stays until its picture is
            return;
        }
        let level = shown.level as f32;
        match shown.over {
            Some(over) => self.draw(fbo, &[(over.id, 1.0 - level), (shown.clip.id, level)]),
            None => self.draw(fbo, &[(shown.clip.id, level)]),
        }
    }

    fn take_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }
}

/// Where the timeline is at a frame.
#[derive(Clone, Copy)]
struct At {
    position: f64,
    playing: bool,
    tick: Tick,
    /// the beat and the sound of the song there (None: the show's)
    heard: Option<Now>,
}

impl TrackSource {
    /// The beat and the sound of the song at `position`, if there is one: the same every time, playing or not.
    fn heard(&self, live: &PlayingTimeline, position: f64) -> Option<Now> {
        let settings = self.parts.beat.settings();
        self.parts.songs.now(&self.scene, live, position, settings.attack, settings.release)
    }

    /// Lets go of every clip that is none of `wanted`, or shows another scene than it did, or at another scale.
    fn keep_only(&mut self, wanted: &[Option<&Clip>]) {
        let per_frame = self.parts.state.per_frame();
        self.clips.retain(|id, running| {
            let clip = wanted.iter().flatten().find(|clip| clip.id == *id);
            clip.is_some_and(|clip| clip.scene == running.scene && running.source.scale == per_frame.scale(&clip.scene))
        });
        self.reported.retain(|id| wanted.iter().flatten().any(|clip| clip.id == *id));
    }

    /// `clip`'s copy of its scene, loading, unless it is there; it waits at its first frame.
    fn load(&mut self, clip: &Clip, timeline: &Timeline) {
        if self.clips.contains_key(&clip.id) {
            return;
        }
        let Some(scene) = self.parts.catalog.find(&clip.scene) else { return self.report(clip, "there is no such scene") };
        let scale: RenderScale = self.parts.state.per_frame().scale(&scene.id);
        let spec = SourceSpec { name: scene.id.clone(), file: scene.file, loader: self.parts.loader.clone(), size: self.size, scale, held: true };
        match SourceThread::spawn(spec, self.group.clone()) {
            Ok(source) => {
                source.set_audio_gain(self.parts.state.read(|state| state.look(&scene.id).audio_gain.unwrap_or_default()));
                let mut running = RunningClip { scene: clip.scene.clone(), source, params: None, sent: Values::new(), animations: Animations::new(), harmony: None, asked: None };
                running.set(&self.parts, timeline.first_look(clip));
                self.clips.insert(clip.id, running);
            }
            Err(e) => self.report(clip, &e),
        }
    }

    /// `clip` is on: its scene as it is set at `position`, and its frame there; while the timeline stands
    /// (not `playing`) only another one than the last.
    fn run(&mut self, clip: &Clip, timeline: &Timeline, At { position, playing, tick, heard }: At) {
        let Some(running) = self.clips.get_mut(&clip.id) else { return };
        if let Some(error) = running.source.error() {
            return self.report(clip, &error);
        }
        if running.source.held() {
            running.source.start();
        }
        if running.params.is_none() && running.source.status() == Status::Ready {
            running.params = Some(with_audio(running.source.params()));
        }
        let look = running.params.as_ref().map(|params| timeline.look(clip, params, position));
        let set_anew = look.is_some_and(|look| running.set(&self.parts, look));
        // (seen from before its start in a dissolve: its time does not begin below 0)
        let time = position - clip.seen_from();
        if playing {
            running.source.tick_at(tick, self.parts.state.per_frame().cap(&clip.scene), time, heard);
        } else if set_anew || running.asked != Some(time) {
            // (whatever its frame rate cap: no other frame comes after this one)
            running.source.tick_at(tick, FrameRateCap::default(), time, heard);
        }
        running.asked = Some(time);
    }

    /// These clips' newest frames, added at their levels; none: transparent black.
    fn draw(&self, fbo: u32, clips: &[(ClipId, f32)]) {
        let running: Vec<(&RunningClip, f32)> = clips.iter().filter_map(|(id, level)| Some((self.clips.get(id)?, *level))).collect();
        let layers: Vec<(u32, f32)> = running.iter().filter_map(|(clip, level)| Some((clip.source.acquire(&self.gl, READER)?, *level))).collect();
        self.mixer.weighted_sum(&self.gl, fbo, self.size.0, self.size.1, &layers);
        for (clip, _) in running {
            clip.source.release(&self.gl, READER);
        }
    }

    /// Says once why `clip` shows nothing.
    fn report(&mut self, clip: &Clip, error: &str) {
        if self.reported.insert(clip.id) {
            self.log.push(format!("{} at {:.1} s: {}: {}", self.target.me, clip.start, clip.scene.as_str(), error));
        }
    }
}

impl Drop for TrackSource {
    /// (its thread's context is current then)
    fn drop(&mut self) {
        self.mixer.delete(&self.gl);
    }
}

/// A clip's copy of its scene, and how it is set.
struct RunningClip {
    scene: SceneId,
    source: SourceThread,
    /// its controls, once it loaded
    params: Option<Vec<Param>>,
    sent: Values,
    animations: Animations,
    harmony: Option<Harmony>,
    /// the scene's time it was asked for last
    asked: Option<f64>,
}

impl RunningClip {
    /// Sets the scene to `look`: what changed since the last one; false: nothing did.
    fn set(&mut self, parts: &TrackParts, look: ClipLook) -> bool {
        if (&look.values, &look.animations, look.harmony) == (&self.sent, &self.animations, self.harmony) {
            return false;
        }
        for (name, value) in &look.values {
            if self.sent.get(name) != Some(value) {
                self.source.set_param(name, for_source(parts.catalog.root(), value.clone()));
            }
        }
        if look.animations != self.animations {
            // a value that no longer moves: as it is set
            for name in self.animations.keys().filter(|name| !look.animations.contains_key(*name)) {
                if let Some(value) = look.values.get(name) {
                    self.source.set_param(name, for_source(parts.catalog.root(), value.clone()));
                }
            }
            self.source.set_animations(&parts.beat, Arc::new(look.animations.clone().into_iter().collect()));
        }
        if look.harmony != self.harmony {
            self.source.set_harmony(look.harmony);
        }
        (self.sent, self.animations, self.harmony) = (look.values, look.animations, look.harmony);
        true
    }
}

/// `params` after the control every scene has: how strongly the sound moves it.
fn with_audio(params: Vec<Param>) -> Vec<Param> {
    let audio = Param { name: AUDIO.into(), label: "audio".into(), kind: ParamKind::Float { min: Some(0.0), max: Some(2.0) }, default: ParamValue::Float(1.0) };
    std::iter::once(audio).chain(params).collect()
}
