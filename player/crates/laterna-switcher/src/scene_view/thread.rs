//! The 3D view's thread: the clip's scene as asked, a picture at most `FPS` times a second, nothing while nobody asks.

use std::time::{Duration, Instant};

use laterna_algo_camera::{Camera, CameraNames};
use laterna_base_gl::{self as gl, pack::Readback, Gl, OffscreenGlContext, RenderTarget, ShareGroup};
use laterna_core::api::command::SceneId;
use laterna_core::api::scene_view::{CameraView, ScenePicture, SceneViewRequest};
use laterna_core::show::state::{for_source, Animations, FrameRateCap, RenderScale, Values};
use laterna_core::show::timeline::{Clip, ClipId, ClipLook, Timeline};
use laterna_source::{Param, ParamValue};
use std::sync::Arc;

use super::overlay::{overlay, Path};
use super::path::{camera_of, path};
use super::{Link, FPS, SIZE};
use crate::clock::Tick;
use crate::render::lines::Lines;
use crate::render::mixer::Mixer;
use crate::source::{with_audio, SourceSpec, SourceThread, Status, TrackParts};

/// How long it waits for the scene's frame: one that is slower is shown when it is there.
const FRAME_WAIT: Duration = Duration::from_millis(250);
/// JPEG quality: lines stay clean, a picture about 40 kB.
const QUALITY: u8 = 78;
/// Its own copy of the scene: no ME reads it.
const READER: usize = 0;

pub(super) fn run(link: &Link, group: ShareGroup, parts: TrackParts) {
    let context = {
        let _serial = gl::serial();
        match OffscreenGlContext::new_shared(&group, 16, 16) {
            Ok(context) => context,
            Err(e) => return log::warn!("3D view: {}", e),
        }
    };
    context.release_current();
    let drawn = {
        let _turn = context.turn();
        Drawn::new(&context.gl)
    };
    let mut drawn = match drawn {
        Ok(drawn) => drawn,
        Err(e) => return log::warn!("3D view: {}", e),
    };
    let mut viewer = Viewer { parts, group, running: None, number: 0, ticks: 0, path: None };
    loop {
        let request = {
            let mut asked = link.asked.lock();
            loop {
                if asked.quit {
                    break None;
                }
                if let Some(request) = asked.holding(Instant::now()) {
                    break Some(request.clone());
                }
                // nobody looks: the scene's copy goes, until someone asks again
                viewer.running = None;
                link.picture.store(None);
                link.wake.wait_for(&mut asked, Duration::from_secs(1));
            }
        };
        let Some(request) = request else { break };
        let started = Instant::now();
        if let Some(picture) = viewer.picture(&context, &mut drawn, &request) {
            link.picture.store(Some(Arc::new(picture)));
        }
        let rest = Duration::from_secs_f64(1.0 / FPS).saturating_sub(started.elapsed());
        let mut asked = link.asked.lock();
        if !asked.quit {
            link.wake.wait_for(&mut asked, rest);
        }
    }
    viewer.running = None;
    let _turn = context.turn();
    drawn.delete(&context.gl);
}

/// What the thread draws with (made with its context).
struct Drawn {
    target: RenderTarget,
    mixer: Mixer,
    lines: Lines,
    readback: Readback,
}

impl Drawn {
    fn new(g: &Gl) -> Result<Drawn, String> {
        Ok(Drawn { target: RenderTarget::new(g, SIZE.0, SIZE.1)?, mixer: Mixer::new(g)?, lines: Lines::new(g)?, readback: Readback::new(g, SIZE.0, SIZE.1) })
    }

    fn delete(self, g: &Gl) {
        self.target.delete(g);
        self.mixer.delete(g);
        self.lines.delete(g);
        self.readback.delete(g);
    }
}

/// The clip's scene as the thread runs it.
struct Running {
    timeline: SceneId,
    clip: ClipId,
    scene: SceneId,
    source: SourceThread,
    params: Option<Vec<Param>>,
    /// its names of the camera's eight values, once its params are known (None: it has no camera)
    camera: Option<CameraNames>,
    sent: Values,
    animations: Option<Animations>,
}

struct Viewer {
    parts: TrackParts,
    group: ShareGroup,
    running: Option<Running>,
    number: u64,
    ticks: u64,
    /// the path drawn last, and what it was worked out of
    path: Option<(PathOf, Path)>,
}

/// What a path depends on.
#[derive(PartialEq)]
struct PathOf {
    timeline: Arc<Timeline>,
    clip: ClipId,
    selected: Option<f64>,
}

impl Viewer {
    /// The picture `request` asks for (None: there is no such clip, or its scene is not there yet).
    fn picture(&mut self, context: &OffscreenGlContext, drawn: &mut Drawn, request: &SceneViewRequest) -> Option<ScenePicture> {
        let live = self.parts.timelines.get(&request.timeline)?;
        let clip = live.timeline.tracks.iter().flat_map(|track| &track.clips).find(|clip| clip.id == request.clip)?.clone();
        self.ticks += 1;
        let tick = Tick { n: self.ticks, at: self.parts.timelines.tick().at };
        let parts = self.parts.clone();
        let running = self.running_for(request, &clip)?;
        if let Some(error) = running.source.error() {
            log::warn!("3D view of {}: {}", clip.scene.as_str(), error);
            self.running = None;
            return None;
        }
        if running.params.is_none() && running.source.status() == Status::Ready {
            let params = with_audio(running.source.params());
            running.camera = CameraNames::of(params.iter().map(|param| param.name.as_str()));
            running.params = Some(params);
        }
        let params = running.params.clone()?;
        let camera = running.camera.clone();
        let look = live.timeline.look(&clip, &params, request.at);
        let shot = camera.as_ref().and_then(|names| camera_of(names, &look.values));
        let eye = camera.as_ref().zip(request.eye);
        set(running, &parts, seen_from(look, eye));
        let settings = parts.beat.settings();
        let heard = parts.songs.now(&request.timeline, &live, request.at, settings.attack, settings.release);
        running.source.tick_at(tick, FrameRateCap::default(), request.at - clip.seen_from(), heard);
        running.source.wait_for_frame(Instant::now() + FRAME_WAIT);
        let path = camera.map(|names| self.path_of(&live.timeline, &clip, &params, &names, request.selected)).unwrap_or_default();
        let rgba = draw(context, drawn, &self.running.as_ref()?.source, request, shot.as_ref(), &path)?;
        let jpeg = laterna_base_media::jpeg::encode_rgba(SIZE.0 as u16, SIZE.1 as u16, &rgba, QUALITY).map_err(|e| log::warn!("3D view: {}", e)).ok()?;
        self.number += 1;
        Some(ScenePicture { number: self.number, jpeg, size: (SIZE.0 as u32, SIZE.1 as u32), request: request.clone() })
    }

    /// The scene of `clip`, started when it is another one than before.
    fn running_for(&mut self, request: &SceneViewRequest, clip: &Clip) -> Option<&mut Running> {
        let same = |running: &Running| running.timeline == request.timeline && running.clip == clip.id && running.scene == clip.scene;
        if !self.running.as_ref().is_some_and(same) {
            self.running = None;
            let scene = self.parts.catalog.find(clip.scene.as_str())?;
            let spec = SourceSpec { name: format!("{} (3D view)", scene.id), file: scene.file, loader: self.parts.loader.clone(), size: SIZE, scale: RenderScale::default(), held: false };
            match SourceThread::spawn(spec, self.group) {
                Ok(source) => self.running = Some(Running { timeline: request.timeline.clone(), clip: clip.id, scene: clip.scene.clone(), source, params: None, camera: None, sent: Values::new(), animations: None }),
                Err(e) => log::warn!("3D view: {}", e),
            }
        }
        self.running.as_mut()
    }

    fn path_of(&mut self, timeline: &Arc<Timeline>, clip: &Clip, params: &[Param], names: &CameraNames, selected: Option<f64>) -> Path {
        let of = PathOf { timeline: timeline.clone(), clip: clip.id, selected };
        match &self.path {
            Some((was, path)) if *was == of => path.clone(),
            _ => {
                let path = path(timeline, clip, params, names, selected);
                self.path = Some((of, path.clone()));
                path
            }
        }
    }
}

/// `look` with the camera (the scene's `names` of it) at `eye` (None: the shot camera, as it is): what the beat or the sound moves
/// of it then stands too.
fn seen_from(mut look: ClipLook, eye: Option<(&CameraNames, CameraView)>) -> ClipLook {
    if let Some((names, eye)) = eye {
        let camera = Camera { pos: eye.pos, target: eye.target, roll: eye.roll, fov: eye.fov };
        for (name, value) in names.values(&camera) {
            look.values.insert(name.into(), ParamValue::Float(value));
        }
        look.animations.retain(|name, _| !names.contains(name));
    }
    look
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_eye_replaces_the_scenes_own_camera_values() {
        let names = CameraNames::of(laterna_algo_camera::NAMES.map(|name| format!("shader/{}", name)).iter().map(String::as_str)).unwrap();
        let look = ClipLook { values: [("shader/camPosX".to_string(), ParamValue::Float(9.0)), ("shader/speed".to_string(), ParamValue::Float(1.0))].into(), ..Default::default() };
        let eye = CameraView { pos: [1.0, 2.0, 3.0], target: [0.0; 3], roll: 5.0, fov: 30.0 };
        let seen = seen_from(look, Some((&names, eye)));
        assert_eq!(seen.values.get("shader/camPosX"), Some(&ParamValue::Float(1.0)));
        assert_eq!(seen.values.get("shader/camFov"), Some(&ParamValue::Float(30.0)));
        assert_eq!(seen.values.get("shader/speed"), Some(&ParamValue::Float(1.0)));
        assert!(!seen.values.contains_key("camPosX"));
    }
}

/// Sets the scene to `look`: what changed since the last time.
fn set(running: &mut Running, parts: &TrackParts, look: ClipLook) {
    for (name, value) in &look.values {
        if running.sent.get(name) != Some(value) {
            running.source.set_param(name, for_source(parts.catalog.root(), value.clone()));
        }
    }
    if running.animations.as_ref() != Some(&look.animations) {
        // a value that no longer moves: as it is set
        let stopped = running.animations.iter().flat_map(|was| was.keys()).filter(|name| !look.animations.contains_key(*name));
        for (name, value) in stopped.filter_map(|name| Some((name, look.values.get(name)?))) {
            running.source.set_param(name, for_source(parts.catalog.root(), value.clone()));
        }
        running.source.set_animations(&parts.beat, Arc::new(look.animations.clone().into_iter().collect()));
        running.animations = Some(look.animations.clone());
    }
    running.sent = look.values;
}

/// The scene's newest frame with the overlay over it, rows top first.
fn draw(context: &OffscreenGlContext, drawn: &mut Drawn, source: &SourceThread, request: &SceneViewRequest, shot: Option<&Camera>, path: &Path) -> Option<Vec<u8>> {
    let _turn = context.turn();
    let g = &context.gl;
    let texture = source.acquire(g, READER)?;
    drawn.mixer.weighted_sum(g, drawn.target.fbo, SIZE.0, SIZE.1, &[(texture, 1.0)]);
    source.release(g, READER);
    if let Some(eye) = request.eye {
        let eye = Camera { pos: eye.pos, target: eye.target, roll: eye.roll, fov: eye.fov };
        let lines = overlay(&eye.view(), SIZE.0 as f64 / SIZE.1 as f64, shot, path, request.grid);
        drawn.lines.draw(g, drawn.target.fbo, SIZE, &lines);
    }
    let mut rgba = None;
    drawn.readback.push(g, drawn.target.fbo, |bytes, stride| {
        // (GL's rows are bottom-up)
        rgba = Some(bytes.chunks_exact(stride).rev().flatten().copied().collect::<Vec<u8>>());
    });
    rgba
}
