//! Ops.Sidebar.Sidebar

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::html::out_bool_num;
use super::set_ports::set_bool_num;
use super::sidebar_parent::sidebar_ref;

struct Sidebar {
    visible: PortId,
    default_minimized: PortId,
    is_open: PortId,
    /// sidebarEl has the class sidebar--closed
    closed: bool,
}

pub fn sidebar(b: &mut Builder) -> Box<dyn Op> {
    let visible = b.in_bool("Visible", true);
    b.in_float("Opacity", 1.0);
    let default_minimized = b.in_bool("Default Minimized", false);
    b.in_float("Minimized Opacity", 0.5);
    b.in_bool("Show undo button", false);
    b.in_bool("Show Minimize", false);
    b.in_string("Title", "");
    b.in_bool("Side", false);
    b.in_bool("Default CSS", true);
    let children = b.out_object("childs");
    let is_open = out_bool_num(b, "Opfened", false);
    b.e.set(children, sidebar_ref());
    let mut op = Sidebar { visible, default_minimized, is_open, closed: false };
    op.on_default_minimized(b.e);
    Box::new(op)
}

impl Sidebar {
    fn on_default_minimized(&mut self, e: &mut Engine) {
        self.closed = e.bool(self.default_minimized);
        if e.bool(self.visible) {
            set_bool_num(e, self.is_open, !self.closed);
        }
    }
}

impl Op for Sidebar {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.default_minimized {
            self.on_default_minimized(e);
        } else if p == self.visible {
            if e.bool(self.visible) {
                if !self.closed {
                    set_bool_num(e, self.is_open, true);
                }
            } else {
                set_bool_num(e, self.is_open, false);
            }
        }
    }
}
