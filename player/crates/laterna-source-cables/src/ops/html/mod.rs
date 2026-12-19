//! Ops.Html.*: fullscreen, scroll position, window focus, font files, play button. The native player has no
//! DOM: these ops produce what the JavaScript ops produce in a page nobody interacts with.

mod font_file;
mod fullscreen_mode;
mod no_logic;
mod out_ports;
mod play_button;
mod scroll_position;
mod window_has_focus;

pub(crate) use no_logic::NoLogic;
pub(crate) use out_ports::{out_bool_num, out_string};

use crate::ops::Registry;
use font_file::{font_file, font_file_v2};
use fullscreen_mode::fullscreen_mode;
use play_button::play_button;
use scroll_position::scroll_position;
use window_has_focus::window_has_focus;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Html.FontFile_v2", font_file_v2);
    r.insert("Ops.Html.FontFile", font_file);
    r.insert("Ops.Html.FullscreenMode", fullscreen_mode);
    r.insert("Ops.Html.ScrollPosition", scroll_position);
    r.insert("Ops.Html.Utils.PlayButton", play_button);
    r.insert("Ops.Html.WindowHasFocus", window_has_focus);
}
