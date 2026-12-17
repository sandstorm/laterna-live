//! Trigger-flow ops: repeat, count, gate, once, edge detection, if/else.

use crate::engine::{Builder, Engine, Op, PortId};

// Ops.Trigger.Repeat_v2 --------------------------------------------------------------------------

struct RepeatV2 {
    num: PortId,
    dir: PortId,
    next: PortId,
    idx: PortId,
}

pub fn repeat_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Execute");
    Box::new(RepeatV2 {
        num: b.in_float("Repeats", 5.0),
        dir: b.in_string("Direction", "Forward"),
        next: b.out_trigger("Next"),
        idx: b.out_number("index"),
    })
}

impl Op for RepeatV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let max = e.num(self.num).floor();
        if e.get(self.dir).as_str() == "Forward" {
            let mut i = 0.0;
            while i < max {
                e.set_num(self.idx, i);
                e.trigger(self.next);
                i += 1.0;
            }
        } else {
            let mut i = max - 1.0;
            while i > -1.0 {
                e.set_num(self.idx, i);
                e.trigger(self.next);
                i -= 1.0;
            }
        }
    }
}

// Ops.Trigger.TriggerCounter ---------------------------------------------------------------------

struct TriggerCounter {
    exe: PortId,
    trigger: PortId,
    num: PortId,
    n: f64,
}

pub fn trigger_counter(b: &mut Builder) -> Box<dyn Op> {
    Box::new(TriggerCounter { exe: b.in_trigger("exe"), trigger: { b.in_trigger("reset"); b.out_trigger("trigger") }, num: b.out_number("timesTriggered"), n: 0.0 })
}

impl TriggerCounter {
    fn reset(&mut self, e: &mut Engine) {
        self.n = 0.0;
        e.set_num(self.num, 0.0);
    }
}

impl Op for TriggerCounter {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exe {
            self.n += 1.0;
            e.set_num(self.num, self.n);
            e.trigger(self.trigger);
        } else {
            self.reset(e);
        }
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        self.reset(e); // op.onLoaded = doReset
    }
}

// Ops.Trigger.GateTrigger ------------------------------------------------------------------------

struct GateTrigger {
    pass: PortId,
    out: PortId,
}

pub fn gate_trigger(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Execute");
    Box::new(GateTrigger { pass: b.in_bool("Pass Through", true), out: b.out_trigger("Trigger out") })
}

impl Op for GateTrigger {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.bool(self.pass) {
            e.trigger(self.out);
        }
    }
}

// Ops.Trigger.TriggerOnce ------------------------------------------------------------------------

struct TriggerOnce {
    exe: PortId,
    next: PortId,
    out: PortId,
    triggered: bool,
}

pub fn trigger_once(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("Exec");
    b.in_trigger("Reset");
    // outBoolNum: booleans are stored as 0/1
    Box::new(TriggerOnce { exe, next: b.out_trigger("Next"), out: b.out_number("Was Triggered"), triggered: false })
}

impl Op for TriggerOnce {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exe {
            if self.triggered {
                return;
            }
            self.triggered = true;
            e.trigger(self.next);
            e.set_num(self.out, 1.0);
        } else {
            self.triggered = false;
            e.set_num(self.out, 0.0);
        }
    }
}

// Ops.Boolean.TriggerChangedTrue / TriggerChangedFalse -------------------------------------------

struct TriggerChanged {
    val: PortId,
    next: PortId,
    old: bool,
    /// true: fire on false -> true, false: fire on true -> false
    rising: bool,
}

fn trigger_changed(b: &mut Builder, rising: bool) -> Box<dyn Op> {
    Box::new(TriggerChanged { val: b.in_bool("Value", false), next: b.out_trigger("Next"), old: false, rising })
}

pub fn trigger_changed_true(b: &mut Builder) -> Box<dyn Op> {
    trigger_changed(b, true)
}

pub fn trigger_changed_false(b: &mut Builder) -> Box<dyn Op> {
    trigger_changed(b, false)
}

impl Op for TriggerChanged {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let new = e.bool(self.val);
        // Both JS ops toggle oldVal on every change event that is not the edge they wait for.
        if self.rising {
            if !self.old && new {
                self.old = true;
                e.trigger(self.next);
            } else {
                self.old = false;
            }
        } else if self.old && !new {
            self.old = false;
            e.trigger(self.next);
        } else {
            self.old = true;
        }
    }
}

// Ops.Boolean.IfTrueThen_v2 ----------------------------------------------------------------------

struct IfTrueThenV2 {
    boolean: PortId,
    then: PortId,
    otherwise: PortId,
}

pub fn if_true_then_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    Box::new(IfTrueThenV2 { boolean: b.in_bool("boolean", false), then: b.out_trigger("then"), otherwise: b.out_trigger("else") })
}

impl Op for IfTrueThenV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.bool(self.boolean) {
            e.trigger(self.then);
        } else {
            e.trigger(self.otherwise);
        }
    }
}

// --- trig ---
use crate::engine::{OpId, Value};

// Ops.Trigger.TriggerSend ------------------------------------------------------------------------

struct TriggerSend {
    var_name: PortId,
    next: PortId,
}

pub fn trigger_send(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger");
    let next = b.out_trigger("Next");
    Box::new(TriggerSend { var_name: b.in_string("Named Trigger", ""), next })
}

impl Op for TriggerSend {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let name = e.get(self.var_name).as_str();
        e.named_trigger_ensure(&name);
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let name = e.get(self.var_name).as_str();
        if !e.fire_named_trigger(&name) {
            return; // "unknown trigger"
        }
        e.trigger(self.next);
    }
}

// Ops.Trigger.TriggerReceive ---------------------------------------------------------------------

struct TriggerReceive {
    op: OpId,
    next: PortId,
    var_name: PortId,
    old_name: Option<String>,
}

pub fn trigger_receive(b: &mut Builder) -> Box<dyn Op> {
    let next = b.out_trigger("Triggered");
    Box::new(TriggerReceive { op: b.op, next, var_name: b.in_string("Named Trigger", ""), old_name: None })
}

impl Op for TriggerReceive {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        // `if (oldName)`: an empty name is falsy
        if let Some(old) = self.old_name.take().filter(|s| !s.is_empty()) {
            e.named_trigger_remove(&old, self.op);
        }
        let name = e.get(self.var_name).as_str();
        e.named_trigger_add(&name, self.op);
        self.old_name = Some(name);
    }
    fn called(&mut self, e: &mut Engine, _args: &Value) {
        e.trigger(self.next);
    }
}

// Ops.Trigger.TriggerButton / Ops.Trigger.TriggerExtender ----------------------------------------

struct PassTrigger {
    next: PortId,
}

pub fn trigger_button(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger");
    Box::new(PassTrigger { next: b.out_trigger("Next") })
}

pub fn trigger_extender(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Execute");
    Box::new(PassTrigger { next: b.out_trigger("Next") })
}

impl Op for PassTrigger {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        e.trigger(self.next);
    }
}

// Ops.Trigger.TriggerString / Ops.Trigger.TriggerNumber ------------------------------------------

/// On trigger: copy `input` to the changeAlways output, then trigger next.
struct TriggerValue {
    input: PortId,
    next: PortId,
    out: PortId,
}

pub fn trigger_string(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger");
    let input = b.in_string("String", "");
    let next = b.out_trigger("Next");
    let out = b.out_string("Result");
    b.change_always(out);
    Box::new(TriggerValue { input, next, out })
}

pub fn trigger_number(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Set");
    let input = b.in_float("Number", 0.0);
    let next = b.out_trigger("Next");
    let out = b.out_number("Out Value");
    b.change_always(out);
    Box::new(TriggerValue { input, next, out })
}

impl Op for TriggerValue {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.get(self.input).clone();
        e.set(self.out, v);
        e.trigger(self.next);
    }
}

// Ops.Trigger.IfEqualsThen (legacy) --------------------------------------------------------------

struct IfEqualsThen {
    a: PortId,
    b: PortId,
    then: PortId,
    otherwise: PortId,
}

pub fn if_equals_then(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    Box::new(IfEqualsThen { a: b.in_float("Value 1", 0.0), b: b.in_float("Value 2", 0.0), then: b.out_trigger("then"), otherwise: b.out_trigger("else") })
}

impl Op for IfEqualsThen {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // loose ==: two strings compare textually, otherwise numerically
        let (a, b) = (e.get(self.a), e.get(self.b));
        let eq = match (a, b) {
            (Value::Str(x), Value::Str(y)) => x == y,
            _ => a.num() == b.num(),
        };
        let out = if eq { self.then } else { self.otherwise };
        e.trigger(out);
    }
}

// Ops.Trigger.TriggerOnChangeString / Ops.Value.TriggerOnChangeNumber (legacy) -------------------

/// inval.onChange: copy to the output, then trigger.
struct TriggerOnChange {
    input: PortId,
    next: PortId,
    out: PortId,
}

pub fn trigger_on_change_string(b: &mut Builder) -> Box<dyn Op> {
    let input = b.in_string("String", "");
    Box::new(TriggerOnChange { input, next: b.out_trigger("Changed"), out: b.out_string("Result") })
}

pub fn trigger_on_change_number(b: &mut Builder) -> Box<dyn Op> {
    let input = b.in_float("Value", 0.0);
    Box::new(TriggerOnChange { input, next: b.out_trigger("Next"), out: b.out_number("Number") })
}

impl Op for TriggerOnChange {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.get(self.input).clone();
        e.set(self.out, v);
        e.trigger(self.next);
    }
}

// Ops.Trigger.DelayedTrigger ---------------------------------------------------------------------

struct DelayedTrigger {
    exe: PortId,
    delay: PortId,
    next: PortId,
    delaying: PortId,
    /// due time of the pending setTimeout (lastTimeout)
    due: Option<f64>,
}

pub fn delayed_trigger(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("exe");
    let delay = b.in_float("delay", 1.0);
    b.in_trigger("Cancel");
    let next = b.out_trigger("next");
    let delaying = b.out_number("Delaying"); // outBoolNum
    b.before_frame();
    Box::new(DelayedTrigger { exe, delay, next, delaying, due: None })
}

impl Op for DelayedTrigger {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exe {
            e.set_num(self.delaying, 1.0);
            self.due = Some(e.timeout_due(e.num(self.delay)));
        } else {
            self.due = None;
            e.set_num(self.delaying, 0.0);
        }
    }
    fn before_frame(&mut self, e: &mut Engine, now: f64) {
        if let Some(due) = self.due.filter(|d| *d <= now) {
            self.due = None;
            let prev = e.timer_now.replace(due);
            e.set_num(self.delaying, 0.0);
            e.trigger(self.next);
            e.timer_now = prev;
        }
    }
}

// Editor-only ops: Ops.Ui.Area, Ops.Ui.Comment_v2, Ops.Ui.VizNumber, Ops.Ui.VizTexture -----------

struct UiOnly;
impl Op for UiOnly {}

pub fn ui_area(b: &mut Builder) -> Box<dyn Op> {
    b.in_string("Title", "");
    b.in_trigger("Delete");
    Box::new(UiOnly)
}

pub fn ui_comment_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_string("title", "New comment");
    b.in_string("text", "");
    Box::new(UiOnly)
}

/// Ops.Ui.VizNumber: outNum.set(inNum.get()) on change (the constructor's update() sets 0 = default)
struct VizNumber {
    input: PortId,
    out: PortId,
}

pub fn ui_viz_number(b: &mut Builder) -> Box<dyn Op> {
    Box::new(VizNumber { input: b.in_float("Number", 0.0), out: b.out_number("Result") })
}

impl Op for VizNumber {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.get(self.input).clone();
        e.set(self.out, v);
    }
}

/// Ops.Ui.VizTexture: passes the input texture through (outTex.setRef); the visualisation is editor-only
struct VizTexture {
    input: PortId,
    out: PortId,
}

pub fn ui_viz_texture(b: &mut Builder) -> Box<dyn Op> {
    let input = b.in_texture("Texture In");
    b.in_bool("Show Info", false);
    b.in_string("Visualize outside 0-1", "Anim");
    b.in_string("Alpha", "A");
    b.in_string("Background", "Dark");
    b.in_bool("Convert RGBE", false);
    b.in_string("Channels", "RGB");
    b.in_string("Type", "Automatic");
    b.in_bool("Show Color", false);
    b.in_float("X", 0.5);
    b.in_float("Y", 0.5);
    b.in_float("Mip Level", 0.0);
    let out = b.out_texture("Texture Out");
    b.out_string("Info");
    Box::new(VizTexture { input, out })
}

impl Op for VizTexture {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.input {
            let t = e.texture(self.input);
            e.set_texture(self.out, t);
        }
    }
}

/// Ops.Ui.Routing.RouteObject: a reroute dot, passes the object (often a texture) through
pub fn ui_route_object(b: &mut Builder) -> Box<dyn Op> {
    Box::new(VizNumber { input: b.in_object("Array In"), out: b.out_object("Array Out") })
}

/// Ops.Ui.VizLogger: an editor-only log view, no outputs
struct VizLogger;

pub fn ui_viz_logger(b: &mut Builder) -> Box<dyn Op> {
    b.in_string("String", "");
    b.in_float("Number", 0.0);
    b.in_object("Object");
    b.in_trigger("Clear");
    Box::new(VizLogger)
}

impl Op for VizLogger {}

/// Ops.Ui.VizGraph: up to 8 numbers plotted over time in the editor; no outputs, nothing to do here
struct VizGraph;

pub fn ui_viz_graph(b: &mut Builder) -> Box<dyn Op> {
    for i in 1..=8 {
        b.in_float(&format!("Number {}", i), 0.0);
    }
    b.in_bool("Fill Graph", true);
    b.in_trigger("Reset");
    Box::new(VizGraph)
}

impl Op for VizGraph {}

// Ops.Ui.VizNumberBar / VizBool / VizArrayTable_v2: pass the input through; the drawing is editor-only

struct VizPass {
    input: PortId,
    out: PortId,
    /// outBoolNum: booleans as 0/1
    bool_num: bool,
}

impl Op for VizPass {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p != self.input {
            return;
        }
        let v = e.get(self.input).clone();
        let v = if self.bool_num { crate::engine::Value::Num(if v.truthy() { 1.0 } else { 0.0 }) } else { v };
        e.set(self.out, v);
    }
}

pub fn ui_viz_number_bar(b: &mut Builder) -> Box<dyn Op> {
    Box::new(VizPass { input: b.in_float("Number", 0.0), out: b.out_number("Passthrough"), bool_num: false })
}

pub fn ui_viz_bool(b: &mut Builder) -> Box<dyn Op> {
    Box::new(VizPass { input: b.in_bool("Boolean", false), out: b.out_number("Bool"), bool_num: true })
}

pub fn ui_viz_array_table_v2(b: &mut Builder) -> Box<dyn Op> {
    let input = b.in_array("Array");
    b.in_float("Stride", 0.0);
    b.in_float("Scroll", 0.0);
    Box::new(VizPass { input, out: b.out_array("Passthrough Array"), bool_num: false })
}

// Ops.Trigger.TriggerIfIncreased -----------------------------------------------------------------

struct TriggerIfIncreased {
    value: PortId,
    trigger: PortId,
    last: f64,
}

pub fn trigger_if_increased(b: &mut Builder) -> Box<dyn Op> {
    Box::new(TriggerIfIncreased { value: b.in_float("Value", 0.0), trigger: b.out_trigger("Trigger"), last: -f64::MAX })
}

impl Op for TriggerIfIncreased {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.num(self.value);
        if v > self.last {
            e.trigger(self.trigger);
        }
        self.last = v;
    }
}

// Ops.Html.Utils.PlayButton: no audio context and no HTML here. The reference clicks the button
// once the patch has loaded, so it counts as clicked from the first frame on.

struct PlayButton {
    exec: PortId,
    reset: PortId,
    next: PortId,
    not_clicked: PortId,
    state: PortId,
    clicked: PortId,
    clicked_trigger: PortId,
    was_clicked: bool,
    pending_click: bool,
}

pub fn play_button(b: &mut Builder) -> Box<dyn Op> {
    let exec = b.in_trigger("Trigger");
    b.in_bool("Only if Audio Suspended", false);
    let reset = b.in_trigger("Reset");
    b.in_string("Style Outer", "");
    b.in_string("Style Inner", "");
    b.in_bool("Active", true);
    let next = b.out_trigger("Next");
    let not_clicked = b.out_trigger("Not Clicked");
    let state = b.out_string("Audiocontext State");
    b.e.set(state, crate::engine::Value::Str("suspended".into()));
    b.out_object("Element");
    let clicked = b.out_number("Clicked");
    let clicked_trigger = b.out_trigger("Clicked Trigger");
    b.before_frame();
    Box::new(PlayButton { exec, reset, next, not_clicked, state, clicked, clicked_trigger, was_clicked: false, pending_click: true })
}

impl Op for PlayButton {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exec {
            e.trigger(if self.was_clicked { self.next } else { self.not_clicked });
        } else if p == self.reset {
            // the button comes back; nobody clicks it again
            self.was_clicked = false;
            e.set(self.clicked, crate::engine::Value::Num(0.0));
        }
    }
    fn before_frame(&mut self, e: &mut Engine, _now: f64) {
        if !self.pending_click {
            return;
        }
        self.pending_click = false;
        self.was_clicked = true;
        e.set(self.state, crate::engine::Value::Str("running".into()));
        e.set(self.clicked, crate::engine::Value::Num(1.0));
        e.trigger(self.clicked_trigger);
    }
}

// Ops.Trigger.TriggerIfDecreased -----------------------------------------------------------------

struct TriggerIfDecreased {
    value: PortId,
    trigger: PortId,
    last: f64,
}

pub fn trigger_if_decreased(b: &mut Builder) -> Box<dyn Op> {
    Box::new(TriggerIfDecreased { value: b.in_float("Value", 0.0), trigger: b.out_trigger("Trigger"), last: -f64::MAX })
}

impl Op for TriggerIfDecreased {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.num(self.value);
        if v < self.last {
            e.trigger(self.trigger);
        }
        self.last = v;
    }
}

// Ops.Trigger.RouteTrigger -----------------------------------------------------------------------

struct RouteTrigger {
    exe: PortId,
    switch: PortId,
    next: PortId,
    value_out: PortId,
    outs: Vec<PortId>,
    default: PortId,
    highest: PortId,
}

pub fn route_trigger(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("Execute");
    let switch = b.in_float("Switch Value", 0.0);
    let next = b.out_trigger("Next Trigger");
    let value_out = b.out_number("Switched Value");
    let outs = (0..24).map(|j| b.out_trigger(&format!("Trigger {j}"))).collect();
    let default = b.out_trigger("Default Trigger");
    let highest = b.out_number("Highest Index");
    Box::new(RouteTrigger { exe, switch, next, value_out, outs, default, highest })
}

impl RouteTrigger {
    /// countLinks: the highest linked trigger output
    fn count_links(&self, e: &mut Engine) {
        let n = self.outs.iter().enumerate().filter(|(_, p)| e.is_linked(**p)).map(|(i, _)| i).last().unwrap_or(0);
        e.set_num(self.highest, n as f64);
    }
}

impl Op for RouteTrigger {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p != self.exe {
            return;
        }
        let index = (e.num(self.switch) + 0.5).floor(); // Math.round
        if index >= 0.0 && index < self.outs.len() as f64 {
            e.set_num(self.value_out, index);
            e.trigger(self.outs[index as usize]);
        } else {
            e.set_num(self.value_out, -1.0);
            e.trigger(self.default);
        }
        e.trigger(self.next);
    }
    fn link_changed(&mut self, e: &mut Engine, _port: PortId) {
        self.count_links(e);
    }
}

// Ops.Json.SwitchObject --------------------------------------------------------------------------

struct SwitchObject {
    index: PortId,
    out: PortId,
    ports: Vec<PortId>,
}

pub fn switch_object(b: &mut Builder) -> Box<dyn Op> {
    let index = b.in_float("Object Index", 0.0);
    let out = b.out_object("object out");
    let ports = (0..8).map(|i| b.in_object(&format!("object port {i}"))).collect();
    Box::new(SwitchObject { index, out, ports })
}

impl SwitchObject {
    fn index_changed(&self, e: &mut Engine) {
        let i = e.num(self.index).floor().max(0.0).min(7.0) as usize;
        let v = e.get(self.ports[i]).clone();
        e.set(self.out, v);
    }
}

impl Op for SwitchObject {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.index {
            self.index_changed(e);
        } else if let Some(i) = self.ports.iter().position(|q| *q == p) {
            // `this.inputNum != inIndex.get()`
            if i as f64 == e.num(self.index) {
                let v = e.get(p).clone();
                e.set(self.out, v);
            }
        }
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        self.index_changed(e);
    }
}

// Ops.Html.WindowHasFocus: the reference page has focus and a visible tab

pub fn window_has_focus(b: &mut Builder) -> Box<dyn Op> {
    let focus = b.out_number("has focus");
    b.e.set_num(focus, 1.0);
    let visible = b.out_number("Tab Visible");
    b.e.set_num(visible, 1.0);
    Box::new(NoOp)
}

struct NoOp;
impl Op for NoOp {}
