//! `SourceThread`: the handle of a source's thread, what the MEs hold (ticks, frames, values, its health).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_algo_frametime::Cost;
use laterna_base_gl::{GLuint, Gl, ShareGroup};
use laterna_show_types::ids::{ControlName, SceneId};
use laterna_core::ports::SourceLoader;
use laterna_show_types::colour::Harmony;
use laterna_show_types::palette::Palette;
use laterna_core::show::state::{AudioGain, FrameRateCap, RenderScale};
use laterna_source::{Param, ParamValue};
use parking_lot::{Condvar, Mutex};

use crate::clock::Tick;
use crate::playing::beat::{Beat, Now};
use super::catch::catch;
use crate::frames::frame_ring::FrameRing;
use super::link::{Animations, AUDIO_GAIN, STUCK, SourceState, Status, ThreadLink};
use super::orphans::ORPHANS;
use super::thread;

/// What a new source renders: the scene's id, its file and how to load it, at which size and scale.
pub struct SourceSpec {
    pub name: SceneId,
    pub file: PathBuf,
    pub loader: Arc<dyn SourceLoader>,
    pub size: (i32, i32),
    pub scale: RenderScale,
    /// waits at its first frame until `start`
    pub held: bool,
}

/// The handle of a source thread (the MEs' side).
pub struct SourceThread {
    pub name: SceneId,
    /// the size it renders at (set at the start: another one is another source)
    pub scale: RenderScale,
    pub(super) shared: Arc<ThreadLink>,
    pub(super) thread: Option<std::thread::JoinHandle<()>>,
    /// one ME's only: no other gets it from the registry, so that ME can colour it (`SourceRegistry::take_over`)
    pub(super) own: AtomicBool,
    /// when each ME took a frame last
    pub(super) taken: Mutex<HashMap<usize, Instant>>,
}

/// An ME that took no frame for this long does not show it.
const SHOWN: Duration = Duration::from_millis(500);

impl SourceThread {
    /// Starts loading on a new thread (returns at once; see `status`).
    pub fn spawn(spec: SourceSpec, group: ShareGroup) -> Result<SourceThread, String> {
        let shared = Arc::new(ThreadLink { state: Mutex::new(SourceState::new(spec.held)), wake: Condvar::new(), frames: FrameRing::default() });
        let (link, name, scale) = (shared.clone(), spec.name.clone(), spec.scale);
        let thread = std::thread::Builder::new()
            .name(format!("source {}", name))
            .stack_size(thread::STACK)
            .spawn(move || {
                if let Err(e) = catch(|| thread::run(&link, &spec, group)).and_then(|ran| ran) {
                    link.state.lock().status = Status::Failed(e);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(SourceThread { name, scale, shared, thread: Some(thread), own: AtomicBool::new(false), taken: Default::default() })
    }

    fn state(&self) -> parking_lot::MutexGuard<'_, SourceState> {
        self.shared.state.lock()
    }

    pub fn status(&self) -> Status {
        self.state().status.clone()
    }
    pub fn load_note(&self) -> Option<String> {
        self.state().load_note.clone()
    }
    /// How long it took to load.
    pub fn load_took(&self) -> Duration {
        self.state().load_took
    }
    /// The last frame's render time.
    pub fn took(&self) -> Duration {
        self.state().took
    }
    /// Frames it did not get to, since it was loaded.
    pub fn missed(&self) -> u64 {
        self.state().missed
    }
    /// The last second's cost (None in the first second).
    pub fn cost(&self) -> Option<Cost> {
        self.state().cost
    }
    pub fn held(&self) -> bool {
        self.state().held
    }

    /// Asks for the next frame (`cap`: how often the scene renders).
    pub fn tick(&self, tick: Tick, cap: FrameRateCap) {
        self.ask(tick, cap, None, None);
    }

    /// Asks for the frame at `time` (seconds) of the scene, wherever it was before; without another tick it stands.
    /// `heard`: the beat and the sound it follows there (None: the show's).
    pub fn tick_at(&self, tick: Tick, cap: FrameRateCap, time: f64, heard: Option<Now>) {
        self.ask(tick, cap, Some(time), heard);
    }

    fn ask(&self, tick: Tick, cap: FrameRateCap, scene_time: Option<f64>, heard: Option<Now>) {
        let mut state = self.state();
        (state.settings.scene_time, state.settings.heard) = (scene_time, heard);
        if tick.n != state.tick.n {
            let renders_every_tick = state.status == Status::Ready && !state.held && cap.fps <= 0.0;
            // the tick before was not begun yet
            state.missed += (state.fresh && renders_every_tick) as u64;
            state.fresh = true;
        }
        state.tick = tick;
        state.settings.cap = cap;
        self.shared.wake.notify_all();
    }

    /// Waits until it is done with the frame it was asked for last, or `until`; whether it is. One that loads, is held, failed or is
    /// stuck has none to wait for.
    pub(super) fn wait_for_frame(&self, until: Instant) -> bool {
        let mut state = self.state();
        loop {
            let stuck = state.busy.is_some_and(|since| since.elapsed() > STUCK);
            if state.status != Status::Ready || state.held || stuck || (!state.fresh && state.done == state.tick.n) {
                return true;
            }
            if self.shared.wake.wait_until(&mut state, until).timed_out() {
                return !state.fresh && state.done == state.tick.n;
            }
        }
    }

    /// Sets the scene's number variable `name` before its next frame (a cables patch: patch.setVarValue).
    pub fn set_var(&self, name: &ControlName, value: f64) {
        self.set_param(name, ParamValue::Float(value));
    }

    /// How strongly it hears the sound before its "audio" fader, from its next frame on.
    pub fn set_audio_gain(&self, gain: AudioGain) {
        self.set_param(&AUDIO_GAIN.into(), ParamValue::Float(gain.factor()));
    }

    /// Sets a control (or a cables patch's variable) before its next frame.
    pub fn set_param(&self, name: &ControlName, value: ParamValue) {
        let mut state = self.state();
        state.vars.retain(|(set, _)| set != name);
        state.vars.push((name.clone(), value));
    }

    /// The values that follow the beat or the sound from its next frame on (all of them).
    pub fn set_animations(&self, beat: &Arc<Beat>, animations: Animations) {
        let mut state = self.state();
        state.settings.animations = animations;
        state.settings.beat = Some(beat.clone());
    }

    /// How its colours are connected from its next frame on.
    pub fn set_harmony(&self, harmony: Option<Harmony>) {
        self.state().settings.harmony = harmony;
    }

    /// The colours it shows from its next frame on (None: its own). Only for a source of one ME (`own`).
    pub fn set_palette(&self, palette: Option<Arc<Palette>>) {
        self.state().settings.palette = palette;
    }

    /// One ME's only.
    pub fn own(&self) -> bool {
        self.own.load(Ordering::Relaxed)
    }
    pub(super) fn set_own(&self) {
        self.own.store(true, Ordering::Relaxed);
    }

    /// Another ME than `reader` shows it too.
    pub fn shown_elsewhere(&self, reader: usize) -> bool {
        self.taken.lock().iter().any(|(other, at)| *other != reader && at.elapsed() < SHOWN)
    }

    /// Its controls (empty while loading).
    pub fn params(&self) -> Vec<Param> {
        self.state().params.clone()
    }

    /// How long the scene's own out animation takes (its variable `outSeconds`), if it has one.
    pub fn out_seconds(&self) -> Option<f64> {
        self.state().out_seconds
    }

    /// Runs from now on with its time starting at 0 (a take of a held source, a hot cut, restart turned off).
    pub fn start(&self) {
        let mut state = self.state();
        state.held = false;
        state.restart_clock = true;
        // its time starts with the next tick, not with one from before
        state.tick = Tick::default();
        state.fresh = false;
        self.shared.wake.notify_all();
    }

    /// The newest frame's texture for ME `reader`, kept until `release` (the ME's frame); the ME's GPU waits for
    /// it to be complete (`g`: the ME's GL). None before the first one.
    pub fn acquire(&self, g: &Gl, reader: usize) -> Option<GLuint> {
        self.taken.lock().insert(reader, Instant::now());
        let (ring_index, _) = self.shared.frames.acquire(g, reader)?;
        Some(self.state().textures[ring_index])
    }
    /// ME `reader`'s reads of the acquired frame are issued.
    pub fn release(&self, g: &Gl, reader: usize) {
        self.shared.frames.release(g, reader);
    }

    /// Its frame takes longer than STUCK (it may still end). A source loaded live (`laterna_source::Env`) ends
    /// endless loops itself; a thread stuck anywhere else (a video, the GL driver) cannot be ended: its last frame
    /// stays, and cueing the scene again loads a new copy. With serialized GL it can hold the GL turn, and then all
    /// MEs wait for it.
    pub fn stuck(&self) -> bool {
        let state = self.state();
        state.status == Status::Ready && state.busy.is_some_and(|since| since.elapsed() > STUCK)
    }

    /// Neither failed nor stuck: a use of the scene can share it (else it is loaded anew).
    pub fn healthy(&self) -> bool {
        !self.failed() && !self.stuck()
    }

    /// Failed to load, or loading / running.
    pub fn failed(&self) -> bool {
        self.error().is_some()
    }
    /// Why it failed.
    pub fn error(&self) -> Option<String> {
        match &self.state().status {
            Status::Failed(e) => Some(e.clone()),
            _ => None,
        }
    }
}

/// Ends the thread without waiting for it: it frees its GL objects and needs GL turns for that (`join_orphans`).
impl Drop for SourceThread {
    fn drop(&mut self) {
        self.state().quit = true;
        self.shared.wake.notify_all();
        if let Some(thread) = self.thread.take() {
            let mut orphans = ORPHANS.lock();
            orphans.retain(|t| !t.is_finished());
            orphans.push(thread);
        }
    }
}
