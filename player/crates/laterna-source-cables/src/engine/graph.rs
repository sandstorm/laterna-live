//! `Engine`: the ops and ports of a patch; reading and setting port values, which runs onChange along the links,
//! and firing triggers.

use std::collections::HashMap;
use std::rc::Rc;
use laterna_source::Env;
use crate::cgl::Cgl;
use super::op::{Op, OpSlot};
use super::port::{Dir, Kind, Port};
use super::random::Lcg;
use super::timeline::{AnimatedPort, TimelineState};
use super::value::{OpId, PortId, Value};
use super::vars::Vars;

/// A frame with more triggers than this is looked at (`Engine::trigger_limit`).
const MANY_TRIGGERS: u64 = 250_000;

pub struct Engine {
    pub ops: Vec<OpSlot>,
    pub ports: Vec<Port>,
    pub anim_ops: Vec<OpId>,
    pub cgl: Cgl,
    /// Seconds on the patch clock (performance.now based, like CABLES.Timer).
    pub now: f64,
    pub frame: u64,
    /// true until the first real frame (construction and load frames): see timeout_due
    pub loading: bool,
    /// due time of the browser timer whose callback is running (a setTimeout inside it counts from there)
    pub timer_now: Option<f64>,
    /// patch.config.fpsLimit (set by the MainLoop op while it renders; 0 = every frame)
    pub fps_limit: f64,
    /// slack (ms) on the FPS-limit comparison: 0 in conformance renders (cables' strict `delta > interval`); live
    /// output sets 1 ms, since its frame times are exact multiples (no browser jitter) and a limit equal to the output
    /// rate would otherwise drop every other frame on a tie
    pub fps_limit_slack_ms: f64,
    /// CglRenderLoop._frameNext / _frameInterval (ms)
    pub(super) frame_next: f64,
    pub(super) frame_interval: f64,
    pub log: Vec<String>,
    /// what `limit` has logged
    limited: std::collections::HashSet<&'static str>,
    /// Live: a frame that still triggers this long after its first 250,000 triggers panics (a Repeat with a huge
    /// count; the patch's source catches it). None: no limit (a render may take its time).
    pub trigger_limit: Option<std::time::Duration>,
    /// Live: files an op is given while the patch runs are read in the background, what it shows stays until then. Off
    /// (loading, renders): the op waits for them.
    pub background_loading: bool,
    /// Live (a show): Date.now() is the wall clock; not live (a render): no devices, and Date.now() follows the frame time.
    pub live: bool,
    /// The sound inputs open (`Env::sound_inputs`: live, or a render given a sound); else they are silent.
    pub sound_inputs: bool,
    /// How strongly the sound inputs are heard (1: as they are).
    pub audio_level: f32,
    /// how its analysers' spectrums follow the sound (None: as the analyser gives them)
    pub sound_follow: Option<laterna_source::SoundFollow>,
    /// this frame's triggers, and when they became many
    pub(super) triggers: u64,
    pub(super) many_since: Option<std::time::Instant>,
    pub random: Lcg,
    /// where patch assets (textures, ...) are looked up
    pub assets_dir: Option<std::path::PathBuf>,
    /// patch.timer: the timeline clock that drives animated ports
    pub timer: laterna_algo_keyframes::Timer,
    /// ports with keyframe animation, in the order cables registers their per-frame update
    pub animated: Vec<AnimatedPort>,
    /// Math.randomSeed: global state of Math.seededRandom (extendjs.js), shared by all ops
    pub random_seed: f64,
    /// patch.freeTimer start (it plays in the Patch constructor), see `free_timer`
    pub free_start: f64,
    /// patch variables (patch._variables), see `set_var_value`
    pub vars: Vars,
    /// patch.config entries that hold functions (Ops.Cables.Function): name -> op
    pub functions: HashMap<String, OpId>,
    /// ops with Op::before_frame work (browser timers), in registration order
    pub before_frame_ops: Vec<OpId>,
    /// cgl._onetimeCallbacks: ops whose frame_once runs at the next renderStart
    pub frame_once: Vec<OpId>,
    // --- timeline ---
    pub timeline: TimelineState,
    // --- trig ---
    /// patch.namedTriggers: name -> receiving ops (Ops.Trigger.TriggerReceive), in registration order
    pub named_triggers: HashMap<String, Vec<OpId>>,
}

impl Engine {
    /// An engine with nothing loaded; Math.random starts at `env.seed`.
    pub fn new(cgl: Cgl, env: Env) -> Engine {
        Engine { ops: vec![], ports: vec![], anim_ops: vec![], cgl, now: 10.0, frame: 0, loading: true, timer_now: None, fps_limit: 0.0, fps_limit_slack_ms: 0.0, frame_next: 0.0, frame_interval: 0.0, log: vec![], limited: Default::default(), trigger_limit: None, background_loading: false, live: env.live, sound_inputs: env.sound_inputs, audio_level: 1.0, sound_follow: None, triggers: 0, many_since: None, random: Lcg::new(env.seed), assets_dir: None, timer: Default::default(), animated: vec![], random_seed: 1.0, free_start: 10.0, vars: Vars::default(), functions: HashMap::new(), before_frame_ops: vec![], frame_once: vec![], timeline: Default::default(), named_triggers: HashMap::new() }
    }

    // -- values ---------------------------------------------------------------------------------
    pub fn get(&self, p: PortId) -> &Value {
        &self.ports[p].value
    }

    pub fn num(&self, p: PortId) -> f64 {
        self.ports[p].value.num()
    }

    pub fn bool(&self, p: PortId) -> bool {
        self.ports[p].value.truthy()
    }

    /// A texture carried by a port (CGL.Texture), if any.
    pub fn texture(&self, p: PortId) -> Option<Rc<crate::texture::Texture>> {
        match &self.ports[p].value {
            Value::Obj(o) => o.clone().downcast::<crate::texture::Texture>().ok(),
            _ => None,
        }
    }

    /// a shader object on a port (outShader.setRef(shader)), see cgl::ShaderHandle
    pub fn shader(&self, p: PortId) -> Option<crate::cgl::ShaderId> {
        match &self.ports[p].value {
            Value::Obj(o) => o.clone().downcast::<crate::cgl::ShaderHandle>().ok().map(|h| h.0),
            _ => None,
        }
    }

    pub fn set_shader(&mut self, p: PortId, s: crate::cgl::ShaderId) {
        self.set(p, Value::Obj(Rc::new(crate::cgl::ShaderHandle(s))));
    }

    pub fn set_texture(&mut self, p: PortId, t: Option<Rc<crate::texture::Texture>>) {
        self.set(p, match t {
            Some(t) => Value::Obj(t),
            None => Value::None,
        });
    }

    /// Texture.getTempTexture(cgl): 256x256 diagonal stripes ("stripes" default texture data), linear + repeat
    pub fn temp_texture(&mut self) -> Rc<crate::texture::Texture> {
        if let Some(t) = &self.cgl.temp_texture {
            return t.clone();
        }
        use crate::texture::{Filter, PixelFormat, Texture, Wrap};
        const SIZE: usize = 256;
        let mut rows: Vec<Vec<u8>> = Vec::with_capacity(SIZE);
        for y in 0..SIZE {
            let mut row = Vec::with_capacity(SIZE * 4);
            for x in 0..SIZE {
                let base = if (x + y) % 64 < 32 { 200.0 } else { 40.0 };
                let v = (base + (y as f64 / SIZE as f64) * 25.0 + (x as f64 / SIZE as f64) * 25.0) as u8; // Uint8Array store truncates
                row.extend([v, v, v, 255]);
            }
            rows.push(row);
        }
        // initFromData with UNPACK_FLIP_Y: the first row ends up at the top
        let data: Vec<u8> = rows.into_iter().rev().flatten().collect();
        let t = Texture::new(&self.cgl.gl, SIZE as i32, SIZE as i32, Filter::Linear, Wrap::Repeat, PixelFormat::Rgba8, Some(&data));
        self.cgl.temp_texture = Some(t.clone());
        t
    }

    /// the op name at the other end of a port's first link
    pub fn linked_op_name(&self, p: PortId) -> Option<String> {
        let other = *self.ports[p].links.first()?;
        Some(self.ops[self.ports[other].op].name.clone())
    }

    pub fn is_linked(&self, p: PortId) -> bool {
        !self.ports[p].links.is_empty()
    }

    /// port.set(v)
    pub fn set(&mut self, p: PortId, v: Value) {
        let port = &self.ports[p];
        if !(v.differs(&port.value) || port.change_always || port.kind == Kind::Array || port.kind == Kind::Texture) {
            return;
        }
        self.ports[p].value = v;
        let (dir, op) = (self.ports[p].dir, self.ports[p].op);
        if dir == Dir::In {
            self.with_op(op, |o, e| o.changed(e, p));
        } else {
            for i in 0..self.ports[p].links.len() {
                let target = self.ports[p].links[i];
                let v = self.ports[p].value.clone();
                if self.ports[target].kind != Kind::Trigger {
                    self.set(target, v);
                }
            }
        }
    }

    pub fn set_num(&mut self, p: PortId, v: f64) {
        self.set(p, Value::Num(v));
    }

    /// A count or size from a port, at most `max` (logged once per `what`): a typo or an animation that runs away
    /// must not take all memory or hang the patch. NaN stays.
    pub fn limit(&mut self, what: &'static str, n: f64, max: f64) -> f64 {
        if !(n > max) {
            return n;
        }
        if self.limited.insert(what) {
            self.log.push(format!("{}: {} is too many, limited to {}", what, n, max));
        }
        max
    }

    /// Many triggers in this frame: too many for `trigger_limit`?
    #[cold]
    fn check_triggers(&mut self, p: PortId) {
        let since = *self.many_since.get_or_insert_with(std::time::Instant::now);
        if self.trigger_limit.is_some_and(|l| since.elapsed() > l) {
            let op = &self.ops[self.ports[p].op].name;
            panic!("endless triggers: {} in one frame so far, the last from {}", self.triggers, op);
        }
    }

    /// outTrigger.trigger()
    pub fn trigger(&mut self, p: PortId) {
        self.triggers += 1;
        if self.triggers >= MANY_TRIGGERS && self.triggers % 256 == 0 {
            self.check_triggers(p);
        }
        for i in 0..self.ports[p].links.len() {
            let target = self.ports[p].links[i];
            let op = self.ports[target].op;
            // --- timeline --- port._onTriggered: "if (op.hasAnimPort) op.updateAnims()"
            if !self.animated.is_empty() {
                self.update_op_anims(op);
            }
            self.with_op(op, |o, e| o.triggered(e, target));
        }
    }

    /// port.forceChange(): run the owning op's onChange without a value change (in-ports only;
    /// cables ops don't put onChange on out-ports)
    pub fn force_change(&mut self, p: PortId) {
        if self.ports[p].dir == Dir::In {
            let op = self.ports[p].op;
            self.with_op(op, |o, e| o.changed(e, p));
        }
    }

    /// op.addInPort/addOutPort, also after construction (ops that create ports dynamically).
    pub fn add_port(&mut self, op: OpId, name: &str, dir: Dir, kind: Kind, value: Value) -> PortId {
        let id = self.ports.len();
        self.ports.push(Port { op, name: name.into(), dir, kind, value, links: vec![], hidden: false, change_always: false });
        self.ops[op].ports.push(id);
        id
    }

    /// Takes the op out of its slot while it runs, so it can call back into the engine.
    pub fn with_op(&mut self, op: OpId, f: impl FnOnce(&mut dyn Op, &mut Engine)) {
        if let Some(mut imp) = self.ops[op].imp.take() {
            f(imp.as_mut(), self);
            self.ops[op].imp = Some(imp);
        }
    }

    // -- loading --------------------------------------------------------------------------------
    pub fn find_port(&self, op: OpId, name: &str) -> Option<PortId> {
        self.ops[op].ports.iter().copied().find(|&p| self.ports[p].name == name)
    }
}
