//! What a source's handle and its thread share: its `Status`, the frame it is asked for, its values and animations, what
//! it measured.

use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_algo_frametime::Cost;
use laterna_base_gl::GLuint;
use laterna_show_types::ids::ControlName;
use laterna_show_types::colour::Harmony;
use laterna_show_types::palette::Palette;
use laterna_show_types::controls::Animation;
use laterna_core::show::state::FrameRateCap;
use laterna_source::{Param, ParamValue};
use parking_lot::{Condvar, Mutex};

use crate::clock::Tick;
use crate::playing::beat::{Beat, Now};
use crate::frames::frame_ring::{FrameRing, RING};

#[derive(Clone, PartialEq, Debug)]
pub enum Status {
    Loading,
    Ready,
    /// did not load, or crashed later (then its last frame is still there)
    Failed(String),
}

/// name -> what it follows
pub type Animations = Arc<Vec<(ControlName, Animation)>>;

/// Every scene's first control: how strongly the beat and the sound move it, both the values that follow them and what
/// the scene hears itself (0..2, 1: as it is).
pub const AUDIO: &str = "@audio";

/// How strongly the scene hears the sound before `AUDIO` (its look's `AudioGain`); no control, passed like one.
pub(super) const AUDIO_GAIN: &str = "@audioGain";

/// A frame that takes longer than this is stuck.
pub(super) const STUCK: Duration = Duration::from_secs(3);

/// How a source is to render from its next frame on: the handle sets it, the thread takes it over whole before each frame.
#[derive(Clone, Default)]
pub(super) struct SourceSettings {
    /// how often it renders
    pub(super) cap: FrameRateCap,
    /// the scene's time (a timeline's clip: where the timeline is); None: it goes on with the ticks
    pub(super) scene_time: Option<f64>,
    /// the beat and the sound at `scene_time` (a timeline's clip under a song); None: the show's beat now
    pub(super) heard: Option<Now>,
    /// the values that follow the beat or the sound, worked out at each frame
    pub(super) animations: Animations,
    pub(super) beat: Option<Arc<Beat>>,
    /// how its colours are connected
    pub(super) harmony: Option<Harmony>,
    /// the colours of the ME that shows it, instead of its own
    pub(super) palette: Option<Arc<Palette>>,
}

/// What the handle and its thread share, behind the mutex.
pub(super) struct SourceState {
    pub(super) status: Status,
    /// since when it renders its current frame (waiting for a GL turn does not count)
    pub(super) busy: Option<Instant>,
    /// the ME's frame counter: a new value asks for a frame
    pub(super) tick: Tick,
    /// the tick (`Tick::n`) its thread was done with last, rendered or left out
    pub(super) done: u64,
    /// a tick its thread has not rendered yet (two MEs showing it ask for the same one)
    pub(super) fresh: bool,
    pub(super) quit: bool,
    /// restart at take: render nothing after the first frame until taken
    pub(super) held: bool,
    pub(super) settings: SourceSettings,
    /// the scene's time starts again at the next frame (a take, a hot cut)
    pub(super) restart_clock: bool,
    pub(super) textures: [GLuint; RING],
    /// the last frame's render time
    pub(super) took: Duration,
    /// the last second's
    pub(super) cost: Option<Cost>,
    /// how long it took to load
    pub(super) load_took: Duration,
    /// "unsupported: ..." from the load report
    pub(super) load_note: Option<String>,
    /// parameter values to set (`onAir`, the scene's controls), before the next frame
    pub(super) vars: Vec<(ControlName, ParamValue)>,
    /// its controls (after loading)
    pub(super) params: Vec<Param>,
    /// the scene's out animation: the number variable `outSeconds` it sets (as of its last frame)
    pub(super) out_seconds: Option<f64>,
    /// frames it did not get to: the next one was due while it had not begun (not counted for a capped scene, which
    /// does not render every one)
    pub(super) missed: u64,
}

impl SourceState {
    pub(super) fn new(held: bool) -> SourceState {
        SourceState {
            status: Status::Loading,
            busy: None,
            tick: Tick::default(),
            done: 0,
            fresh: false,
            quit: false,
            held,
            settings: SourceSettings::default(),
            restart_clock: false,
            textures: [0; RING],
            took: Duration::ZERO,
            cost: None,
            load_took: Duration::ZERO,
            load_note: None,
            vars: vec![],
            params: vec![],
            out_seconds: None,
            missed: 0,
        }
    }
}

/// What the handle and its thread share.
pub(super) struct ThreadLink {
    pub(super) state: Mutex<SourceState>,
    pub(super) wake: Condvar,
    pub(super) frames: FrameRing,
}
