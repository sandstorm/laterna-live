//! Ops.Html.*: fullscreen, scroll position, window focus, font files, play button. The native player has no
//! DOM: these ops produce what the JavaScript ops produce in a page nobody interacts with.

use crate::engine::{Builder, Engine, Kind, Op, PortId, Value};
use crate::ops::Registry;

// Ops.Html.FontFile / FontFile_v2 --------------------------------------------------------------------

/// Adds a font file to document.fonts under a family name. The browser loads it asynchronously
/// and reports "Loaded" when done; here the file is read right away and the outputs follow at the
/// next frame.
struct FontFile {
    v2: bool,
    op: crate::engine::OpId,
    file: PortId,
    family: PortId,
    active: Option<PortId>,
    out_loaded: PortId,
    loaded_trigger: PortId,
    /// family of the FontFace currently in document.fonts
    registered: Option<String>,
    /// a load finished (success?): reported at the next frame
    pending: Option<bool>,
}

pub fn font_file(b: &mut Builder) -> Box<dyn Op> {
    let file = b.in_string("file", "");
    let family = b.in_string("family", "");
    let out_loaded = b.out_number("Loaded");
    let loaded_trigger = b.out_trigger("Loaded Trigger");
    Box::new(FontFile { v2: false, op: b.op, file, family, active: None, out_loaded, loaded_trigger, registered: None, pending: None })
}

pub fn font_file_v2(b: &mut Builder) -> Box<dyn Op> {
    let file = b.in_string("file", "");
    let family = b.in_string("family", "");
    let active = b.in_bool("Active", true);
    let out_loaded = b.out_number("Loaded");
    let loaded_trigger = b.out_trigger("Loaded Trigger");
    Box::new(FontFile { v2: true, op: b.op, file, family, active: Some(active), out_loaded, loaded_trigger, registered: None, pending: None })
}

impl FontFile {
    /// addStyle()
    fn add_style(&mut self, e: &mut Engine) {
        if self.v2 {
            if let Some(old) = self.registered.take() {
                e.cgl.fonts.unregister(&old);
            }
            if !self.active.map(|p| e.bool(p)).unwrap_or(true) {
                return;
            }
        }
        let (file, family) = (e.get(self.file).as_str(), e.get(self.family).as_str());
        if file.is_empty() || family.is_empty() {
            return;
        }
        let res = match crate::ops::gl::textures::texture::resolve_asset(e, &file) {
            Some(path) => e.cgl.fonts.register(&family, &path),
            None => Err(format!("file not found: {}", file)),
        };
        match res {
            Ok(()) => {
                self.registered = Some(family);
                self.pending = Some(true);
            }
            Err(err) => {
                e.log.push(format!("FontFile: {}", err));
                self.pending = Some(false);
            }
        }
        e.add_next_frame_once(self.op);
    }
}

impl Op for FontFile {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.file {
            e.set_num(self.out_loaded, 0.0);
        }
        self.add_style(e);
    }

    fn frame_once(&mut self, e: &mut Engine) {
        match self.pending.take() {
            Some(true) => {
                e.set_num(self.out_loaded, 1.0);
                e.trigger(self.loaded_trigger);
            }
            // FontFile_v2 also reports Loaded after a failed load
            Some(false) if self.v2 => e.set_num(self.out_loaded, 1.0),
            _ => {}
        }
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

/// op.outString(name): a string out port, initially ""
pub(crate) fn out_string(b: &mut Builder, name: &str) -> PortId {
    let p = b.out_number(name);
    b.e.ports[p].kind = Kind::String;
    b.e.ports[p].value = Value::Str("".into());
    p
}

/// op.outBoolNum(name, v): booleans stored as 0/1
pub(crate) fn out_bool_num(b: &mut Builder, name: &str, v: bool) -> PortId {
    let p = b.out_number(name);
    b.e.ports[p].value = Value::Num(v as i32 as f64);
    p
}

// Ops.Devices.Mouse.MouseButtons -------------------------------------------------------------------

pub(crate) struct NoLogic;

impl Op for NoLogic {}

// Ops.Html.FullscreenMode --------------------------------------------------------------------------

pub fn fullscreen_mode(b: &mut Builder) -> Box<dyn Op> {
    // Requests need a user gesture in the browser; without one the state stays "not fullscreen".
    b.in_trigger("Request Fullscreen");
    b.in_trigger("Exit Fullscreen");
    b.in_string("Element", "Canvas");
    out_bool_num(b, "Is Fullscreen", false);
    out_bool_num(b, "Supported", true); // document.fullscreenEnabled
    Box::new(NoLogic)
}

// Ops.Html.ScrollPosition --------------------------------------------------------------------------

pub fn scroll_position(b: &mut Builder) -> Box<dyn Op> {
    // the canvas page does not scroll: pageXOffset / pageYOffset are 0
    b.out_number("left");
    b.out_number("top");
    Box::new(NoLogic)
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Html.FontFile_v2", font_file_v2);
    r.insert("Ops.Html.FontFile", font_file);
    r.insert("Ops.Html.FullscreenMode", fullscreen_mode);
    r.insert("Ops.Html.ScrollPosition", scroll_position);
    r.insert("Ops.Html.Utils.PlayButton", play_button);
    r.insert("Ops.Html.WindowHasFocus", window_has_focus);
}
