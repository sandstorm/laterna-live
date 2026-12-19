use crate::engine::{Builder, Op};
use super::sidebar_item::SidebarItem;

pub fn sidebar_text_v3(b: &mut Builder) -> Box<dyn Op> {
    let link = b.in_object("link");
    b.in_string("Text", "Value");
    b.in_string("Id", "");
    let siblings = b.out_object("childs");
    b.in_bool("Visible", true);
    Box::new(SidebarItem { link, siblings })
}
