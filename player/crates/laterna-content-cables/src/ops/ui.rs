//! Ops.Ui.*: editor helpers (comments, areas, visualizers) and routing ops; nothing is drawn, inputs pass through.

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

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

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Ui.Area", ui_area);
    r.insert("Ops.Ui.Comment_v2", ui_comment_v2);
    r.insert("Ops.Ui.Routing.RouteArray", route_array);
    r.insert("Ops.Ui.Routing.RouteObject", ui_route_object);
    r.insert("Ops.Ui.Routing.RouteTrigger", route_trigger);
    r.insert("Ops.Ui.VizArrayTable_v2", ui_viz_array_table_v2);
    r.insert("Ops.Ui.VizBool", ui_viz_bool);
    r.insert("Ops.Ui.VizGraph", ui_viz_graph);
    r.insert("Ops.Ui.VizLogger", ui_viz_logger);
    r.insert("Ops.Ui.VizNumber", ui_viz_number);
    r.insert("Ops.Ui.VizNumberBar", ui_viz_number_bar);
    r.insert("Ops.Ui.VizTexture", ui_viz_texture);
    r.insert("Ops.Ui.VizTrigger", ui_viz_trigger);
}
