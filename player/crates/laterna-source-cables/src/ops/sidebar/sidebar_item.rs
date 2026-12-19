//! Ops.Sidebar.Button_v2 / SidebarText_v3 / SideBarStyle

use crate::engine::{Engine, Op, PortId};
use super::sidebar_parent::pass_sidebar_parent;

/// Sidebar items whose only port logic is handing the parent on to their "childs".
pub(super) struct SidebarItem {
    pub(super) link: PortId,
    pub(super) siblings: PortId,
}

impl Op for SidebarItem {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.link {
            pass_sidebar_parent(e, self.link, self.siblings);
        }
    }
}
