//! The patch graph: ops, ports, links and the per-frame loop.
//! Semantics follow cables core (core_patch.js, core_port.js, core_link.js):
//!  - setting a port only does something when the value changed (arrays always count as changed)
//!  - an out port pushes its value through all links immediately, which runs onChange on the
//!    receiving ops synchronously
//!  - triggers call the linked in-ports in link order, synchronously
//!  - every frame runs onAnimFrame on registered ops, in registration (op creation) order

use crate::cgl::Cgl;
use serde_json::Value as Json;
use std::any::Any;
use std::collections::HashMap;
use std::rc::Rc;

pub type OpId = usize;
pub type PortId = usize;

#[derive(Clone)]
pub enum Value {
    None,
    Num(f64),
    Bool(bool),
    Str(Rc<str>),
    Arr(Rc<Vec<f64>>),
    Obj(Rc<dyn Any>),
}

impl Value {
    /// Number as JavaScript would coerce it in arithmetic.
    pub fn num(&self) -> f64 {
        match self {
            Value::Num(n) => *n,
            Value::Bool(b) => *b as i32 as f64,
            // Number(" ") === 0
            Value::Str(s) => {
                let t = s.trim();
                if t.is_empty() { 0.0 } else { t.parse().unwrap_or(f64::NAN) }
            }
            Value::None => 0.0,
            _ => f64::NAN,
        }
    }
    /// JavaScript truthiness.
    pub fn truthy(&self) -> bool {
        match self {
            Value::Num(n) => *n != 0.0 && !n.is_nan(),
            Value::Bool(b) => *b,
            Value::Str(s) => !s.is_empty(),
            Value::None => false,
            _ => true,
        }
    }
    pub fn as_str(&self) -> String {
        match self {
            Value::Str(s) => s.to_string(),
            Value::Num(n) => format!("{}", n),
            Value::Bool(b) => format!("{}", b),
            _ => String::new(),
        }
    }
    /// JavaScript `!==` for the value kinds cables ports carry.
    pub fn differs(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Num(a), Value::Num(b)) => a != b || a.is_nan(),
            (Value::Bool(a), Value::Bool(b)) => a != b,
            (Value::Str(a), Value::Str(b)) => a != b,
            (Value::None, Value::None) => false,
            (Value::Obj(a), Value::Obj(b)) => !Rc::ptr_eq(a, b),
            _ => true,
        }
    }
    pub fn from_json(j: &Json) -> Value {
        match j {
            Json::Number(n) => Value::Num(n.as_f64().unwrap_or(f64::NAN)),
            Json::Bool(b) => Value::Bool(*b),
            Json::String(s) => Value::Str(s.as_str().into()),
            Json::Array(a) => Value::Arr(Rc::new(a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect())),
            _ => Value::None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Value,
    Trigger,
    Object,
    Array,
    String,
    Texture,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dir {
    In,
    Out,
}

pub struct Port {
    pub op: OpId,
    pub name: String,
    pub dir: Dir,
    pub kind: Kind,
    pub value: Value,
    pub links: Vec<PortId>,
    /// uiAttribs.hidePort: Link.canLink refuses hidden ports, so links to them are dropped
    pub hidden: bool,
    /// port.changeAlways: set() runs onChange even when the value did not change
    pub change_always: bool,
}

/// An op implementation. Ports are created by its constructor through `Builder`.
pub trait Op {
    fn changed(&mut self, _e: &mut Engine, _port: PortId) {}
    fn triggered(&mut self, _e: &mut Engine, _port: PortId) {}
    fn anim_frame(&mut self, _e: &mut Engine, _time: f64) {}
    /// after the whole patch is created and linked (assets load here)
    fn patch_loaded(&mut self, _e: &mut Engine) {}
    /// Patch.EVENT_VALUESSET / op.onLoadedValueSet: every op is created and has its values, no links yet
    fn values_set(&mut self, _e: &mut Engine) {}
    /// op.init: after every op's onLoaded (`patch_loaded`), before port variables are bound (Patch.deSerialize)
    fn init(&mut self, _e: &mut Engine) {}
    /// a "change" listener this op registered on a patch variable (`Engine::var_on`) fired
    fn var_changed(&mut self, _e: &mut Engine, _listener: u64, _v: &Value) {}
    /// patch event "variablesChanged" (a variable was created), see `Builder::on_variables_changed`
    fn variables_changed(&mut self, _e: &mut Engine) {}
    /// this op's function in patch.config was called (`Engine::call_function`)
    fn called(&mut self, _e: &mut Engine, _args: &Value) {}
    /// work due before the frame at `now` (registered with Builder::before_frame): browser timers
    /// (setTimeout fires between animation frames)
    fn before_frame(&mut self, _e: &mut Engine, _now: f64) {}
    /// port.onLinkChanged: a link to `port` (one of this op's ports) was added
    fn link_changed(&mut self, _e: &mut Engine, _port: PortId) {}
    /// cgl.addNextFrameOnceCallback: runs in the next renderStart (see Engine::add_next_frame_once)
    fn frame_once(&mut self, _e: &mut Engine) {}
}

pub type Constructor = fn(&mut Builder) -> Box<dyn Op>;

pub struct OpSlot {
    pub name: String,
    pub id: String,
    pub ports: Vec<PortId>,
    pub imp: Option<Box<dyn Op>>,
    pub supported: bool,
    /// uiAttribs.title: the name given in the editor (empty: none)
    pub title: String,
}

/// The most elements an op makes from a port's number (an array's length, vertices' components): 200 MB of numbers.
/// Above a 2048 x 2048 RGBA picture; cables itself would be out of memory or unusable well before.
pub const MAX_ELEMENTS: f64 = (3 << 23) as f64;
/// The same for a mesh's cells, each of them several vertices and indices.
pub const MAX_CELLS: f64 = (3 << 21) as f64;
/// The longest text an op makes from a port's number.
pub const MAX_TEXT: f64 = (1 << 20) as f64;
/// Tries of an op that draws random numbers until one fits.
pub const MAX_TRIES: usize = 1000;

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
    frame_next: f64,
    frame_interval: f64,
    pub log: Vec<String>,
    /// what `limit` has logged
    limited: std::collections::HashSet<&'static str>,
    /// Live: a frame that still triggers this long after its first 250,000 triggers panics (a Repeat with a huge
    /// count; the patch's source catches it). None: no limit (a render may take its time).
    pub trigger_limit: Option<std::time::Duration>,
    /// Live: files an op is given while the patch runs are read in the background, what it shows stays until then. Off
    /// (loading, renders): the op waits for them.
    pub background_loading: bool,
    /// Live: video files decode on the GPU where it can. Off (renders): on the CPU, the same frames everywhere.
    pub hardware_video: bool,
    /// this frame's triggers, and when they became many
    triggers: u64,
    many_since: Option<std::time::Instant>,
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

/// Patch variables (core_variable.js PatchVariable, patch.setVarValue/getVar) and the
/// "variablesChanged" patch event.
#[derive(Default)]
pub struct Vars {
    list: Vec<PatchVar>,
    index: HashMap<String, usize>,
    /// ops listening to "variablesChanged", in registration order
    changed_listeners: Vec<OpId>,
    next_listener: u64,
}

struct PatchVar {
    value: Value,
    /// "change" listeners in registration order: (listener id, target)
    listeners: Vec<(u64, VarListener)>,
}

#[derive(Clone, Copy)]
pub enum VarListener {
    /// calls `Op::var_changed` with the listener id
    Op(OpId),
    /// port.setVariable: the port is set to every new value
    Port(PortId),
}

/// The key JavaScript uses for `patch._variables[name]` (object keys are strings: 0 -> "0").
pub fn var_key(v: &Value) -> String {
    match v {
        Value::None => "null".into(),
        _ => v.as_str(),
    }
}

pub struct AnimatedPort {
    pub port: PortId,
    pub anim: laterna_algo_keyframes::Anim,
    /// value the last change event was fired for (Port.#oldAnimVal)
    last_fired: Option<f64>,
    // --- timeline ---
    /// frame in which the port was read (port.get() caches per frameNum; see Engine::get_anim)
    read_frame: u64,
    /// (frame, timeline time) the stored value was evaluated at
    eval: (u64, f64),
}

// --- timeline ---
impl AnimatedPort {
    fn new(port: PortId, anim: laterna_algo_keyframes::Anim) -> AnimatedPort {
        AnimatedPort { port, anim, last_fired: None, read_frame: u64::MAX, eval: (u64::MAX, 0.0) }
    }
}

/// Timeline state beyond patch.timer.
#[derive(Default)]
pub struct TimelineState {
    /// op -> indices into Engine::animated (Op.updateAnims); rebuilt when None
    anim_index: Option<HashMap<OpId, Vec<usize>>>,
    /// CABLES.timelineConfig.fps (Ops.TimeLine.TimelineConfig); None = no config (30 fps)
    pub fps: Option<f64>,
    /// last key time of anims on ports that are not animated (they count for patch.animMaxTime)
    pub inactive_anim_max: f64,
}

/// An Anim carried by an object port or a patch variable (Ops.TimeLine.Anim's "Anim" output):
/// the animated port whose anim it is.
pub struct AnimRef(pub PortId);

/// performance.now() readings the reference page takes before the patch constructor starts
/// its timer (11 x 0.1 µs, see docs/protocol.md); keeps key boundaries on the same side.
pub const TIMER_START_EPS: f64 = 11.0 * 1e-7 / 1000.0;

/// Math.random: the LCG of the conformance protocol. Only op code draws from it (the reference page
/// gives cables' internal uuids a generator of their own, see docs/protocol.md).
pub struct Lcg(u32);
impl Lcg {
    pub fn new(seed: u32) -> Lcg {
        Lcg(seed)
    }
    pub fn next(&mut self) -> f64 {
        RANDOM_DRAWS.with(|n| n.set(n.get() + 1));
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 as f64 / 4294967296.0
    }
}

/// The seed new engines start Math.random with: the protocol's 1234567 for renders; a live program may
/// set one from the clock (a browser's Math.random differs on every load).
/// Seed of the generator that fills cables' random textures, fresh for each (protocol.ts RANDOM_TEXTURE_SEED).
pub const RANDOM_TEXTURE_SEED: u32 = 2345678;

pub static RANDOM_SEED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1234567);

thread_local! {
    static RANDOM_DRAWS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Debugging aid (CONF_TRACE_RANDOM=1): Math.random draws so far on this thread; compare with the
/// reference's trace.
pub fn random_draws() -> u64 {
    RANDOM_DRAWS.with(|n| n.get())
}

pub struct Builder<'a> {
    pub e: &'a mut Engine,
    pub op: OpId,
    /// the op's entry in the patch file (multi-port counts and other serialized port attributes)
    pub json: Option<&'a Json>,
}

impl<'a> Builder<'a> {
    /// op.inMultiPort2 / outMultiPort2: sub-ports "<name>_0", "<name>_1", ... (the last one is the
    /// "add port"), as many as the file's multiPortNum (at least `min`). Returns all sub-ports; the
    /// multi-port's value (port.get()) is all but the last. Numbers start at 0, strings at "".
    pub fn multi_port2(&mut self, name: &str, dir: Dir, kind: Kind, min: usize) -> Vec<PortId> {
        let side = if dir == Dir::In { "portsIn" } else { "portsOut" };
        let n = self
            .json
            .and_then(|j| j.get(side))
            .and_then(|p| p.as_array())
            .and_then(|ports| ports.iter().find(|p| p.get("name").and_then(|n| n.as_str()) == Some(name)))
            .and_then(|p| p.get("multiPortNum").or_else(|| p.get("uiAttribs").and_then(|u| u.get("multiPortNum"))))
            .and_then(|v| v.as_f64())
            .map(|v| v as usize)
            .unwrap_or(0)
            .max(min);
        // the multi-port itself (an array port, never linked)
        self.port(name, dir, Kind::Array, Value::None);
        let prefix = if name.ends_with(' ') { name.to_string() } else { format!("{name}_") };
        (0..n)
            .map(|i| {
                let v = match kind {
                    Kind::Value => Value::Num(0.0),
                    Kind::String => Value::Str("".into()),
                    _ => Value::None,
                };
                self.port(&format!("{prefix}{i}"), dir, kind, v)
            })
            .collect()
    }
    fn port(&mut self, name: &str, dir: Dir, kind: Kind, value: Value) -> PortId {
        self.e.add_port(self.op, name, dir, kind, value)
    }
    pub fn in_float(&mut self, name: &str, v: f64) -> PortId {
        self.port(name, Dir::In, Kind::Value, Value::Num(v))
    }
    pub fn in_bool(&mut self, name: &str, v: bool) -> PortId {
        self.port(name, Dir::In, Kind::Value, Value::Bool(v))
    }
    pub fn in_string(&mut self, name: &str, v: &str) -> PortId {
        self.port(name, Dir::In, Kind::String, Value::Str(v.into()))
    }
    pub fn in_trigger(&mut self, name: &str) -> PortId {
        self.port(name, Dir::In, Kind::Trigger, Value::None)
    }
    pub fn in_object(&mut self, name: &str) -> PortId {
        self.port(name, Dir::In, Kind::Object, Value::None)
    }
    pub fn out_trigger(&mut self, name: &str) -> PortId {
        self.port(name, Dir::Out, Kind::Trigger, Value::None)
    }
    pub fn out_number(&mut self, name: &str) -> PortId {
        self.port(name, Dir::Out, Kind::Value, Value::Num(0.0))
    }
    pub fn out_object(&mut self, name: &str) -> PortId {
        self.port(name, Dir::Out, Kind::Object, Value::None)
    }
    pub fn in_texture(&mut self, name: &str) -> PortId {
        self.port(name, Dir::In, Kind::Texture, Value::None)
    }
    pub fn out_texture(&mut self, name: &str) -> PortId {
        self.port(name, Dir::Out, Kind::Texture, Value::None)
    }
    /// port.setUiAttribs({ hidePort: true })
    pub fn hide(&mut self, p: PortId) {
        self.e.ports[p].hidden = true;
    }
    pub fn out_array(&mut self, name: &str) -> PortId {
        self.port(name, Dir::Out, Kind::Array, Value::None)
    }
    pub fn in_array(&mut self, name: &str) -> PortId {
        self.port(name, Dir::In, Kind::Array, Value::None)
    }
    /// op.outString(name): starts as ""
    pub fn out_string(&mut self, name: &str) -> PortId {
        self.port(name, Dir::Out, Kind::String, Value::Str("".into()))
    }
    /// Run `anim_frame` every frame (op.patch.addOnAnimFrame).
    pub fn anim_frame(&mut self) {
        if !self.e.anim_ops.contains(&self.op) {
            self.e.anim_ops.push(self.op);
        }
    }
    pub fn random(&mut self) -> f64 {
        self.e.random.next()
    }
    /// port.changeAlways = true
    pub fn change_always(&mut self, p: PortId) {
        self.e.ports[p].change_always = true;
    }
    /// op.patch.addEventListener("variablesChanged", ...): calls `Op::variables_changed`
    pub fn on_variables_changed(&mut self) {
        self.e.vars.changed_listeners.push(self.op);
    }
    /// Run `before_frame` before every frame (setTimeout, addNextFrameOnceCallback).
    pub fn before_frame(&mut self) {
        if !self.e.before_frame_ops.contains(&self.op) {
            self.e.before_frame_ops.push(self.op);
        }
    }
}

// --- timeline ---
impl<'a> Builder<'a> {
    /// port.setAnimated(true) in an op constructor: keys the port's current value at t=0; a
    /// keyframe animation in the patch file replaces the keys (Anim.deserialize with clear)
    pub fn animated(&mut self, p: PortId) {
        let anim = laterna_algo_keyframes::Anim::constant(self.e.ports[p].value.num());
        self.e.animated.push(AnimatedPort::new(p, anim));
        self.e.timeline.anim_index = None;
    }
}

pub struct LoadReport {
    pub unsupported: Vec<String>,
    pub warnings: Vec<String>,
}

impl Engine {
    pub fn new(cgl: Cgl) -> Engine {
        Engine { ops: vec![], ports: vec![], anim_ops: vec![], cgl, now: 10.0, frame: 0, loading: true, timer_now: None, fps_limit: 0.0, fps_limit_slack_ms: 0.0, frame_next: 0.0, frame_interval: 0.0, log: vec![], limited: Default::default(), trigger_limit: None, background_loading: false, hardware_video: false, triggers: 0, many_since: None, random: Lcg::new(RANDOM_SEED.load(std::sync::atomic::Ordering::Relaxed)), assets_dir: None, timer: Default::default(), animated: vec![], random_seed: 1.0, free_start: 10.0, vars: Vars::default(), functions: HashMap::new(), before_frame_ops: vec![], frame_once: vec![], timeline: Default::default(), named_triggers: HashMap::new() }
    }

    /// cgl.addNextFrameOnceCallback(cb): queue `op`'s frame_once once (already queued: no-op)
    pub fn add_next_frame_once(&mut self, op: OpId) {
        if !self.frame_once.contains(&op) {
            self.frame_once.push(op);
        }
    }

    /// cgl._execOneTimeCallbacks, called by the main loop right after renderStart
    pub fn exec_frame_once(&mut self) {
        let mut i = 0;
        while i < self.frame_once.len() {
            let op = self.frame_once[i];
            self.with_op(op, |o, e| o.frame_once(e));
            i += 1;
        }
        self.frame_once.clear();
        self.cgl.reset_texture_units();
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
    /// Texture.getRandomTexture(cgl): created on first use from 256*256*3 random draws
    /// (getDefaultTextureData "randomUInt"), nearest + repeat. The numbers come from a fresh generator
    /// of their own (RANDOM_TEXTURE_SEED, as on the reference page), not from Math.random.
    pub fn random_texture(&mut self) -> Rc<crate::texture::Texture> {
        if let Some(t) = &self.cgl.random_texture {
            return t.clone();
        }
        use crate::texture::{Filter, PixelFormat, Texture, Wrap};
        const SIZE: usize = 256;
        let mut data = vec![255u8; SIZE * SIZE * 4];
        let mut seed = RANDOM_TEXTURE_SEED;
        for px in data.chunks_exact_mut(4) {
            for c in &mut px[..3] {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                *c = (seed as f64 / 4294967296.0 * 255.0) as u8; // Uint8Array store truncates
            }
        }
        // initFromData uploads with UNPACK_FLIP_Y (textures flip by default), which WebGL applies
        // to typed arrays too: the first row drawn ends up as the top row.
        {
            let row = SIZE * 4;
            let flipped: Vec<u8> = data.chunks_exact(row).rev().flatten().copied().collect();
            data = flipped;
        }
        let t = Texture::new(&self.cgl.gl, SIZE as i32, SIZE as i32, Filter::Nearest, Wrap::Repeat, PixelFormat::Rgba8, Some(&data));
        self.cgl.random_texture = Some(t.clone());
        t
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
    /// Math.seededRandom() (extendjs.js): LCG on Math.randomSeed; a seed of 0 is first replaced
    /// by Math.random() * 999.
    pub fn seeded_random(&mut self) -> f64 {
        if self.random_seed == 0.0 {
            self.random_seed = self.random.next() * 999.0;
        }
        self.random_seed = (self.random_seed * 9301.0 + 49297.0) % 233280.0;
        self.random_seed / 233280.0
    }
    /// patch.freeTimer.get(): seconds since the patch started, 0 until the first frame updated it
    pub fn free_timer(&self) -> f64 {
        if self.frame == 0 { 0.0 } else { self.now - self.free_start }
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

    // -- patch variables and functions (core_patch.js setVarValue/getVar, core_variable.js) -----

    /// patch.getVar(name): the variable's index
    pub fn get_var(&self, name: &str) -> Option<usize> {
        self.vars.index.get(name).copied()
    }
    pub fn var_value(&self, var: usize) -> &Value {
        &self.vars.list[var].value
    }
    /// The patch variables, by name (sorted), with their values.
    pub fn var_list(&self) -> Vec<(String, Value)> {
        let mut v: Vec<(String, Value)> = self.vars.index.iter().map(|(n, i)| (n.clone(), self.vars.list[*i].value.clone())).collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    }
    /// patch.setVarValue(name, v): sets an existing variable, or creates it (its constructor's
    /// change event has no listeners yet) and emits "variablesChanged".
    pub fn set_var_value(&mut self, name: &str, v: Value) -> usize {
        if let Some(i) = self.get_var(name) {
            self.var_set(i, v);
            return i;
        }
        let i = self.vars.list.len();
        self.vars.list.push(PatchVar { value: v, listeners: vec![] });
        self.vars.index.insert(name.to_string(), i);
        // emitEvent walks the live listener list
        let mut k = 0;
        while k < self.vars.changed_listeners.len() {
            let op = self.vars.changed_listeners[k];
            self.with_op(op, |o, e| o.variables_changed(e));
            k += 1;
        }
        i
    }
    /// variable.setValue(v): stores and emits "change" to all listeners (no change check).
    pub fn var_set(&mut self, var: usize, v: Value) {
        self.vars.list[var].value = v.clone();
        // live list, as emitEvent: a listener removed during the walk shifts the rest
        let mut k = 0;
        while k < self.vars.list[var].listeners.len() {
            let (id, target) = self.vars.list[var].listeners[k];
            match target {
                VarListener::Op(op) => self.with_op(op, |o, e| o.var_changed(e, id, &v)),
                VarListener::Port(p) => {
                    if self.ports[p].kind == Kind::Object || self.ports[p].kind == Kind::Texture {
                        self.set(p, Value::None);
                    }
                    self.set(p, v.clone());
                }
            }
            k += 1;
        }
    }
    /// variable.on("change", ...): returns the listener id for `var_off`
    pub fn var_on(&mut self, var: usize, target: VarListener) -> u64 {
        self.vars.next_listener += 1;
        let id = self.vars.next_listener;
        self.vars.list[var].listeners.push((id, target));
        id
    }
    /// variable.off(listener); unknown ids are ignored (cables only warns)
    pub fn var_off(&mut self, id: u64) {
        for v in &mut self.vars.list {
            v.listeners.retain(|(l, _)| *l != id);
        }
    }
    /// port.setVariable(name), as op.initVarPorts runs it after loading
    fn bind_port_variable(&mut self, p: PortId, name: &str) {
        self.animated.retain(|a| a.port != p); // setAnimated(false)
        self.timeline.anim_index = None; // --- timeline ---
        let Some(var) = self.get_var(name) else { return };
        self.var_on(var, VarListener::Port(p));
        let v = self.var_value(var).clone();
        self.set(p, v);
        self.force_change(p);
    }
    /// patch.config[name] = fn
    pub fn set_function(&mut self, name: &str, op: OpId) {
        self.functions.insert(name.to_string(), op);
    }
    /// patch.config[name](args), if it exists
    pub fn call_function(&mut self, name: &str, args: &Value) -> bool {
        let Some(&op) = self.functions.get(name) else { return false };
        self.with_op(op, |o, e| o.called(e, args));
        true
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

    /// Patch.deSerialize: create ops in file order and set their in-port values, then links.
    pub fn load(&mut self, patch: &Json, registry: &HashMap<&'static str, Constructor>) -> LoadReport {
        let mut report = LoadReport { unsupported: vec![], warnings: vec![] };
        let mut by_id: HashMap<String, OpId> = HashMap::new();
        let mut port_vars: Vec<(PortId, String)> = vec![];
        let ops = patch.get("ops").and_then(|o| o.as_array()).map(|v| v.as_slice()).unwrap_or(&[]);

        // new Patch(): this.timer.play()
        self.timer.play_at(self.now + TIMER_START_EPS);
        self.free_start = self.now + TIMER_START_EPS;

        for o in ops {
            laterna_base_gl::let_others();
            let name = o.get("objName").and_then(|v| v.as_str()).unwrap_or("?").to_string();
            let id = o.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let op = self.ops.len();
            self.ops.push(OpSlot { name: name.clone(), id: id.clone(), ports: vec![], imp: None, supported: false, title: o.pointer("/uiAttribs/title").and_then(|t| t.as_str()).unwrap_or("").to_string() });
            by_id.insert(id, op);
            if let Some(ctor) = registry.get(name.as_str()) {
                let imp = ctor(&mut Builder { e: self, op, json: Some(o) });
                self.ops[op].imp = Some(imp);
                self.ops[op].supported = true;
            } else if !report.unsupported.contains(&name) {
                report.unsupported.push(name.clone());
            }
            for pin in o.get("portsIn").and_then(|p| p.as_array()).map(|v| v.as_slice()).unwrap_or(&[]) {
                let (Some(pname), Some(v)) = (pin.get("name").and_then(|n| n.as_str()), pin.get("value")) else { continue };
                if let Some(p) = self.find_port(op, pname) {
                    if self.ports[p].kind != Kind::Object && self.ports[p].kind != Kind::Texture {
                        self.set(p, Value::from_json(v));
                    }
                }
            }
            // port.deSerializeSettings: keyframe animation, useVariable
            for pin in o.get("portsIn").and_then(|p| p.as_array()).map(|v| v.as_slice()).unwrap_or(&[]) {
                let Some(pname) = pin.get("name").and_then(|n| n.as_str()) else { continue };
                if let (Some(var), Some(p)) = (pin.get("useVariable").and_then(|v| v.as_str()).filter(|v| !v.is_empty()), self.find_port(op, pname)) {
                    port_vars.push((p, var.to_string()));
                }
                let animated = pin.get("animated").map(|a| a.as_bool().unwrap_or(false) || a.as_f64().unwrap_or(0.0) != 0.0).unwrap_or(false);
                let anim_json = pin.get("anim").filter(|a| a.is_object());
                if !animated && anim_json.is_none() {
                    continue;
                }
                let Some(p) = self.find_port(op, pname) else { continue };
                // --- timeline --- animated by its op's constructor (Builder::animated): the file's
                // keys replace the constructor's
                if let Some(i) = self.animated.iter().position(|a| a.port == p) {
                    if let Some(j) = anim_json {
                        let anim = laterna_algo_keyframes::Anim::from_json(j);
                        // Anim.deserialize: "if (obj.loop) this.loop = obj.loop"
                        self.animated[i].anim = match anim.looping() {
                            laterna_algo_keyframes::Loop::Off => anim.with_looping(self.animated[i].anim.looping()),
                            _ => anim,
                        };
                    }
                    continue;
                }
                let mut anim = anim_json.map(laterna_algo_keyframes::Anim::from_json).unwrap_or_default();
                if anim.keys().is_empty() {
                    // setAnimated(true) on a port without keys keys its current value at t=0
                    anim = laterna_algo_keyframes::Anim::constant(self.ports[p].value.num()).with_looping(anim.looping());
                }
                if animated {
                    self.animated.push(AnimatedPort::new(p, anim));
                    self.timeline.anim_index = None; // --- timeline ---
                } else {
                    // --- timeline --- port.anim without animation still counts for animMaxTime
                    self.timeline.inactive_anim_max = self.timeline.inactive_anim_max.max(anim.length());
                }
            }
        }

        // Patch.EVENT_VALUESSET / op.onLoadedValueSet, for all ops before the links are created. Ports
        // an op creates there (e.g. CustomShader's uniforms) get their saved values afterwards
        // (initDataOnLoad does that in the op).
        let base = self.ops.len() - ops.len();
        for (i, o) in ops.iter().enumerate() {
            let op = base + i;
            let before = self.ops[op].ports.len();
            self.with_op(op, |o, e| o.values_set(e));
            if self.ops[op].ports.len() == before {
                continue;
            }
            let new: Vec<PortId> = self.ops[op].ports[before..].to_vec();
            for pin in o.get("portsIn").and_then(|p| p.as_array()).map(|v| v.as_slice()).unwrap_or(&[]) {
                let (Some(pname), Some(v)) = (pin.get("name").and_then(|n| n.as_str()), pin.get("value")) else { continue };
                if let Some(&p) = new.iter().find(|&&p| self.ports[p].name.as_str() == pname) {
                    if self.ports[p].kind != Kind::Object && self.ports[p].kind != Kind::Texture {
                        self.set(p, Value::from_json(v));
                    }
                }
            }
        }

        let mut links = vec![];
        for o in ops {
            for side in ["portsIn", "portsOut"] {
                for port in o.get(side).and_then(|p| p.as_array()).map(|v| v.as_slice()).unwrap_or(&[]) {
                    for l in port.get("links").and_then(|l| l.as_array()).map(|v| v.as_slice()).unwrap_or(&[]) {
                        let s = |k: &str| l.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
                        links.push((s("objOut"), s("portOut"), s("objIn"), s("portIn")));
                    }
                }
            }
        }
        links.dedup();
        for (obj_out, port_out, obj_in, port_in) in links {
            let (Some(&a), Some(&b)) = (by_id.get(&obj_out), by_id.get(&obj_in)) else { continue };
            let pa = self.find_port(a, &port_out).or_else(|| self.placeholder_port(a, &port_out, Dir::Out));
            let pb = self.find_port(b, &port_in).or_else(|| self.placeholder_port(b, &port_in, Dir::In));
            let (Some(pa), Some(pb)) = (pa, pb) else {
                report.warnings.push(format!("link {}.{} -> {}.{}: port not found", self.ops[a].name, port_out, self.ops[b].name, port_in));
                continue;
            };
            if self.ports[pa].links.contains(&pb) {
                continue;
            }
            if self.ports[pa].hidden || self.ports[pb].hidden {
                report.warnings.push(format!("link {}.{} -> {}.{}: hidden port, not linked (as in cables)", self.ops[a].name, port_out, self.ops[b].name, port_in));
                continue;
            }
            self.ports[pa].links.push(pb);
            self.ports[pb].links.push(pa);
            // Link.link: p1 (the in-port) then p2 (the out-port) run onLinkChanged
            for p in [pb, pa] {
                let op = self.ports[p].op;
                self.with_op(op, |o, e| o.link_changed(e, p));
            }
            // new Link(): the in-port takes the current out value
            if self.ports[pa].kind != Kind::Trigger {
                let v = self.ports[pa].value.clone();
                self.set(pb, v);
            }
        }
        // Patch.deSerialize order: op.onLoaded() for all ops, then op.init(), then op.initVarPorts()
        // (each op's ports in creation order)
        for op in 0..self.ops.len() {
            laterna_base_gl::let_others();
            self.with_op(op, |o, e| o.patch_loaded(e));
        }
        for op in 0..self.ops.len() {
            self.with_op(op, |o, e| o.init(e));
        }
        port_vars.sort_by_key(|&(p, _)| (self.ports[p].op, self.ops[self.ports[p].op].ports.iter().position(|&q| q == p)));
        for (p, name) in port_vars {
            self.bind_port_variable(p, &name);
        }
        report
    }

    /// Unsupported ops get ports on demand so the rest of the graph still links up.
    fn placeholder_port(&mut self, op: OpId, name: &str, dir: Dir) -> Option<PortId> {
        if self.ops[op].supported {
            return None;
        }
        let id = self.ports.len();
        self.ports.push(Port { op, name: name.into(), dir, kind: Kind::Value, value: Value::None, links: vec![], hidden: false, change_always: false });
        self.ops[op].ports.push(id);
        Some(id)
    }

    // -- frame loop -----------------------------------------------------------------------------

    /// patch.exec() for one frame at `now` seconds on the patch clock.
    /// Due time (patch clock, s) of setTimeout(cb, delay_s * 1000), scheduled like the conformance reference
    /// does (docs/protocol.md "Timers"): on the virtual clock, from the running timer's due time inside a timer
    /// callback, at least 4 ms; except short timers started while loading, which run in real time there and
    /// so fire before the first frame (cables' own loading timeouts are 100 ms). One started from such a timer's
    /// callback while loading counts from that callback (the reference repeats it in real time while loading).
    pub fn timeout_due(&self, delay_s: f64) -> f64 {
        let d = if delay_s.is_nan() || delay_s < 0.0 { 0.0 } else { delay_s };
        if self.loading && self.timer_now.is_none() && d <= 0.1 {
            return self.now;
        }
        self.timer_now.unwrap_or(self.now) + d.max(0.004)
    }

    pub fn frame(&mut self, now: f64) {
        self.now = now;
        self.timer_now = None;
        self.triggers = 0;
        self.many_since = None;
        self.frame += 1;
        // browser timers and next-frame callbacks, before the frame (requestAnimationFrame)
        for i in 0..self.before_frame_ops.len() {
            let op = self.before_frame_ops[i];
            self.with_op(op, |o, e| o.before_frame(e, now));
        }
        // CglRenderLoop.exec: with an FPS limit the whole frame (timer, anims, render) is skipped until more than
        // 1000 / limit ms passed since the last rendered one; the canvas keeps the last image. 60 fps steps with
        // limit 30 render frames 1, 2, 4, 6, ... (the limit is set by the MainLoop inside frame 1).
        if self.fps_limit > 0.0 {
            self.frame_interval = 1000.0 / self.fps_limit;
        }
        let now_ms = now * 1000.0 + 0.0001; // CABLES.now(): performance.now, first call in the frame
        let delta = now_ms - self.frame_next;
        if !(self.fps_limit == 0.0 || delta > self.frame_interval - self.fps_limit_slack_ms) {
            return;
        }
        let interval = self.frame_interval;
        if interval > 0.0 {
            self.frame_next = now_ms - delta % interval;
        }
        // patch.updateAnims: timer.update(rAF timestamp); onAnimFrame ops get the timeline time
        self.timer.update(now);
        let time = self.timer.time();
        // Animated ports evaluate lazily on port.get(), so every read this frame sees the value
        // at the current timeline time...
        let t = self.timer.time();
        for i in 0..self.animated.len() {
            // --- timeline --- read before the timer update (a browser timer triggered its op):
            // the value stays cached for this frame, as port.get() caches per frameNum
            if self.animated[i].read_frame == self.frame {
                continue;
            }
            self.eval_anim(i, t);
        }
        for i in 0..self.anim_ops.len() {
            let op = self.anim_ops[i];
            self.with_op(op, |o, e| o.anim_frame(e, time));
        }
        // ...and the change event follows on EVENT_RENDER_FRAME, after the frame was rendered
        // (Port.updateAnim). Ops that cache a value in onChange see it one frame late, as in cables.
        for i in 0..self.animated.len() {
            let p = self.animated[i].port;
            let v = self.ports[p].value.num();
            if self.animated[i].last_fired != Some(v) {
                self.animated[i].last_fired = Some(v);
                let op = self.ports[p].op;
                self.with_op(op, |o, e| o.changed(e, p));
            }
        }
    }
}

// Animated ports evaluate lazily in cables (port.get(): once per frame, at the timer time of the
// first read). Engine::frame evaluates them all after the timer update; a port is evaluated again
// when its op is triggered (op.updateAnims) or the timeline is moved (`timeline_set_time`) before
// it was read in this frame, so ops that seek the timer or overwrite its time affect the rest of
// the frame like in cables.
impl Engine {
    /// stores the port's anim value at timeline time `t`
    fn eval_anim(&mut self, i: usize, t: f64) -> f64 {
        let v = self.anim_value(i, t);
        let p = self.animated[i].port;
        self.ports[p].value = Value::Num(v);
        self.animated[i].eval = (self.frame, t);
        v
    }

    /// Anim.getValue(t) of `animated[i]`, playing clip keys (EASING_CLIP) from patch variables
    pub fn anim_value(&mut self, i: usize, t: f64) -> f64 {
        if !self.animated[i].anim.has_clips() {
            return self.animated[i].anim.value_at(t);
        }
        // taken out while it runs: a clip plays another animated port's anim
        let anim = std::mem::take(&mut self.animated[i].anim);
        let v = anim.value_at_with(t, &mut |id, perc| self.clip_value(id, perc));
        self.animated[i].anim = anim;
        v
    }

    /// key.clip = patch.getVar(key.clipId).getValue(); clip.getValue(perc * clip.getLength())
    fn clip_value(&mut self, id: &str, perc: f64) -> Option<f64> {
        let var = self.get_var(id)?;
        let port = match self.var_value(var) {
            Value::Obj(o) => o.downcast_ref::<AnimRef>()?.0,
            _ => return None,
        };
        let j = self.anim_slot(port)?;
        let len = self.animated[j].anim.length();
        Some(self.anim_value(j, perc * len))
    }

    /// index into `animated` of an animated port
    pub fn anim_slot(&self, port: PortId) -> Option<usize> {
        self.animated.iter().position(|a| a.port == port)
    }

    /// op.updateAnims(): port.updateAnim() for each animated in-port of the op, in port order
    pub fn update_op_anims(&mut self, op: OpId) {
        if self.timeline.anim_index.is_none() {
            let mut index: HashMap<OpId, Vec<usize>> = HashMap::new();
            for (i, a) in self.animated.iter().enumerate() {
                index.entry(self.ports[a.port].op).or_default().push(i);
            }
            for list in index.values_mut() {
                list.sort_by_key(|&i| {
                    let p = self.animated[i].port;
                    self.ops[self.ports[p].op].ports.iter().position(|&q| q == p)
                });
            }
            self.timeline.anim_index = Some(index);
        }
        let Some(list) = self.timeline.anim_index.as_ref().and_then(|m| m.get(&op)).cloned() else { return };
        for i in list {
            self.get_anim(i);
            // updateAnim: change event when the value differs from the one last fired
            let p = self.animated[i].port;
            let v = self.ports[p].value.num();
            if self.animated[i].last_fired != Some(v) {
                self.animated[i].last_fired = Some(v);
                self.with_op(op, |o, e| o.changed(e, p));
            }
        }
    }

    /// port.get() on an animated port: the first read in a frame evaluates at the timer time
    pub fn get_anim(&mut self, i: usize) -> f64 {
        if self.animated[i].read_frame != self.frame {
            self.animated[i].read_frame = self.frame;
            let t = self.timer.time();
            if self.animated[i].eval != (self.frame, t) {
                return self.eval_anim(i, t);
            }
        }
        self.ports[self.animated[i].port].value.num()
    }

    /// timer.setTime(t); animated ports not read yet in this frame see the new time
    pub fn timeline_set_time(&mut self, t: f64) {
        self.timer.set_time(t);
        let t = self.timer.time();
        for i in 0..self.animated.len() {
            if self.animated[i].read_frame != self.frame {
                self.eval_anim(i, t);
            }
        }
    }

    /// patch.updateAnimMaxTime(): the last key time over all port anims (at least 0)
    pub fn anim_max_time(&self) -> f64 {
        self.animated.iter().map(|a| a.anim.length()).fold(self.timeline.inactive_anim_max, f64::max).max(0.0)
    }
}

// --- trig ---
impl Engine {
    /// patch.namedTriggers[name] = patch.namedTriggers[name] || []
    pub fn named_trigger_ensure(&mut self, name: &str) {
        self.named_triggers.entry(name.to_string()).or_default();
    }
    /// Remove `op`'s callback from patch.namedTriggers[name] (splice of indexOf).
    pub fn named_trigger_remove(&mut self, name: &str, op: OpId) {
        if let Some(list) = self.named_triggers.get_mut(name) {
            if let Some(i) = list.iter().position(|&o| o == op) {
                list.remove(i);
            }
        }
    }
    /// Push `op`'s callback onto patch.namedTriggers[name].
    pub fn named_trigger_add(&mut self, name: &str, op: OpId) {
        self.named_triggers.entry(name.to_string()).or_default().push(op);
    }
    /// Call every callback in patch.namedTriggers[name] (`Op::called`); false when the name is unknown.
    pub fn fire_named_trigger(&mut self, name: &str) -> bool {
        let Some(list) = self.named_triggers.get(name) else { return false };
        for op in list.clone() {
            self.with_op(op, |o, e| o.called(e, &Value::None));
        }
        true
    }
}
