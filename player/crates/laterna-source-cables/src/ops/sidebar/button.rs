use crate::engine::{Builder, Op};
use super::sidebar_item::SidebarItem;

pub fn button_v2(b: &mut Builder) -> Box<dyn Op> {
    let link = b.in_object("link");
    b.in_string("Text", "Button");
    let siblings = b.out_object("childs");
    b.out_trigger("Pressed Trigger"); // fires on clicks only
    b.in_bool("Grey Out", false);
    b.in_bool("Visible", true);
    Box::new(SidebarItem { link, siblings })
}
