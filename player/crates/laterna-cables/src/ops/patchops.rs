//! Small patch / trigger / utility ops that corpus and challenge patches use: TriggerLimiter, MonoFlop,
//! LoadingStatus_v2, UIMode, AssetPathURL, GaussianRandomArray, TextureColorPick, ArrayToTexture_v2, DateAndTime, ValidTexture.

use super::arrays::StrArray;
use super::mathx::{func, Cx, Ev, P::*};
use crate::engine::{Builder, Engine, Op, PortId, Value, MAX_ELEMENTS, MAX_TEXT};
use std::rc::Rc;

/// Ops.Trigger.TriggerLimiter: passes a trigger at most every n ms (CABLES.now(): the patch clock in ms)
pub fn trigger_limiter(b: &mut Builder) -> Box<dyn Op> {
    let mut last = 0.0;
    func(b, &[T("In Trigger"), F("Milliseconds", 300.0), OT("Out Trigger"), ON("Progress", 0.0)], false, move |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let now = c.e.now * 1000.0;
        let ms = c.n(1);
        let prog = ((now - last) / ms).clamp(0.0, 1.0);
        c.set(3, if prog.is_nan() { 0.0 } else { prog });
        if now >= last + ms {
            last = now;
            c.trig(2);
        }
    })
}

// Ops.Boolean.MonoFlop ---------------------------------------------------------------------------------

struct MonoFlop {
    trigger: PortId,
    duration: PortId,
    value_true: PortId,
    value_false: PortId,
    reset: PortId,
    activated: PortId,
    ended: PortId,
    result: PortId,
    /// due time of the pending setTimeout
    due: Option<f64>,
}

pub fn mono_flop(b: &mut Builder) -> Box<dyn Op> {
    let trigger = b.in_trigger("Trigger");
    let duration = b.in_float("Duration", 1.0);
    let value_true = b.in_float("Value True", 1.0);
    let value_false = b.in_float("Value False", 0.0);
    let reset = b.in_trigger("Reset");
    let activated = b.out_trigger("Activated");
    let ended = b.out_trigger("Ended");
    let result = b.out_number("Result");
    b.e.set(result, Value::Bool(false));
    b.before_frame();
    Box::new(MonoFlop { trigger, duration, value_true, value_false, reset, activated, ended, result, due: None })
}

impl Op for MonoFlop {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.reset {
            let v = e.get(self.value_false).clone();
            e.set(self.result, v);
            self.due = None;
        } else if p == self.trigger {
            // result.get() == valueFalse.get() (false == 0 in JS)
            if e.get(self.result).num() == e.num(self.value_false) {
                e.trigger(self.activated);
            }
            let v = e.get(self.value_true).clone();
            e.set(self.result, v);
            self.due = Some(e.timeout_due(e.num(self.duration)));
        }
    }
    fn before_frame(&mut self, e: &mut Engine, now: f64) {
        if let Some(due) = self.due.filter(|d| *d <= now) {
            self.due = None;
            let prev = e.timer_now.replace(due);
            let v = e.get(self.value_false).clone();
            e.set(self.result, v);
            e.trigger(self.ended);
            e.timer_now = prev;
        }
    }
}

// Ops.Cables.LoadingStatus_v2 ----------------------------------------------------------------------

/// The player loads assets before the first frame, so the only loading job left when the op first runs
/// is its own "loadingStatusInit" (started in its constructor, finished after its first exe).
struct LoadingStatus {
    exe: PortId,
    play_timeline: PortId,
    next: PortId,
    finished_initial: PortId,
    loading: PortId,
    progress: PortId,
    jobs: PortId,
    loading_finished: PortId,
    init_pending: bool,
    first_time: bool,
    finished_once: bool,
}

pub fn loading_status_v2(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("exe");
    let play_timeline = b.in_bool("Play Timeline", true);
    b.in_bool("Console Logging", false);
    let next = b.out_trigger("Next");
    let finished_initial = b.out_number("Finished Initial Loading");
    let loading = b.out_number("Loading");
    let progress = b.out_number("Progress");
    let jobs = b.out_array("Jobs");
    let loading_finished = b.out_trigger("Trigger Loading Finished ");
    Box::new(LoadingStatus { exe, play_timeline, next, finished_initial, loading, progress, jobs, loading_finished, init_pending: true, first_time: true, finished_once: false })
}

impl LoadingStatus {
    fn update_status(&mut self, e: &mut Engine, progress: f64) {
        if !e.is_linked(self.exe) {
            return;
        }
        e.set_num(self.progress, progress);
        let not_finished = self.init_pending;
        let list: Vec<String> = if not_finished { vec!["loadingStatusInit".into()] } else { vec![] };
        e.set(self.jobs, Value::Obj(Rc::new(StrArray(list))));
        if not_finished {
            if self.first_time {
                e.timer.set_time(0.0);
                if e.bool(self.play_timeline) {
                    e.timer.play();
                } else {
                    e.timer.pause();
                }
            }
            self.first_time = false;
        } else {
            self.finished_once = true;
        }
        e.set_num(self.finished_initial, self.finished_once as i32 as f64);
        let was_loading = e.num(self.loading) != 0.0;
        if was_loading && !not_finished {
            e.trigger(self.loading_finished);
        }
        e.set_num(self.loading, not_finished as i32 as f64);
    }
}

impl Op for LoadingStatus {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // getProgress(): the share of finished jobs at the last checkStatus (before this op's own job
        // finished: the other jobs, all done)
        self.update_status(e, 0.0);
        e.trigger(self.next);
        if self.init_pending {
            self.init_pending = false;
            // loading.finished(id) -> checkStatus -> "finishedTask"
            self.update_status(e, 1.0);
        }
    }
}

/// Ops.Cables.UIMode: not in the editor, no overlay, no remote viewer, not standalone
pub fn ui_mode(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[ON("UI", 0.0), ON("Overlay Mode", 0.0), ON("Remote Viewer", 0.0), ON("Is Standalone", 0.0), ON("Canvas Mode", 0.0), ON("Patch Field Visible", 0.0)], true, |c, ev| {
        if ev == Ev::Init {
            c.set_bool(0, false);
            c.set_bool(1, false);
            c.set_bool(2, false);
            c.set_bool(3, false);
            c.setv(4, Value::None);
        }
    })
}

/// Ops.Cables.AssetPathURL: getFilePath(getAssetPath() + filename) of an exported patch ("assets/")
pub fn asset_path_url(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("Filename", ""), OS("Path")], true, |c, ev| {
        if matches!(ev, Ev::Init | Ev::Change(0)) {
            let f = c.s(0);
            let p = if f.is_empty() { String::new() } else { format!("assets/{f}").replacen("//", "/", 1) };
            c.setv(1, Value::Str(p.into()));
        }
    })
}

/// Ops.Math.GaussianRandomArray: Marsaglia polar method on Math.seededRandom
pub fn gaussian_random_array(b: &mut Builder) -> Box<dyn Op> {
    let (mut previous, mut y2) = (false, 0.0);
    func(b, &[F("Num", 100.0), OA("Array"), F("Deviation", 1.0), F("Random Seed", 0.0)], true, move |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0 | 2 | 3)) {
            return;
        }
        let sd = c.n(2);
        c.e.random_seed = c.n(3);
        let n = c.limit("GaussianRandomArray", c.n(0).floor(), MAX_ELEMENTS);
        let n = if n.is_nan() || n < 0.0 { 0 } else { n as usize };
        let mut arr = Vec::with_capacity(n);
        for _ in 0..n {
            let y1 = if previous {
                previous = false;
                y2
            } else {
                let (mut x1, mut x2, mut w);
                loop {
                    x1 = c.e.seeded_random() * 2.0 - 1.0;
                    x2 = c.e.seeded_random() * 2.0 - 1.0;
                    w = x1 * x1 + x2 * x2;
                    // (NaN: a seed that is none; JavaScript hangs here)
                    if w < 1.0 || w.is_nan() {
                        break;
                    }
                }
                w = (-2.0 * w.ln() / w).sqrt();
                y2 = x2 * w;
                previous = true;
                x1 * w
            };
            // sd || 1
            let s = if sd == 0.0 || sd.is_nan() { 1.0 } else { sd };
            arr.push(y1 * s);
        }
        c.setv(1, Value::None);
        c.set_arr(1, arr);
    })
}

pub fn register(r: &mut std::collections::HashMap<&'static str, crate::engine::Constructor>) {
    let list: &[(&'static str, crate::engine::Constructor)] = &[
        ("Ops.Trigger.TriggerLimiter", trigger_limiter),
        ("Ops.Boolean.MonoFlop", mono_flop),
        ("Ops.Cables.LoadingStatus_v2", loading_status_v2),
        ("Ops.Cables.UIMode", ui_mode),
        ("Ops.Cables.AssetPathURL", asset_path_url),
        ("Ops.Math.GaussianRandomArray", gaussian_random_array),
        ("Ops.Gl.TextureColorPick", texture_color_pick),
        ("Ops.Gl.ArrayToTexture_v2", array_to_texture_v2),
        ("Ops.Date.DateAndTime", date_and_time),
        ("Ops.Gl.ValidTexture", valid_texture),
        ("Ops.Boolean.BoolToNumber_v2", bool_to_number_v2),
        ("Ops.Boolean.BoolToString", bool_to_string),
        ("Ops.Boolean.BoolByTrigger", bool_by_trigger),
        ("Ops.Boolean.OrNumber", or_number),
        ("Ops.Math.Accumulator", accumulator),
        ("Ops.String.StringToNumber", string_to_number),
        ("Ops.String.Uppercase_v2", uppercase_v2),
        ("Ops.Array.ArrayLength", array_length),
        ("Ops.Array.ArrayUnique", array_unique),
        ("Ops.Array.ArrayPack", array_pack),
        ("Ops.Array.ArrayPack4", array_pack4),
        ("Ops.Array.SmoothArray", smooth_array),
        ("Ops.Trigger.TriggerCounterLoop", trigger_counter_loop),
        ("Ops.Trigger.TriggerOnChangeArray", trigger_on_change_array),
        ("Ops.String.RandomString_v2", random_string_v2),
        ("Ops.String.UUID", uuid_op),
        ("Ops.Array.ArrayRandomSelection", array_random_selection),
        ("Ops.Array.Array3RandomSelection", array3_random_selection),
        ("Ops.Array.Array3Iterator", array3_iterator),
        ("Ops.Array.RandomNumbersArray_v3", random_numbers_array_v3),
        ("Ops.Array.InterpolateArrays", interpolate_arrays),
        ("Ops.String.StringLength_v2", string_length_v2),
        ("Ops.Array.IteratorArray3", array3_iterator),
        ("Ops.Trigger.SetNumberOnTrigger", set_number_on_trigger),
        ("Ops.Boolean.ToggleBoolValue", toggle_bool_value),
        ("Ops.String.StringOld2New", string_old2new),
        ("Ops.Array.ArrayChangedTrigger", array_changed_trigger),
        ("Ops.String.Split_v2", split_v2),
        ("Ops.Array.ArrayLogic", array_logic),
        ("Ops.Sidebar.Slider", sidebar_slider_v1),
        ("Ops.Value.SwitchNumberOnTrigger", switch_number_on_trigger),
        ("Ops.Value.ValueChangedTrigger", value_changed_trigger),
        ("Ops.Boolean.TriggerBoolean", trigger_boolean),
        ("Ops.Array.Array1To3", array1_to3),
        ("Ops.Boolean.BoolToNumber", bool_to_number),
        ("Ops.Array.ArrayPack2", array_pack2),
        ("Ops.Array.ArrayLogicArray", array_logic_array),
        ("Ops.Sidebar.Toggle_v3", sidebar_toggle_v3),
        ("Ops.Ui.Routing.RouteTrigger", route_trigger),
        ("Ops.Ui.Routing.RouteArray", route_array),
        ("Ops.Trigger.SwitchTrigger", switch_trigger),
        ("Ops.Boolean.IfFalseThen_v2", if_false_then_v2),
        ("Ops.String.LeftPad_v2", left_pad_v2),
        ("Ops.String.GateString", gate_string),
        ("Ops.Array.Math.ArrayMathArray", array_math_array),
        ("Ops.Date.DateDifference", date_difference),
        ("Ops.Number.DelayedNumber", delayed_number),
        ("Ops.Gl.ForceCanvasSize", force_canvas_size),
        ("Ops.Ui.VizTrigger", ui_viz_trigger),
        ("Ops.Ui.VizGraph", ui_viz_graph),
        ("Ops.Array.Array1toX_v2", array1_to_x_v2),
        ("Ops.Math.DeltaSum", delta_sum),
        ("Ops.Math.PerlinNoise_v2", perlin_noise_math_v2),
    ];
    for (n, f) in list {
        r.insert(n, *f);
    }
}

// Ops.Gl.TextureColorPick ----------------------------------------------------------------------------

/// CGL.PixelReader reads into a PBO behind a fence; the callback (setting the outputs) runs once the
/// fence has passed, after the frame. Here: read at once, deliver before the next frame.
struct TextureColorPick {
    coords: PortId,
    x: PortId,
    y: PortId,
    tex: PortId,
    active: PortId,
    trigger: PortId,
    out: [PortId; 4],
    fb: u32,
    pending: Option<[f64; 4]>,
}

pub fn texture_color_pick(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("update");
    let coords = b.in_string("Coordinates", "Pixel");
    let x = b.in_float("X", 0.0);
    let y = b.in_float("Y", 0.0);
    let tex = b.in_texture("texture");
    let active = b.in_bool("Active", true);
    let trigger = b.out_trigger("trigger");
    let out = [b.out_number("Red"), b.out_number("Green"), b.out_number("Blue"), b.out_number("Alpha")];
    b.before_frame();
    Box::new(TextureColorPick { coords, x, y, tex, active, trigger, out, fb: 0, pending: None })
}

impl Op for TextureColorPick {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if !e.bool(self.active) {
            return;
        }
        let Some(t) = e.texture(self.tex) else { return };
        // a read whose fence has not passed yet blocks new reads
        if self.pending.is_none() {
            let (mut x, mut y) = (e.num(self.x), e.num(self.y));
            if e.get(self.coords).as_str() == "0-1" {
                x = (t.width as f64).min(t.width as f64 * x);
                y = (t.height as f64).min(t.height as f64 * y);
            }
            // ToInt32 (WebGL's GLint conversion)
            let (x, y) = (if x.is_finite() { x.trunc() as i32 } else { 0 }, if y.is_finite() { y.trunc() as i32 } else { 0 });
            let float = !matches!(t.format, crate::texture::PixelFormat::Rgba8);
            let mut px = [0.0f64; 4];
            if x >= 0 && y >= 0 && x < t.width && y < t.height {
                let g = &e.cgl.gl;
                unsafe {
                    if self.fb == 0 {
                        (g.GenFramebuffers)(1, &mut self.fb);
                    }
                    (g.BindFramebuffer)(crate::gl::FRAMEBUFFER, self.fb);
                    (g.FramebufferTexture2D)(crate::gl::FRAMEBUFFER, crate::gl::COLOR_ATTACHMENT0, crate::gl::TEXTURE_2D, t.tex, 0);
                    if float {
                        let mut f = [0f32; 4];
                        (g.ReadPixels)(x, y, 1, 1, crate::gl::RGBA, crate::gl::FLOAT, f.as_mut_ptr() as *mut _);
                        px = f.map(|v| v as f64);
                    } else {
                        let mut u = [0u8; 4];
                        (g.ReadPixels)(x, y, 1, 1, crate::gl::RGBA, crate::gl::UNSIGNED_BYTE, u.as_mut_ptr() as *mut _);
                        px = u.map(|v| v as f64 / 255.0);
                    }
                }
                e.cgl.rebind_framebuffer();
            }
            self.pending = Some(px);
        }
        e.trigger(self.trigger);
    }
    fn before_frame(&mut self, e: &mut Engine, _now: f64) {
        if let Some(px) = self.pending.take() {
            for k in 0..4 {
                e.set_num(self.out[k], px[k]);
            }
        }
    }
}

// Ops.Gl.ArrayToTexture_v2 ---------------------------------------------------------------------------

struct ArrayToTexture {
    arr: PortId,
    stride: PortId,
    size_type: PortId,
    width: PortId,
    height: PortId,
    fill_up: PortId,
    flip: PortId,
    pixel: PortId,
    filter: PortId,
    wrap: PortId,
    next: PortId,
    tex_out: PortId,
    out_w: PortId,
    out_h: PortId,
    needs_update: bool,
    /// the pixels buffer survives updates until the array or a setting changes (arrayResized)
    pixels: Vec<f64>,
    resized: bool,
}

pub fn array_to_texture_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Update");
    let arr = b.in_array("array");
    let stride = b.in_string("Source Structure", "RGBA");
    let size_type = b.in_string("Size", "Manual");
    let width = b.in_float("width", 32.0);
    let height = b.in_float("height", 32.0);
    let fill_up = b.in_bool("Fill Up", false);
    let flip = b.in_bool("Flip", false);
    let pixel = b.in_string("Pixel Format", "RGBA 32bit float");
    let filter = b.in_string("Filter", "nearest");
    let wrap = b.in_string("Wrap", "repeat");
    let next = b.out_trigger("Next");
    let tex_out = b.out_texture("Texture out");
    let out_w = b.out_number("Tex Width");
    let out_h = b.out_number("Tex Height");
    Box::new(ArrayToTexture { arr, stride, size_type, width, height, fill_up, flip, pixel, filter, wrap, next, tex_out, out_w, out_h, needs_update: true, pixels: vec![0.0; 8], resized: true })
}

impl Op for ArrayToTexture {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if [self.flip, self.stride, self.size_type, self.arr, self.filter, self.pixel, self.wrap, self.width, self.fill_up, self.height].contains(&p) {
            self.needs_update = true;
            self.resized = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        use crate::texture::{Filter, PixelFormat, Texture, Wrap};
        if !self.needs_update {
            return e.trigger(self.next);
        }
        let max = e.cgl.max_tex_size as f64;
        let mut w = e.limit("ArrayToTexture width", e.num(self.width), max);
        let mut h = e.limit("ArrayToTexture height", e.num(self.height), max);
        let stride = match e.get(self.stride).as_str().as_str() {
            "RGBA" => 4usize,
            "MONO" => 1,
            _ => 3,
        };
        let pf = e.get(self.pixel).as_str().to_string();
        let is_fp = pf.contains("float");
        let data = match e.get(self.arr) {
            Value::Arr(a) => Some(a.clone()),
            _ => None,
        };
        let Some(data) = data.filter(|_| w > 0.0 && h > 0.0) else {
            let empty = e.cgl.empty_texture();
            e.set_texture(self.tex_out, Some(empty));
            return;
        };
        let len = data.len() as f64;
        match e.get(self.size_type).as_str().as_str() {
            "Square" => {
                w = (len / stride as f64).sqrt().ceil();
                h = w;
            }
            "Row" => {
                w = len / stride as f64;
                h = 1.0;
            }
            "Column" => {
                h = len / stride as f64;
                w = 1.0;
            }
            _ => {}
        }
        let (wi, hi) = (w.max(0.0) as usize, h.max(0.0) as usize);
        if self.resized {
            self.pixels = vec![0.0; wi * hi * 4];
            self.resized = false;
        }
        let mut num = len / stride as f64;
        if e.bool(self.fill_up) {
            num = w * h;
        }
        // typed array stores: out of range writes are dropped, Uint8Array keeps v mod 256 (NaN -> 0)
        let store = |px: &mut Vec<f64>, i: usize, v: f64| {
            if i < px.len() {
                px[i] = if is_fp { v as f32 as f64 } else if v.is_finite() { (v.trunc() as i64).rem_euclid(256) as f64 } else { 0.0 };
            }
        };
        let mut i = 0usize;
        while (i as f64) < num {
            for j in 0..stride {
                let mut v = if data.is_empty() { f64::NAN } else { data[(i * stride + j) % data.len()] };
                if !is_fp {
                    v *= 255.0;
                }
                store(&mut self.pixels, i * 4 + j, v);
            }
            let one = if is_fp { 1.0 } else { 255.0 };
            if stride == 1 {
                let v = self.pixels.get(i * 4).copied().unwrap_or(f64::NAN);
                store(&mut self.pixels, i * 4 + 1, v);
                store(&mut self.pixels, i * 4 + 2, v);
                store(&mut self.pixels, i * 4 + 3, one);
            }
            if stride == 3 {
                store(&mut self.pixels, i * 4 + 3, one);
            }
            i += 1;
        }
        let mut px = self.pixels.clone();
        let flipped = e.bool(self.flip);
        if flipped {
            // reversed pixel order (a Float32Array from here on)
            let n = px.len();
            let mut f = vec![0.0; n];
            for k in (0..n.saturating_sub(3)).step_by(4) {
                f[n - k - 4..n - k].copy_from_slice(&px[k..k + 4]);
            }
            px = f;
            self.pixels = px.clone();
        }
        let filter = match e.get(self.filter).as_str().as_str() {
            "linear" => Filter::Linear,
            "mipmap" => Filter::Mipmap,
            _ => Filter::Nearest,
        };
        let wrap = match e.get(self.wrap).as_str().as_str() {
            "mirrored repeat" => Wrap::MirroredRepeat,
            "clamp to edge" => Wrap::ClampToEdge,
            _ => Wrap::Repeat,
        };
        let format = PixelFormat::from_str(&pf);
        // UNPACK_FLIP_Y: the first row of the data ends up at the top
        let row = wi * 4;
        let rows: Vec<f64> = if row == 0 { vec![] } else { px.chunks(row).rev().flatten().copied().collect() };
        let tex = if is_fp {
            let f: Vec<f32> = rows.iter().map(|v| *v as f32).collect();
            Texture::from_f32(&e.cgl.gl, wi as i32, hi as i32, filter, wrap, format, &f)
        } else if flipped {
            // a Float32Array for an UNSIGNED_BYTE texture: WebGL rejects the upload
            Texture::new(&e.cgl.gl, wi as i32, hi as i32, filter, wrap, format, None)
        } else {
            let u: Vec<u8> = rows.iter().map(|v| *v as u8).collect();
            Texture::new(&e.cgl.gl, wi as i32, hi as i32, filter, wrap, format, Some(&u))
        };
        e.set_num(self.out_w, w);
        e.set_num(self.out_h, h);
        e.set_texture(self.tex_out, Some(tex));
        e.trigger(self.next);
        self.needs_update = false;
    }
}

// Ops.Date.DateAndTime -------------------------------------------------------------------------------

#[repr(C)]
struct Tm {
    sec: i32,
    min: i32,
    hour: i32,
    mday: i32,
    mon: i32,
    year: i32,
    wday: i32,
    yday: i32,
    isdst: i32,
    gmtoff: std::ffi::c_long,
    zone: *const std::ffi::c_char,
}

extern "C" {
    fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
}

/// Date.now(): the wall clock when playing live, the protocol's virtual clock in renders
fn date_now(e: &Engine) -> f64 {
    if crate::audio::LIVE.load(std::sync::atomic::Ordering::Relaxed) {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0)
    } else {
        1_700_000_000_000.0 + e.now * 1000.0
    }
}

struct DateAndTime {
    out: [PortId; 7],
    rate: PortId,
    update_rate: f64,
    due: f64,
}

pub fn date_and_time(b: &mut Builder) -> Box<dyn Op> {
    let out = ["Year", "Month", "Day", "Hours", "Minutes", "Seconds", "Timestamp"].map(|n| b.out_number(n));
    let rate = b.in_float("Update Rate", 500.0);
    b.before_frame();
    let mut op = DateAndTime { out, rate, update_rate: 500.0, due: 0.0 };
    // setTimeout(update, 500), then update(), which starts a second chain with the same due times
    op.update(b.e);
    op.due = b.e.timeout_due(0.5);
    Box::new(op)
}

impl DateAndTime {
    fn update(&mut self, e: &mut Engine) {
        let ms = date_now(e);
        let secs = (ms / 1000.0).floor() as i64;
        let mut tm: Tm = unsafe { std::mem::zeroed() };
        unsafe { localtime_r(&secs, &mut tm) };
        let v = [tm.year as f64 + 1900.0, tm.mon as f64, tm.mday as f64, tm.hour as f64, tm.min as f64, tm.sec as f64];
        // set order: seconds, minutes, hours, day, month, year, then the timestamp
        for k in (0..6).rev() {
            e.set_num(self.out[k], v[k]);
        }
        e.set_num(self.out[6], ms);
    }
}

impl Op for DateAndTime {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        let r = e.num(self.rate);
        if p == self.rate && r != 0.0 && r >= 50.0 {
            self.update_rate = r;
        }
    }
    fn before_frame(&mut self, e: &mut Engine, now: f64) {
        while self.due <= now {
            let prev = e.timer_now.replace(self.due);
            self.update(e);
            self.due = e.timeout_due(self.update_rate / 1000.0);
            e.timer_now = prev;
        }
    }
}

// Ops.Gl.ValidTexture --------------------------------------------------------------------------------

struct ValidTexture {
    tex: PortId,
    which: PortId,
    out: PortId,
    valid: PortId,
    stripes: bool,
}

pub fn valid_texture(b: &mut Builder) -> Box<dyn Op> {
    let tex = b.in_texture("Texture");
    let which = b.in_string("Default", "Empty");
    let out = b.out_texture("Result");
    let valid = b.out_number("Is Valid");
    Box::new(ValidTexture { tex, which, out, valid, stripes: false })
}

impl ValidTexture {
    fn update(&mut self, e: &mut Engine) {
        let t = match e.texture(self.tex) {
            Some(t) => {
                e.set_num(self.valid, 1.0);
                t
            }
            None => {
                e.set_num(self.valid, 0.0);
                if self.stripes { e.temp_texture() } else { e.cgl.empty_texture() }
            }
        };
        e.set_texture(self.out, Some(t));
    }
}

impl Op for ValidTexture {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.which {
            self.stripes = e.get(self.which).as_str() != "Empty";
        }
        self.update(e);
    }
}

// small Boolean / String / Math / Array ops -----------------------------------------------------------

use super::arrays::js_number_to_string;

/// Ops.Boolean.BoolToNumber_v2
pub fn bool_to_number_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[B("Use Value 1", false), F("Value 0", 0.0), F("Value 1", 1.0), ON("Out Value", 0.0)], false, |c, ev| {
        if let Ev::Change(_) = ev {
            let v = if c.b(0) { c.v(2) } else { c.v(1) };
            c.setv(3, v);
        }
    })
}

/// Ops.Boolean.BoolToString
pub fn bool_to_string(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[B("Boolean", false), S("False", "false"), S("True", "true"), OS("String")], true, |c, ev| match ev {
        Ev::Init => c.setv(3, Value::Str("false".into())),
        Ev::Change(_) => {
            let v = if c.b(0) { c.v(2) } else { c.v(1) };
            c.setv(3, v);
        }
        _ => {}
    })
}

/// Ops.Boolean.BoolByTrigger
pub fn bool_by_trigger(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("True"), T("false"), ON("Result", 0.0)], false, |c, ev| match ev {
        Ev::Trigger(0) => c.setv(2, Value::Bool(true)),
        Ev::Trigger(1) => c.setv(2, Value::Bool(false)),
        _ => {}
    })
}

/// Ops.Boolean.OrNumber
pub fn or_number(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Number", 0.0), F("Or", 1.0), ON("Result", 0.0)], true, |c, ev| {
        if matches!(ev, Ev::Init | Ev::Change(_)) {
            let n = c.n(0);
            let v = if n == 0.0 || n.is_nan() { c.v(1) } else { c.v(0) };
            c.setv(2, v);
        }
    })
}

/// Ops.Math.Accumulator: adds "Add to number" * multiplier per 100 ms of performance.now()
pub fn accumulator(b: &mut Builder) -> Box<dyn Op> {
    let mut last = b.e.now * 1000.0;
    let mut current = 0.0;
    let mut first = true;
    let ports = [T("Trigger in"), F("Add to number", 0.0), F("Multiplier to add number", 1.0), F("Default Value", 1.0), T("Set Default Value"), ON("Current value", 0.0)];
    func(b, &ports, false, move |c, ev| match ev {
        Ev::Trigger(4) => {
            current = c.n(3);
            c.set(5, current);
            first = true;
        }
        Ev::Trigger(0) => {
            let now = c.e.now * 1000.0;
            if !first {
                let diff = (now - last) / 100.0;
                current += c.n(1) * diff * c.n(2);
                c.set(5, current);
            }
            last = now;
            first = false;
        }
        _ => {}
    })
}

/// Ops.String.StringToNumber
pub fn string_to_number(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("String", "0"), ON("Number", 0.0), ON("Not a number", 0.0)], false, |c, ev| {
        if ev == Ev::Change(0) {
            c.setv(2, Value::Bool(false));
            let v = c.v(0);
            let n = match &v {
                Value::Str(s) => super::vars::parse_float(s),
                Value::Num(n) => *n,
                _ => f64::NAN,
            };
            if n.is_nan() {
                c.setv(2, Value::Bool(true));
                c.set(1, 0.0);
                return;
            }
            c.set(1, n);
        }
    })
}

/// Ops.String.Uppercase_v2
pub fn uppercase_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("String", ""), B("Capitalize", false), OS("Result")], false, |c, ev| {
        if let Ev::Change(_) = ev {
            let v = c.v(0);
            let s = match &v {
                Value::Num(n) => js_number_to_string(*n),
                v => v.as_str(),
            };
            let truthy = match &v {
                Value::Str(s) => !s.is_empty(),
                Value::Num(n) => *n != 0.0 && !n.is_nan(),
                Value::Bool(b) => *b,
                Value::None => false,
                _ => true,
            };
            let r = if !truthy {
                String::new()
            } else if c.b(1) {
                let mut ch = s.chars();
                match ch.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + ch.as_str(),
                    None => String::new(),
                }
            } else {
                s.to_uppercase()
            };
            c.setv(2, Value::Str(r.into()));
        }
    })
}

/// Ops.Array.ArrayLength (-1 without an array)
pub fn array_length(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("array"), ON("length", 0.0)], false, |c, ev| {
        if ev == Ev::Change(0) {
            let l = match c.v(0) {
                Value::Arr(a) => a.len() as f64,
                Value::Obj(o) => o.downcast_ref::<StrArray>().map(|s| s.0.len() as f64).unwrap_or(-1.0),
                _ => -1.0,
            };
            c.set(1, l);
        }
    })
}

/// Ops.Array.ArrayUnique: first occurrences by String(value) (X) or joined pairs / triplets
pub fn array_unique(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("array"), S("Format", "X"), OA("arrayOut"), ON("Array Length Out", 0.0)], false, |c, ev| {
        if !matches!(ev, Ev::Change(0 | 1)) {
            return;
        }
        let Some(a) = c.arr(0) else {
            c.setv(2, Value::None);
            c.set(3, 0.0);
            return;
        };
        let stride = match c.s(1).as_str() {
            "XY" => 2,
            "XYZ" => 3,
            _ => 1,
        };
        let mut seen = std::collections::HashSet::new();
        let mut out = vec![];
        let n = a.len() / stride;
        for i in 0..n {
            let item = &a[i * stride..i * stride + stride];
            let key = item.iter().map(|v| js_number_to_string(*v)).collect::<Vec<_>>().join(",");
            if seen.insert(key) {
                out.extend_from_slice(item);
            }
        }
        let len = out.len();
        c.setv(2, Value::None);
        c.set_arr(2, out);
        c.set(3, len as f64);
    })
}

/// Ops.Array.ArrayPack: interleaves up to 8 arrays of equal length
pub fn array_pack(b: &mut Builder) -> Box<dyn Op> {
    let names = ["Array 0", "Array 1", "Array 2", "Array 3", "Array 4", "Array 5", "Array 6", "Array 7"];
    let out = b.out_array("Result");
    let ins: Vec<PortId> = names.iter().map(|n| b.in_array(n)).collect();
    Box::new(ArrayPack { ins, out })
}

struct ArrayPack {
    ins: Vec<PortId>,
    out: PortId,
}

impl Op for ArrayPack {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if !self.ins.contains(&p) {
            return;
        }
        let arrays: Vec<Rc<Vec<f64>>> = self.ins.iter().filter_map(|p| if let Value::Arr(a) = e.get(*p) { Some(a.clone()) } else { None }).collect();
        if arrays.is_empty() || arrays.iter().any(|a| a.len() != arrays[0].len()) {
            e.set(self.out, Value::None);
            return;
        }
        let mut r = Vec::with_capacity(arrays.len() * arrays[0].len());
        for j in 0..arrays[0].len() {
            for a in &arrays {
                r.push(a[j]);
            }
        }
        e.set(self.out, Value::Arr(Rc::new(r)));
    }
}

/// Ops.Array.ArrayPack4
struct ArrayPack4 {
    ins: [PortId; 4],
    trigger: PortId,
    out: PortId,
    len: PortId,
    needs_calc: bool,
}

pub fn array_pack4(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger in");
    let ins = ["Array 1", "Array 2", "Array 3", "Array 4"].map(|n| b.in_array(n));
    let trigger = b.out_trigger("Trigger out");
    let out = b.out_array("Array out");
    let len = b.out_number("Array length");
    Box::new(ArrayPack4 { ins, trigger, out, len, needs_calc: true })
}

impl Op for ArrayPack4 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if self.ins.contains(&p) {
            self.needs_calc = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let a: Vec<Option<Rc<Vec<f64>>>> = self.ins.iter().map(|p| if let Value::Arr(a) = e.get(*p) { Some(a.clone()) } else { None }).collect();
        if a.iter().all(|x| x.is_none()) {
            e.set(self.out, Value::None);
            return;
        }
        if self.needs_calc {
            let n = a.iter().flatten().next().map(|x| x.len()).unwrap();
            let empty = Rc::new(vec![0.0; n]);
            let a: Vec<Rc<Vec<f64>>> = a.into_iter().map(|x| x.unwrap_or_else(|| empty.clone())).collect();
            if a.iter().any(|x| x.len() != a[0].len()) {
                e.set_num(self.len, 0.0);
                return;
            }
            // arr.length = array1.length, then four entries per index (the array grows to 4x)
            let mut r = vec![0.0; a[0].len() * 4];
            for i in 0..a[0].len() {
                for k in 0..4 {
                    r[i * 4 + k] = a[k][i];
                }
            }
            let l = r.len();
            self.needs_calc = false;
            e.set(self.out, Value::Arr(Rc::new(r)));
            e.set_num(self.len, l as f64);
        }
        e.trigger(self.trigger);
    }
}

/// Ops.Array.SmoothArray: moves towards the input array by diff / factor per 17 ms (CABLES.now())
struct SmoothArray {
    arr: PortId,
    mode: PortId,
    inc: PortId,
    dec: PortId,
    next: PortId,
    out: PortId,
    goal: Vec<f64>,
    cur: Vec<f64>,
    last: f64,
    up: f64,
    down: f64,
}

pub fn smooth_array(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Execute");
    let arr = b.in_array("Array In");
    let mode = b.in_bool("Separate inc/dec", false);
    let inc = b.in_float("Inc factor", 4.0);
    let dec = b.in_float("Dec factor", 4.0);
    let next = b.out_trigger("Next");
    let out = b.out_array("Array Out");
    b.e.set(out, Value::Arr(Rc::new(vec![])));
    let mut op = SmoothArray { arr, mode, inc, dec, next, out, goal: vec![], cur: vec![], last: 0.0, up: 4.0, down: 4.0 };
    op.divisors(b.e);
    Box::new(op)
}

impl SmoothArray {
    fn divisors(&mut self, e: &Engine) {
        let fix = |d: f64| {
            let d = if d <= 0.0 || d.is_nan() { 0.0001 } else { d };
            if d <= 1.0 { 1.0 } else { d }
        };
        self.up = fix(e.num(self.inc));
        self.down = fix(if e.bool(self.mode) { e.num(self.dec) } else { e.num(self.inc) });
    }
    fn update(&mut self, e: &mut Engine) {
        let Value::Arr(arr) = e.get(self.arr).clone() else { return };
        let mut reset = false;
        if self.cur.len() != arr.len() {
            self.cur.resize(arr.len(), f64::NAN);
            reset = true;
        }
        let now = e.now * 1000.0;
        let mut tm = 1.0;
        if now - self.last > 500.0 || self.last == 0.0 {
            reset = true;
        } else {
            tm = (now - self.last) / 17.0;
        }
        self.last = now;
        if reset {
            self.cur.copy_from_slice(&arr);
        }
        for i in 0..arr.len() {
            let mut val = self.cur[i];
            let goal = self.goal.get(i).copied().unwrap_or(f64::NAN);
            let diff = goal - val;
            if diff >= 0.0 {
                val += diff / (self.down * tm);
            } else {
                val += diff / (self.up * tm);
            }
            if val > 0.0 && val < 0.000000001 {
                val = 0.0;
            }
            if val == 0.0 || val.is_nan() {
                val = 0.0;
            }
            self.cur[i] = val;
        }
        e.set(self.out, Value::Arr(Rc::new(self.cur.clone())));
        e.trigger(self.next);
    }
}

impl Op for SmoothArray {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.arr {
            if let Value::Arr(a) = e.get(self.arr) {
                if self.goal.len() < a.len() {
                    self.goal.resize(a.len(), 0.0);
                }
                for (i, v) in a.iter().enumerate() {
                    self.goal[i] = if *v == 0.0 || v.is_nan() { 0.0 } else { *v };
                }
            }
        } else if p == self.inc || p == self.dec {
            self.divisors(e);
        } else if p == self.mode {
            self.divisors(e);
            self.update(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e);
    }
}

/// Ops.Trigger.TriggerCounterLoop (kept as written, including the branch that does nothing)
pub fn trigger_counter_loop(b: &mut Builder) -> Box<dyn Op> {
    let mut n = f64::NAN;
    let mut init = true;
    func(b, &[T("trigger in"), T("reset"), OT("trigger out"), ON("current count", 0.0), F("Loop min", 0.0), F("Loop max", 4.0)], true, move |c, ev| {
        let (min_raw, lo, hi) = (c.n(4), c.n(4).floor(), c.n(5).floor());
        match ev {
            Ev::Init if init => {
                init = false;
                n = lo;
            }
            Ev::Trigger(0) => {
                if lo < hi {
                    if n < lo || n >= hi {
                        n = min_raw;
                    } else {
                        n += 1.0;
                    }
                } else if lo > hi {
                    if n < hi {
                        n = lo;
                    } else if n > lo {
                    } else if n <= hi {
                        n = lo;
                    } else {
                        n -= 1.0;
                    }
                }
                c.set(3, n);
                c.trig(2);
            }
            Ev::Trigger(1) => {
                n = if lo != hi { lo } else { 0.0 };
                c.set(3, n);
            }
            _ => {}
        }
    })
}

/// Ops.Trigger.TriggerOnChangeArray
pub fn trigger_on_change_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), OT("Changed"), OA("Result")], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.v(0);
            c.setv(2, v);
            c.trig(1);
        }
    })
}

/// Ops.String.RandomString_v2 (Math.random)
pub fn random_string_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("chars", "cables"), F("Length", 10.0), T("Generate"), OS("Result")], true, |c, ev| {
        if matches!(ev, Ev::Init | Ev::Trigger(2)) {
            // Array.from(str): code points
            let chars: Vec<char> = c.s(0).chars().collect();
            let mut s = String::new();
            if !chars.is_empty() {
                let num = (chars.len() - 1) as f64;
                let len = c.limit("RandomString", c.n(1).abs(), MAX_TEXT);
                let mut i = 0.0;
                while i < len {
                    let k = (c.e.random.next() * num).round() as usize;
                    s.push(chars[k]);
                    i += 1.0;
                }
            }
            c.setv(3, Value::Str(s.into()));
        }
    })
}

thread_local! {
    static UUID_STATE: std::cell::Cell<u32> = const { std::cell::Cell::new(7654321) };
}

/// CABLES.uuid(): random ids that do not draw from Math.random (as on the reference page)
fn uuid() -> String {
    UUID_STATE.with(|st| {
        let next = || {
            let v = st.get().wrapping_mul(1664525).wrapping_add(1013904223);
            st.set(v);
            v as f64 / 4294967296.0
        };
        "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx"
            .chars()
            .map(|ch| match ch {
                'x' => std::char::from_digit((next() * 16.0) as u32, 16).unwrap(),
                'y' => std::char::from_digit(((next() * 16.0) as u32 & 0x3) | 0x8, 16).unwrap(),
                c => c,
            })
            .collect()
    })
}

/// Ops.String.UUID
pub fn uuid_op(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Generate"), OS("Id")], true, |c, ev| {
        if matches!(ev, Ev::Init | Ev::Trigger(0)) {
            c.setv(1, Value::Str(uuid().into()));
        }
    })
}

/// CABLES.shuffleArray (Math.seededRandom, from the end)
fn shuffle(e: &mut Engine, a: &mut [f64]) {
    for i in (1..a.len()).rev() {
        let j = (e.seeded_random() * (i + 1) as f64).floor() as usize;
        a.swap(i, j);
    }
}

/// Ops.Array.ArrayRandomSelection (shuffles with the current seed, then sets the new one)
pub fn array_random_selection(b: &mut Builder) -> Box<dyn Op> {
    let mut arr: Vec<f64> = vec![];
    func(b, &[A("Array"), F("Elements", 10.0), F("Seed", 1.0), OA("Result"), ON("Array length", 0.0)], false, move |c, ev| {
        if !matches!(ev, Ev::Change(0..=2)) {
            return;
        }
        let num = c.n(1);
        let Some(old) = c.arr(0).filter(|_| !(num.floor() < 0.0)) else {
            c.setv(3, Value::None);
            c.set(4, 0.0);
            return;
        };
        let num = c.limit("ArrayRandomSelection", num, MAX_ELEMENTS);
        arr.resize(if num.is_nan() { 0 } else { num.floor() as usize }, f64::NAN);
        let n = arr.len().max(old.len());
        let mut nums: Vec<f64> = (0..n).map(|i| if old.is_empty() { f64::NAN } else { (i % old.len()) as f64 }).collect();
        shuffle(c.e, &mut nums);
        c.e.random_seed = c.n(2);
        let mut i = 0usize;
        while (i as f64) < num {
            let v = nums.get(i).filter(|x| !x.is_nan()).and_then(|x| old.get(*x as usize)).copied().unwrap_or(f64::NAN);
            if i < arr.len() { arr[i] = v } else { arr.push(v) }
            i += 1;
        }
        c.setv(3, Value::None);
        let l = arr.len();
        c.set_arr(3, arr.clone());
        c.set(4, l as f64);
    })
}

/// Ops.Array.Array3RandomSelection (sets the seed, then shuffles)
pub fn array3_random_selection(b: &mut Builder) -> Box<dyn Op> {
    let mut arr: Vec<f64> = vec![];
    func(b, &[A("Array"), F("Elements", 10.0), F("Seed", 1.0), OA("Result"), ON("Total points", 0.0), ON("Array length", 0.0)], false, move |c, ev| {
        if !matches!(ev, Ev::Change(0..=2)) {
            return;
        }
        let num = c.n(1);
        let Some(old) = c.arr(0).filter(|_| !(num.floor() < 0.0)) else {
            c.setv(3, Value::None);
            c.set(4, 0.0);
            c.set(5, 0.0);
            return;
        };
        let num = c.limit("Array3RandomSelection", num, MAX_ELEMENTS / 3.0);
        let len = (num * 3.0).floor();
        arr.resize(if len.is_nan() { 0 } else { len as usize }, f64::NAN);
        let points = old.len() as f64 / 3.0;
        let n = (arr.len() as f64 / 3.0).max(points);
        let mut nums = vec![];
        let mut i = 0.0;
        while i < n {
            nums.push(i % points);
            i += 1.0;
        }
        c.e.random_seed = c.n(2);
        shuffle(c.e, &mut nums);
        let mut i = 0usize;
        while (i as f64) < num {
            let idx = nums.get(i).copied().unwrap_or(f64::NAN) * 3.0;
            for k in 0..3 {
                let v = if idx.is_nan() || idx.fract() != 0.0 { f64::NAN } else { old.get(idx as usize + k).copied().unwrap_or(f64::NAN) };
                let at = i * 3 + k;
                if at < arr.len() { arr[at] = v } else { arr.resize(at, f64::NAN); arr.push(v) }
            }
            i += 1;
        }
        let l = arr.len();
        c.set_arr(3, arr.clone());
        c.set(4, l as f64 / 3.0);
        c.set(5, l as f64);
    })
}

/// Ops.Array.Array3Iterator
pub fn array3_iterator(b: &mut Builder) -> Box<dyn Op> {
    let mut vstep = 3.0;
    let ports = [T("Execute"), A("Array"), F("Step", 0.0), OT("Trigger"), ON("Index", 0.0), ON("Value 1", 0.0), ON("Value 2", 0.0), ON("Value 3", 0.0)];
    func(b, &ports, true, move |c, ev| match ev {
        Ev::Init | Ev::Change(2) => {
            let s = c.n(2);
            let s = if s == 0.0 || s.is_nan() { 1.0 } else { s };
            vstep = 3.0 * s.max(1.0);
        }
        Ev::Trigger(0) => {
            let ar = c.arr(1).unwrap_or_default();
            let mut i = 0.0;
            let mut count = 0.0;
            while i < ar.len() as f64 {
                // ar[i + k] with a fractional i is undefined
                let at = |k: f64| if (i + k).fract() == 0.0 { ar.get((i + k) as usize).copied().unwrap_or(f64::NAN) } else { f64::NAN };
                c.set(4, count);
                let (x, y, z) = (at(0.0), at(1.0), at(2.0));
                c.set(5, x);
                c.set(6, y);
                c.set(7, z);
                c.trig(3);
                count += 1.0;
                i += vstep;
            }
        }
        _ => {}
    })
}

/// Ops.Array.RandomNumbersArray_v3
pub fn random_numbers_array_v3(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("numValues", 10.0), F("Min", 0.0), F("Max", 1.0), F("random seed", 1.0), OA("values"), ON("Array length", 0.0), B("Integer", false)];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=3 | 6) | Ev::Link(4)) {
            return;
        }
        c.e.random_seed = c.n(3);
        let int = c.b(6);
        // Math.abs(parseInt(numValues || 0))
        let nv = c.n(0);
        let n = if nv.is_nan() || nv == 0.0 { 0 } else { nv.trunc().abs() as usize };
        let (lo, hi) = (c.n(1), c.n(2));
        if n == 0 {
            c.setv(4, Value::None);
            c.set(5, 0.0);
            return;
        }
        let arr: Vec<f64> = (0..n)
            .map(|_| {
                let r = c.e.seeded_random();
                if int { (r * ((hi - lo) + 1.0) + lo).floor() } else { r * (hi - lo) + lo }
            })
            .collect();
        c.setv(4, Value::None);
        c.set_arr(4, arr);
        c.set(5, n as f64);
    })
}

/// Ops.Array.InterpolateArrays
pub fn interpolate_arrays(b: &mut Builder) -> Box<dyn Op> {
    let mut needs = true;
    func(b, &[T("Exe"), A("Array 1"), A("Array 2"), F("perc", 0.0), OT("Next"), OA("Result")], false, move |c, ev| match ev {
        Ev::Change(1..=3) => needs = true,
        Ev::Link(1 | 2) => {
            if c.arr(1).is_none() || c.arr(2).is_none() {
                c.setv(5, Value::None);
            }
        }
        Ev::Trigger(0) => {
            let (Some(a1), Some(a2)) = (c.arr(1), c.arr(2)) else {
                c.setv(5, Value::None);
                return;
            };
            if a1.len() < a2.len() {
                c.setv(5, Value::None);
                return;
            }
            if needs {
                let p = c.n(3);
                let result: Vec<f64> = a1.iter().enumerate().map(|(i, v1)| (a2.get(i).copied().unwrap_or(f64::NAN) - v1) * p + v1).collect();
                needs = false;
                c.set_arr(5, result);
            }
            c.trig(4);
        }
        _ => {}
    })
}

/// Ops.String.StringLength_v2 (UTF-16 code units, like String.length)
pub fn string_length_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("String", ""), ON("Result", 0.0)], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.v(0);
            let l = match &v {
                Value::Str(s) => s.encode_utf16().count(),
                Value::Num(n) if *n != 0.0 && !n.is_nan() => js_number_to_string(*n).len(),
                Value::Bool(true) => 4,
                _ => 0,
            };
            c.set(1, l as f64);
        }
    })
}

/// Ops.Trigger.SetNumberOnTrigger (legacy; "Out Value" changeAlways)
pub fn set_number_on_trigger(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Set"), F("Number", 0.0), OT("Next"), ON("Out Value", 0.0)], true, |c, ev| match ev {
        Ev::Init => {
            let p = c.port(3);
            c.e.ports[p].change_always = true;
        }
        Ev::Trigger(0) => {
            let v = c.n(1);
            c.set(3, v);
            c.trig(2);
        }
        _ => {}
    })
}

/// Ops.Boolean.ToggleBoolValue (legacy; input changeAlways): out = !(in == 1)
pub fn toggle_bool_value(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[B("in bool", false), ON("out bool", 0.0)], true, |c, ev| match ev {
        Ev::Init => {
            let p = c.port(0);
            c.e.ports[p].change_always = true;
        }
        Ev::Change(0) => {
            let v = c.n(0) == 1.0;
            c.set_bool(1, !v);
        }
        _ => {}
    })
}

/// Ops.String.StringOld2New (legacy)
pub fn string_old2new(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("String", ""), OS("Result")], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.v(0);
            c.setv(1, v);
        }
    })
}

/// Ops.Array.ArrayChangedTrigger (legacy)
pub fn array_changed_trigger(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), OT("Changed Trigger"), OA("New Array")], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.v(0);
            c.setv(2, v);
            c.trig(1);
        }
    })
}

/// Ops.String.Split_v2 (legacy): an array of strings
pub fn split_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("Input String", "1,2,3"), S("Separator", ","), B("Split Lines", false), OA("Result")], true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=2)) {
            return;
        }
        let s = c.s(0);
        if s.is_empty() {
            return;
        }
        let sep = if c.b(2) { "\n".to_string() } else { c.s(1).to_string() };
        // "abc".split("") splits into UTF-16 units; chars are close enough here
        let parts: Vec<String> = if sep.is_empty() { s.chars().map(|ch| ch.to_string()).collect() } else { s.split(sep.as_str()).map(String::from).collect() };
        c.setv(3, Value::Obj(Rc::new(StrArray(parts))));
    })
}

/// Ops.Array.ArrayLogic
pub fn array_logic(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("array 0"), S("Comparison mode", ">"), F("Number for comparison", 0.5), F("value if true", 1.0), F("value if false", 0.0), OA("Array result"), ON("Array length", 0.0)];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=4)) {
            return;
        }
        let Some(a) = c.arr(0) else {
            c.setv(5, Value::None);
            c.set(6, 0.0);
            return;
        };
        let mode = c.s(1).to_string();
        let (cmp, t, f) = (c.n(2), c.n(3), c.n(4));
        let (op, pass) = match mode.strip_suffix("pass") {
            Some(m) => (m.to_string(), true),
            None => (mode.clone(), false),
        };
        let r: Vec<f64> = a
            .iter()
            .map(|&v| {
                let ok = match op.as_str() {
                    ">" => v > cmp,
                    "<" => v < cmp,
                    ">=" => v >= cmp,
                    "<=" => v <= cmp,
                    "==" => v == cmp,
                    "!=" => v != cmp,
                    // no matching mode: logicFunc stays undefined and the op throws; leave it empty
                    _ => return f64::NAN,
                };
                if ok { if pass { v } else { t } } else { f }
            })
            .collect();
        let l = r.len();
        c.set_arr(5, r);
        c.set(6, l as f64);
    })
}

/// Ops.Sidebar.Slider (v1): Result follows Input (clamped to Min..Max) and Default; on load it is Default.
/// No sidebar UI (no pointer input in renders).
pub fn sidebar_slider_v1(b: &mut Builder) -> Box<dyn Op> {
    let ports = [
        O("link"), S("Text", "Slider"), F("Min", 0.0), F("Max", 1.0), F("Step", 0.00001), B("Grey Out", false), B("Visible", true),
        F("Input", 0.5), T("Set Default"), T("Reset"), F("Default", 0.5), OO("childs"), ON("Result", 0.5),
    ];
    func(b, &ports, false, |c, ev| {
        match ev {
            Ev::Change(7) => {
                let (lo, hi) = (c.n(2), c.n(3));
                let mut v = c.n(7);
                if v > hi {
                    v = hi;
                } else if v < lo {
                    v = lo;
                }
                c.set(12, v);
            }
            Ev::Change(10) => {
                let d = c.n(10);
                c.set(12, d);
            }
            Ev::Loaded | Ev::Trigger(9) => {
                let d = c.n(10);
                c.set(12, d);
                c.set(7, d);
            }
            Ev::Trigger(8) => {
                // Set Default: the input becomes the default
                let (lo, hi) = (c.n(2), c.n(3));
                let v = c.n(7).clamp(lo.min(hi), hi.max(lo));
                c.set(12, v);
                c.set(10, v);
            }
            _ => {}
        }
    })
}

/// Ops.Value.SwitchNumberOnTrigger (legacy): "Trigger i" sets Value to "Value i"; Value starts as the
/// "Default Value" string
pub fn switch_number_on_trigger(b: &mut Builder) -> Box<dyn Op> {
    let ports = [
        ON("Value", 0.0), ON("Last Value", 0.0), OT("Triggered"),
        T("Trigger 0"), F("Value 0", 0.0), T("Trigger 1"), F("Value 1", 0.0), T("Trigger 2"), F("Value 2", 0.0), T("Trigger 3"), F("Value 3", 0.0),
        T("Trigger 4"), F("Value 4", 0.0), T("Trigger 5"), F("Value 5", 0.0), T("Trigger 6"), F("Value 6", 0.0), T("Trigger 7"), F("Value 7", 0.0),
        S("Default Value", ""),
    ];
    func(b, &ports, true, |c, ev| match ev {
        Ev::Init => {
            let d = c.v(19);
            c.setv(0, d.clone());
            c.setv(1, d);
        }
        Ev::Change(19) => {
            let (v, d) = (c.v(0), c.v(19));
            c.setv(1, v);
            c.setv(0, d);
        }
        Ev::Trigger(i) if (3..19).contains(&i) && (i - 3) % 2 == 0 => {
            let (v, n) = (c.v(0), c.v(i + 1));
            c.setv(1, v);
            c.setv(0, n);
            c.trig(2);
        }
        _ => {}
    })
}

/// Ops.Value.ValueChangedTrigger (legacy): on Execute, triggers once if Value changed since
pub fn value_changed_trigger(b: &mut Builder) -> Box<dyn Op> {
    let mut changed = false;
    func(b, &[F("Value", 0.0), T("Execute"), OT("trigger")], false, move |c, ev| match ev {
        Ev::Change(0) => changed = true,
        Ev::Trigger(1) if changed => {
            changed = false;
            c.trig(2);
        }
        _ => {}
    })
}

/// Ops.Boolean.TriggerBoolean (legacy)
pub fn trigger_boolean(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("True"), T("false"), ON("Result", 0.0)], false, |c, ev| match ev {
        Ev::Trigger(0) => c.setv(2, Value::Bool(true)),
        Ev::Trigger(1) => c.setv(2, Value::Bool(false)),
        _ => {}
    })
}

/// Ops.Array.Array1To3 (legacy): [i, v, 0] per value
pub fn array1_to3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array1x"), OA("Array3x"), ON("Total points", 0.0), ON("Array length", 0.0)], false, |c, ev| {
        if ev != Ev::Change(0) {
            return;
        }
        let Some(a) = c.arr(0) else {
            c.setv(1, Value::None);
            c.set(2, 0.0);
            c.set(3, 0.0);
            return;
        };
        let r: Vec<f64> = a.iter().enumerate().flat_map(|(i, v)| [i as f64, *v, 0.0]).collect();
        let l = r.len() as f64;
        c.setv(1, Value::None);
        c.set_arr(1, r);
        c.set(2, l / 3.0);
        c.set(3, l);
    })
}

/// Ops.Boolean.BoolToNumber
pub fn bool_to_number(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[B("bool", false), ON("number", 0.0)], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.b(0);
            c.set(1, if v { 1.0 } else { 0.0 });
        }
    })
}

/// Ops.Array.ArrayPack2
pub fn array_pack2(b: &mut Builder) -> Box<dyn Op> {
    let mut needs = true;
    let mut arr: Vec<f64> = vec![];
    func(b, &[T("Trigger in"), A("Array 1"), A("Array 2"), OT("Trigger out"), OA("Array out"), ON("Array length", 0.0)], false, move |c, ev| match ev {
        Ev::Change(1 | 2) => needs = true,
        Ev::Trigger(0) => {
            let (a1, a2) = (c.arr(1), c.arr(2));
            if a1.is_none() && a2.is_none() {
                c.setv(4, Value::None);
                return;
            }
            if needs {
                let n = a1.as_ref().or(a2.as_ref()).map_or(0, |a| a.len());
                let zeros = vec![0.0; n];
                let a1: Vec<f64> = a1.map_or_else(|| zeros.clone(), |a| a.to_vec());
                let a2: Vec<f64> = a2.map_or(zeros, |a| a.to_vec());
                if a1.len() != a2.len() {
                    return;
                }
                // arr.length = array1.length, then written up to 2 * length
                arr.resize(a1.len(), 0.0);
                for i in 0..a1.len() {
                    if i * 2 + 1 >= arr.len() {
                        arr.resize(i * 2 + 2, 0.0);
                    }
                    arr[i * 2] = a1[i];
                    arr[i * 2 + 1] = a2[i];
                }
                needs = false;
                let l = arr.len() as f64;
                c.set_arr(4, arr.clone());
                c.set(5, l);
            }
            c.trig(3);
        }
        _ => {}
    })
}

/// Ops.Array.ArrayLogicArray: element-wise comparison of two arrays
pub fn array_logic_array(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("array 0"), A("array 1"), F("value if true", 1.0), F("value if false", 0.0), S("Comparison mode", ">"), OA("Array result"), ON("Array length", 0.0)];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=4)) {
            return;
        }
        let (Some(a0), Some(a1)) = (c.arr(0), c.arr(1)) else {
            c.setv(5, Value::None);
            c.set(6, 0.0);
            return;
        };
        let mode = c.s(4).to_string();
        let (t, f) = (c.n(2), c.n(3));
        let (op, pass) = match mode.strip_suffix("pass") {
            Some(m) => (m.to_string(), true),
            None => (mode.clone(), false),
        };
        let r: Vec<f64> = a0
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let cmp = a1.get(i).copied().unwrap_or(f64::NAN);
                let ok = match op.as_str() {
                    ">" => v > cmp,
                    "<" => v < cmp,
                    ">=" => v >= cmp,
                    "<=" => v <= cmp,
                    "==" => v == cmp,
                    "!=" => v != cmp,
                    _ => return f64::NAN,
                };
                if ok { if pass { v } else { t } } else { f }
            })
            .collect();
        let l = r.len() as f64;
        c.setv(5, Value::None);
        c.set_arr(5, r);
        c.set(6, l);
    })
}

/// Ops.Sidebar.Toggle_v3: Value follows Input (Toggled fires on every change); no sidebar UI
pub fn sidebar_toggle_v3(b: &mut Builder) -> Box<dyn Op> {
    let ports = [O("link"), S("Text", "Toggle"), B("Input", true), T("Set Default"), B("Default", true), B("Grey Out", false), B("Visible", true), OO("childs"), ON("Value", 1.0), OT("Toggled")];
    func(b, &ports, false, |c, ev| match ev {
        Ev::Change(2) => {
            let v = c.b(2);
            c.set_bool(8, v);
            c.trig(9);
        }
        Ev::Trigger(3) => {
            let v = c.b(2);
            c.set_bool(4, v);
            c.set_bool(8, v);
            c.trig(9);
        }
        _ => {}
    })
}

/// Ops.Ui.Routing.RouteTrigger
pub fn route_trigger(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Trigger"), OT("Next")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            c.trig(1);
        }
    })
}

/// Ops.Ui.Routing.RouteArray
pub fn route_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array In"), OA("Array Out")], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.v(0);
            c.setv(1, v);
        }
    })
}

/// Ops.Trigger.SwitchTrigger: passes "Trigger in <Trigger Index>" through
pub fn switch_trigger(b: &mut Builder) -> Box<dyn Op> {
    let names: Vec<&'static str> = (0..16).map(|i| &*Box::leak(format!("Trigger in {}", i).into_boxed_str())).collect();
    // creation order: index, "Trigger out", then the 16 inputs
    let mut ports = vec![F("Trigger Index", 0.0), OT("Trigger out")];
    ports.extend(names.iter().map(|n| T(n)));
    func(b, &ports, false, |c, ev| {
        if let Ev::Trigger(i) = ev {
            // Math.min(Math.max(inIndex.get(), 0), 15) (inInt: an integer)
            let index = c.n(0).max(0.0).min(15.0);
            if (i - 2) as f64 == index {
                c.trig(1);
            }
        }
    })
}

/// Ops.Boolean.IfFalseThen_v2
pub fn if_false_then_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Exe"), B("Boolean", false), OT("then"), OT("else")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let v = c.b(1);
            c.trig(if v { 3 } else { 2 });
        }
    })
}

/// Ops.String.LeftPad_v2
pub fn left_pad_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("Value", "1"), S("Char", "0"), F("Num", 4.0), OS("String")], true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=2)) {
            return;
        }
        let s = c.s(0);
        let ch = c.s(1);
        let n = c.limit("LeftPad", c.n(2), MAX_TEXT / ch.len().max(1) as f64);
        let mut pad = String::new();
        let mut i = 0.0;
        while i < n {
            pad.push_str(&ch);
            i += 1.0;
        }
        // pad.substring(0, pad.length - str.length) + str (UTF-16 lengths; a negative end is 0)
        let pad16: Vec<u16> = pad.encode_utf16().collect();
        let end = (pad16.len() as i64 - s.encode_utf16().count() as i64).clamp(0, pad16.len() as i64) as usize;
        let out = String::from_utf16_lossy(&pad16[..end]) + &s;
        c.setv(3, Value::Str(out.into()));
    })
}

/// Ops.String.GateString
pub fn gate_string(b: &mut Builder) -> Box<dyn Op> {
    let ports = [S("String In", "hello"), B("Pass Through", false), S("When False", "keep last string"), S("Custom Value", ""), OS("String Out")];
    func(b, &ports, false, |c, ev| {
        if !matches!(ev, Ev::Change(0..=3)) {
            return;
        }
        if c.b(1) {
            let v = c.v(0);
            c.setv(4, Value::Str("".into()));
            c.setv(4, v);
        } else if c.s(2) == "custom" {
            let v = c.v(3);
            c.setv(4, v);
        }
    })
}

/// Ops.Array.Math.ArrayMathArray: element-wise array0 (op) array1, array0's length
pub fn array_math_array(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("array 0"), A("array 1"), S("Math function", "+"), OA("Array result"), ON("Array length", 0.0)];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=2)) {
            return;
        }
        let (Some(a0), Some(a1)) = (c.arr(0), c.arr(1)) else {
            c.setv(3, Value::None);
            c.set(4, 0.0);
            return;
        };
        let f = c.s(2);
        let r: Vec<f64> = a0
            .iter()
            .enumerate()
            .map(|(i, &a)| {
                let b = a1.get(i).copied().unwrap_or(f64::NAN); // undefined -> NaN
                match f.as_str() {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    "/" => a / b,
                    "%" => a % b,
                    "min" => if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) },
                    "max" => if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) },
                    _ => f64::NAN, // mathFunc stays the previous one in JS; only the listed values exist
                }
            })
            .collect();
        let l = r.len() as f64;
        c.set(4, l);
        c.set_arr(3, r);
    })
}

/// Days since 1970-01-01 -> (year, month 0-11, day 1-31), proleptic Gregorian (Howard Hinnant's civil_from_days)
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m - 1, d)
}

/// Ops.Date.DateDifference: the UTC fields of new Date(ts1 - ts2)
pub fn date_difference(b: &mut Builder) -> Box<dyn Op> {
    let ports = [
        F("Timestamp 1", 0.0), F("Timestamp 2", 0.0), B("Stop at 0", false),
        ON("Year", 0.0), ON("Month", 0.0), ON("Day", 0.0), ON("Hours", 0.0), ON("Minutes", 0.0), ON("Seconds", 0.0), ON("Milliseconds", 0.0), ON("Diff", 0.0),
    ];
    func(b, &ports, false, |c, ev| {
        if !matches!(ev, Ev::Change(0 | 1)) {
            return;
        }
        // TimeClip: NaN beyond +-8.64e15, else truncated
        let clip = |t: f64| if !t.is_finite() || t.abs() > 8.64e15 { f64::NAN } else { t.trunc() + 0.0 };
        let mut t = clip(c.n(0) - c.n(1));
        c.set(10, t);
        if c.b(2) && t < 0.0 {
            t = 0.0;
        }
        let f = if t.is_nan() {
            [f64::NAN; 7]
        } else {
            let ms = t as i64;
            let days = ms.div_euclid(86_400_000);
            let rem = ms.rem_euclid(86_400_000);
            let (y, m, d) = civil_from_days(days);
            [(rem % 1000) as f64, (rem / 1000 % 60) as f64, (rem / 60_000 % 60) as f64, (rem / 3_600_000) as f64, (d - 1) as f64, m as f64, (y - 1970) as f64]
        };
        // set order: ms, s, min, h, day, month, year
        for (k, port) in [9, 8, 7, 6, 5, 4, 3].into_iter().enumerate() {
            c.set(port, f[k]);
        }
    })
}

/// Ops.Number.DelayedNumber: a value change becomes visible `Delay` s later (free timer), through a CABLES.Anim
/// with absolute easing; Update outputs the anim's value now
pub fn delayed_number(b: &mut Builder) -> Box<dyn Op> {
    let mut keys: Vec<(f64, f64)> = vec![];
    // Anim.getValue with absolute easing
    fn get(keys: &[(f64, f64)], t: f64) -> f64 {
        let Some(last) = keys.last() else { return 0.0 };
        if t > last.0 {
            return last.1;
        }
        if t < keys[0].0 {
            return keys[0].1;
        }
        keys.iter().rev().find(|k| t >= k.0).map_or(keys[0].1, |k| k.1)
    }
    fn set(keys: &mut Vec<(f64, f64)>, t: f64, v: f64) {
        if keys.last().is_none_or(|l| t <= l.0) {
            if let Some(k) = keys.iter_mut().find(|k| k.0 == t) {
                k.1 = v;
                return;
            }
        }
        keys.push((t, v));
        keys.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    func(b, &[T("Update"), F("Value", 0.0), F("Delay", 0.5), ON("Result", 0.0), B("Clear on Change", false)], false, move |c, ev| match ev {
        Ev::Trigger(0) => {
            let v = get(&keys, c.e.free_timer());
            c.set(3, if v.is_nan() { 0.0 } else { v }); // || 0
        }
        Ev::Change(1) => {
            let t = c.e.free_timer();
            if c.b(4) {
                // anim.clear(t): keep the current value as the only key (time 0: no key)
                let v = if t != 0.0 { get(&keys, t) } else { 0.0 };
                keys.clear();
                if t != 0.0 {
                    set(&mut keys, t, v);
                }
            }
            let (d, v) = (c.n(2), c.n(1));
            set(&mut keys, t + d, v);
            let last_key = keys.iter().rposition(|k| k.0 < t).unwrap_or(0);
            if last_key > 2 {
                keys.drain(0..last_key);
            }
        }
        _ => {}
    })
}

/// Ops.Gl.ForceCanvasSize. The player renders at the output size (conformance: the reference's captured size, which
/// already is the forced one), so the op does not resize anything: it passes the trigger on and computes its
/// outputs like cables, with the output as the canvas' parent rect. Width/Height are set when the computed size
/// changes (cables: when it differs from the canvas, i.e. on the first trigger).
pub fn force_canvas_size(b: &mut Builder) -> Box<dyn Op> {
    let ports = [
        T("Trigger"), B("Active", true), S("Force", "Resolution"), B("Center In Parent", true), B("Scale to fit Parent", true),
        F("Set Width", 300.0), F("Set Height", 200.0), S("Aspect Ratio", "16:9"), F("Ratio", 0.0), S("Fill Parent", "Auto"),
        OT("Next"), ON("Width", 0.0), ON("Height", 0.0), ON("Margin Left", 0.0), ON("Margin Top", 0.0),
    ];
    fn preset(c: &mut Cx) {
        let r = match c.s(7).as_str() {
            "16:9" => 16.0 / 9.0,
            "4:3" => 4.0 / 3.0,
            "16:10" => 16.0 / 10.0,
            "21:9" => 21.0 / 9.0,
            "2:1" => 2.0,
            "1:1" => 1.0,
            "9:16" => 9.0 / 16.0,
            "1:2" => 0.5,
            "iPhoneXr Vert" => 9.0 / 19.5,
            _ => return,
        };
        c.set(8, r);
    }
    let mut last: Option<(f64, f64)> = None;
    func(b, &ports, false, move |c, ev| match ev {
        Ev::Change(2) => {
            if c.s(2) == "Aspect Ratio" {
                c.set(8, 100.0);
                preset(c);
            }
        }
        Ev::Change(7) => preset(c),
        Ev::Change(1 | 3 | 8) => {
            // removeStyles(): margins 0, size back to the parent's
            if ev != Ev::Change(1) || !c.b(1) {
                c.set(13, 0.0);
                c.set(14, 0.0);
            }
        }
        Ev::Trigger(0) => {
            if !c.b(1) {
                return c.trig(10);
            }
            let (pw, ph) = (c.e.cgl.width as f64, c.e.cgl.height as f64);
            let (mut w, mut h) = (c.n(5), c.n(6));
            let ratio = c.n(8);
            if c.s(2) != "Resolution" {
                match c.s(9).as_str() {
                    "Width" => {
                        w = pw;
                        h = w / ratio;
                    }
                    "Height" => {
                        h = ph;
                        w = h * ratio;
                    }
                    "Auto" => {
                        h = ph;
                        w = h * ratio;
                        if w > pw {
                            w = pw;
                            h = w / ratio;
                        }
                    }
                    "Both" => {
                        h = ph;
                        w = h * ratio;
                        if w < pw {
                            w = pw;
                            h = w / ratio;
                        }
                    }
                    _ => {}
                }
            }
            let (w, h) = (w.ceil(), h.ceil());
            if c.b(3) {
                c.set(13, (pw - w) / 2.0);
                c.set(14, (ph - h) / 2.0);
            } else {
                c.set(13, 0.0);
                c.set(14, 0.0);
            }
            if last != Some((w, h)) {
                last = Some((w, h));
                c.set(11, w);
                c.set(12, h);
            }
            c.trig(10);
        }
        _ => {}
    })
}

/// Ops.Ui.VizTrigger: counts triggers and passes them on (the count overlay is editor-only)
pub fn ui_viz_trigger(b: &mut Builder) -> Box<dyn Op> {
    let mut count = 0.0;
    func(b, &[T("Trigger"), T("Reset"), B("Count Overlay", true), ON("Count", 0.0), OT("Next")], false, move |c, ev| match ev {
        Ev::Trigger(0) => {
            count += 1.0;
            c.set(3, count);
            c.trig(4);
        }
        Ev::Trigger(1) => {
            count = 0.0;
            c.set(3, 0.0);
        }
        _ => {}
    })
}

/// Ops.Ui.VizGraph: draws its inputs in the editor only
pub fn ui_viz_graph(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("Number 1", 0.0), F("Number 2", 0.0), F("Number 3", 0.0), F("Number 4", 0.0), F("Number 5", 0.0), F("Number 6", 0.0), F("Number 7", 0.0), F("Number 8", 0.0), B("Fill Graph", true), T("Reset")];
    func(b, &ports, false, |_, _| {})
}

// Ops.Array.Array1toX_v2 -----------------------------------------------------------------------------

pub fn array1_to_x_v2(b: &mut Builder) -> Box<dyn Op> {
    let ports = [
        A("Array1x"), S("Format", "ABC"), S("A", "Input"), S("B", "0-1"), S("C", "0"), S("D", "0"),
        OA("Array3x"), ON("Total points", 0.0), ON("Array length", 0.0),
    ];
    // the op keeps one array and fills it in place: values of a longer earlier input stay where nothing overwrites
    let mut arr: Vec<f64> = vec![];
    func(b, &ports, false, move |c, ev| {
        if !matches!(ev, Ev::Change(_)) {
            return;
        }
        let Some(input) = c.arr(0) else {
            c.setv(6, Value::None);
            c.set(7, 0.0);
            c.set(8, 0.0);
            return;
        };
        let stride = c.s(1).encode_utf16().count().max(1);
        let num = input.len() * stride;
        arr.resize(num, f64::NAN);
        for (axis, port) in [2, 3, 4, 5].into_iter().enumerate() {
            if stride < 2 || (axis == 2 && stride < 3) || (axis == 3 && stride < 4) {
                continue;
            }
            let meth = c.s(port);
            let mut i = 0;
            while i < num {
                let k = i / stride;
                let v = match meth.as_str() {
                    "0" => 0.0,
                    "1" => 1.0,
                    "0-1" => i as f64 / num as f64,
                    "-1-1" => i as f64 / num as f64 * 2.0 - 1.0,
                    "Input" => input[k],
                    "index" => k as f64,
                    _ => {
                        i += stride;
                        continue;
                    }
                };
                arr[i + axis] = v;
                i += stride;
            }
        }
        c.set_arr(6, arr.clone());
        c.set(7, (num / stride) as f64);
        c.set(8, num as f64);
    })
}

// Ops.Math.DeltaSum ----------------------------------------------------------------------------------

struct DeltaSum {
    val: PortId,
    def: PortId,
    mul: PortId,
    reset: PortId,
    limit: PortId,
    min: PortId,
    max: PortId,
    rubber: PortId,
    out: PortId,
    value: f64,
    /// rubberband release timeout (300 ms)
    due: Option<f64>,
}

pub fn delta_sum(b: &mut Builder) -> Box<dyn Op> {
    let val = b.in_float("Delta Value", 0.0);
    b.change_always(val);
    let mut op = DeltaSum {
        val,
        def: b.in_float("Default Value", 0.0),
        mul: b.in_float("Multiply", 1.0),
        reset: b.in_trigger("Reset"),
        limit: b.in_bool("Limit", false),
        min: b.in_float("Min", 0.0),
        max: b.in_float("Max", 100.0),
        rubber: b.in_float("Rubberband", 0.0),
        out: b.out_number("Absolute Value"),
        value: 0.0,
        due: None,
    };
    b.before_frame();
    op.update(b.e);
    Box::new(op)
}

impl DeltaSum {
    fn update(&mut self, e: &mut Engine) {
        if e.bool(self.limit) {
            let rubber = e.num(self.rubber);
            let (minr, maxr) = (e.num(self.min) - rubber, e.num(self.max) + rubber);
            if self.value < minr {
                self.value = minr;
            }
            if self.value > maxr {
                self.value = maxr;
            }
            if rubber != 0.0 {
                self.due = Some(e.timeout_due(0.3));
            }
        }
        e.set_num(self.out, self.value);
    }
    fn reset(&mut self, e: &mut Engine) {
        let mut v = e.num(self.def);
        if v.is_nan() {
            v = 0.0;
        }
        if e.bool(self.limit) {
            v = e.num(self.min).max(v);
            v = e.num(self.max).min(v);
        }
        self.value = v;
        self.update(e);
    }
}

impl Op for DeltaSum {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.def {
            self.reset(e);
        } else if p == self.limit || p == self.min || p == self.max {
            self.update(e);
        } else if p == self.val {
            let mut v = super::vars::parse_float(&e.get(self.val).as_str());
            let rubber = e.num(self.rubber);
            if e.bool(self.limit) && rubber != 0.0 {
                let (min, max) = (e.num(self.min), e.num(self.max));
                let (minr, maxr) = (min - rubber, max + rubber);
                if self.value < min {
                    let aa = (self.value - minr).abs() / rubber;
                    v *= aa * aa;
                }
                if self.value > max {
                    let aa = (maxr - self.value).abs() / rubber;
                    v *= aa * aa;
                }
            }
            self.value += v * e.num(self.mul);
            self.update(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.reset {
            self.reset(e);
        }
    }
    fn before_frame(&mut self, e: &mut Engine, now: f64) {
        if let Some(due) = self.due.filter(|d| *d <= now) {
            self.due = None;
            let prev = e.timer_now.replace(due);
            let (min, max) = (e.num(self.min), e.num(self.max));
            if self.value < min {
                self.value = min;
            }
            if self.value > max {
                self.value = max;
            }
            e.set_num(self.out, self.value);
            e.timer_now = prev;
        }
    }
}

// Ops.Math.PerlinNoise_v2 ----------------------------------------------------------------------------
// p5.js' noise(): 4 octaves over a 4096 table. The table is filled from Math.seededRandom when Seed changes,
// else lazily from Math.random on the first noise() call. Integer parts go through JavaScript's int32 shifts.

pub fn perlin_noise_math_v2(b: &mut Builder) -> Box<dyn Op> {
    const YWRAPB: i32 = 4;
    const YWRAP: i32 = 1 << YWRAPB;
    const ZWRAPB: i32 = 8;
    const ZWRAP: i32 = 1 << ZWRAPB;
    const SIZE: i32 = 4095;
    let ports = [F("X", 0.0), F("Y", 0.0), F("Z", 0.0), F("Scale", 4.0), F("Seed", 1.0), ON("Result", 0.0)];
    let mut perlin: Option<Vec<f64>> = None;
    func(b, &ports, false, move |c, ev| match ev {
        Ev::Change(4) => {
            c.e.random_seed = c.n(4);
            perlin = Some((0..=SIZE).map(|_| c.e.seeded_random()).collect());
        }
        Ev::Change(0..=2) => {
            let s = c.n(3);
            let p = perlin.get_or_insert_with(|| (0..=SIZE).map(|_| c.e.random.next()).collect());
            let (x, y, z) = ((c.n(0) * s).abs(), (c.n(1) * s).abs(), (c.n(2) * s).abs());
            let (mut xi, mut yi, mut zi) = (x.floor(), y.floor(), z.floor());
            let (mut xf, mut yf, mut zf) = (x - xi, y - yi, z - zi);
            let sc = |i: f64| 0.5 * (1.0 - (i * std::f64::consts::PI).cos());
            let at = |of: f64, add: i32| p[(super::mathx::to_int32(of + add as f64) & SIZE) as usize];
            let (mut r, mut ampl) = (0.0, 0.5);
            for _ in 0..4 {
                let mut of = xi + (super::mathx::to_int32(yi).wrapping_shl(YWRAPB as u32)) as f64 + (super::mathx::to_int32(zi).wrapping_shl(ZWRAPB as u32)) as f64;
                let (rxf, ryf) = (sc(xf), sc(yf));
                let mut n1 = at(of, 0);
                n1 += rxf * (at(of, 1) - n1);
                let mut n2 = at(of, YWRAP);
                n2 += rxf * (at(of, YWRAP + 1) - n2);
                n1 += ryf * (n2 - n1);
                of += ZWRAP as f64;
                n2 = at(of, 0);
                n2 += rxf * (at(of, 1) - n2);
                let mut n3 = at(of, YWRAP);
                n3 += rxf * (at(of, YWRAP + 1) - n3);
                n2 += ryf * (n3 - n2);
                n1 += sc(zf) * (n2 - n1);
                r += n1 * ampl;
                ampl *= 0.5;
                xi = super::mathx::to_int32(xi).wrapping_shl(1) as f64;
                xf *= 2.0;
                yi = super::mathx::to_int32(yi).wrapping_shl(1) as f64;
                yf *= 2.0;
                zi = super::mathx::to_int32(zi).wrapping_shl(1) as f64;
                zf *= 2.0;
                if xf >= 1.0 {
                    xi += 1.0;
                    xf -= 1.0;
                }
                if yf >= 1.0 {
                    yi += 1.0;
                    yf -= 1.0;
                }
                if zf >= 1.0 {
                    zi += 1.0;
                    zf -= 1.0;
                }
            }
            c.set(5, r);
        }
        _ => {}
    })
}
