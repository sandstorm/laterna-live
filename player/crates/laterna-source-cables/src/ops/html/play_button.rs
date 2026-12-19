//! Ops.Html.Utils.PlayButton: no audio context and no HTML here. The reference clicks the button
//! once the patch has loaded, so it counts as clicked from the first frame on.

use crate::engine::{Builder, Engine, Op, PortId};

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
