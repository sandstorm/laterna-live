//! Ops.Sidebar.*: the HTML sidebar. Without a DOM the elements are not drawn; their ports carry the values
//! the JavaScript ops set on load.

mod button;
mod group;
mod set_ports;
mod sidebar;
mod sidebar_item;
mod sidebar_parent;
mod sidebar_slider;
mod sidebar_style;
mod sidebar_switch;
mod sidebar_text;
mod sidebar_toggle;
mod slider;
mod toggle;

use crate::ops::Registry;
use button::button_v2;
use group::group;
use sidebar::sidebar;
use sidebar_slider::sidebar_slider_v1;
use sidebar_style::sidebar_style;
use sidebar_switch::sidebar_switch;
use sidebar_text::sidebar_text_v3;
use sidebar_toggle::sidebar_toggle_v3;
use slider::slider_v3;
use toggle::toggle_v4;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Sidebar.Button_v2", button_v2);
    r.insert("Ops.Sidebar.Group", group);
    r.insert("Ops.Sidebar.Sidebar", sidebar);
    r.insert("Ops.Sidebar.SideBarStyle", sidebar_style);
    r.insert("Ops.Sidebar.SideBarSwitch", sidebar_switch);
    r.insert("Ops.Sidebar.SidebarText_v3", sidebar_text_v3);
    r.insert("Ops.Sidebar.Slider_v3", slider_v3);
    r.insert("Ops.Sidebar.Slider", sidebar_slider_v1);
    r.insert("Ops.Sidebar.Toggle_v3", sidebar_toggle_v3);
    r.insert("Ops.Sidebar.Toggle_v4", toggle_v4);
}
