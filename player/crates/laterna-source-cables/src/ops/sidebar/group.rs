//! Ops.Sidebar.Group

use crate::engine::{Builder, Engine, Op, PortId, Value};
use super::sidebar_parent::{is_sidebar_parent, sidebar_ref};

struct Group {
    link: PortId,
    next: PortId,
    children: PortId,
}

pub fn group(b: &mut Builder) -> Box<dyn Op> {
    let link = b.in_object("link");
    b.in_string("Text", "Group");
    b.in_bool("Show Title", true);
    b.in_bool("Default Minimized", false);
    b.in_bool("Visible", true);
    Box::new(Group { link, next: b.out_object("next"), children: b.out_object("childs") })
}

impl Op for Group {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.link {
            e.set(self.children, Value::None);
            let parent = e.get(self.link).clone();
            if is_sidebar_parent(&parent) {
                e.set(self.children, sidebar_ref());
                e.set(self.next, parent);
            }
        }
    }
}
