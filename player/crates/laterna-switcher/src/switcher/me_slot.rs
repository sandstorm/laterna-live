//! `MeSlot`: one ME as the command loop keeps it, its thread and what the loop knows of it.

use crate::clock::FrameRate;
use crate::me::MeHandle;
use laterna_show_mixing::MeAutomix;

/// One ME, in the show's order (their number does not change while the show runs).
pub(super) struct MeSlot {
    /// The ME's thread. `None` only between stopping it and starting it again with new settings (`Desk::rebuild`),
    /// and for good when that and going back both failed (the switcher then starts again).
    pub(super) me: Option<MeHandle>,
    /// Its frame rate now: its own, the show's, or its first window's display's (`OutputCommand::ShowRate`).
    pub(super) frame_rate: FrameRate,
    /// It has a frame rate of its own (show.json): the show's frame rate does not change it.
    pub(super) own_frame_rate: bool,
    /// Whether it runs itself: an operator of its own, which the ME does not know (automix.rs).
    pub(super) automix: MeAutomix,
}
