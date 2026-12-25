//! The keys in the windows and what each one means (`KeyAction`; `Keyboard` carries them out).
//!   Tab: next ME   ↑/↓ select   Enter: cue to PVW
//!   Space: AUTO   C: CUT   B: FTB   +/-: rate   E: the selected patch in the editor   D: automix   S: rescan
//!   O: the ME's first window   F: full screen (both in setup mode only)   P: screenshot   Q twice: quit

use winit::keyboard::{Key, NamedKey};

use laterna_show_mixing::MeCommand;
use laterna_core::show::routing::output_window::WindowId;

/// What a key means.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum KeyAction {
    /// for the active ME
    Me(MeCommand),
    /// the scene under the cursor to PVW, the cursor up or down
    Cue,
    Up,
    Down,
    NextMe,
    Rescan,
    /// O / F: the first window of the ME whose window this is (the one the key was pressed in), else of the active one:
    /// opened or closed, full screen or not
    OutputWindow(Option<WindowId>),
    Fullscreen(Option<WindowId>),
    /// B: fade to black, or back
    FadeToBlack,
    /// D: automix on (every 16 beats, AUTO), or off
    Automix,
    /// the scene under the cursor in the editor
    Edit,
    /// P: a screenshot of the multiview into --screenshots <dir>
    Screenshot,
    Quit,
}

/// `ctrl`: Ctrl (or Cmd) held: its combinations are the system's, not the show's.
pub(super) fn window_key(k: &Key, ctrl: bool) -> Option<KeyAction> {
    Some(match k.as_ref() {
        Key::Named(NamedKey::ArrowUp) => KeyAction::Up,
        Key::Named(NamedKey::ArrowDown) => KeyAction::Down,
        Key::Named(NamedKey::Enter) => KeyAction::Cue,
        Key::Named(NamedKey::Space) => KeyAction::Me(MeCommand::Auto),
        Key::Named(NamedKey::Tab) => KeyAction::NextMe,
        Key::Character(c) => {
            return if ctrl { None } else { char_key(c.chars().next()?) };
        }
        _ => return None,
    })
}

fn char_key(c: char) -> Option<KeyAction> {
    let me = |c| Some(KeyAction::Me(c));
    match c.to_ascii_lowercase() {
        ' ' => me(MeCommand::Auto),
        'c' => me(MeCommand::Cut),
        'b' => Some(KeyAction::FadeToBlack),
        '+' | '=' => me(MeCommand::RateUp),
        '-' | '_' => me(MeCommand::RateDown),
        'd' => Some(KeyAction::Automix),
        's' => Some(KeyAction::Rescan),
        'f' => Some(KeyAction::Fullscreen(None)),
        'o' => Some(KeyAction::OutputWindow(None)),
        'p' => Some(KeyAction::Screenshot),
        'q' => Some(KeyAction::Quit),
        'e' => Some(KeyAction::Edit),
        'k' => Some(KeyAction::Up),
        'j' => Some(KeyAction::Down),
        _ => None,
    }
}
