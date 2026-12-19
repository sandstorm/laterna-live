use crate::engine::{Builder, Op};
use super::sidebar_item::SidebarItem;

pub fn sidebar_style(b: &mut Builder) -> Box<dyn Op> {
    let link = b.in_object("link");
    b.in_float("Width", 220.0);
    b.in_float("Round Corners", 10.0);
    b.in_string("Special Color", "#07f78c");
    Box::new(SidebarItem { link, siblings: b.out_object("childs") })
}
