//! Keys in the windows: commands for the active ME, the keys' cursor over the scenes, and what
//! only the window side does (quit, a screenshot of the multiview, the editor in a browser).
//!   Tab: next ME   ↑/↓ select   Enter or 1-9: cue to PVW   Ctrl+1-9: straight to PGM (a hot cut; PVW stays)
//!   Space: AUTO   C: CUT   B: FTB   +/-: rate   E: the selected patch in the editor   D: automix   S: rescan
//!   O: output window   F: fullscreen   T: on top   P: screenshot   Q twice: quit

use std::time::Instant;

use winit::keyboard::{Key, NamedKey};

use laterna_core::api::command::{Command, MeCommand, MeId, OutputCommand, SceneId, ShowCommand, WindowCommand};
use laterna_core::show::automix::Automix;
use laterna_core::show::settings::AlwaysOnTop;

use super::Shell;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum KeyAction {
    /// for the active ME
    Me(MeCommand),
    /// the n-th scene (0..) to PVW, straight to PGM
    CueNth(usize),
    ProgramNth(usize),
    /// the scene under the cursor to PVW, the cursor up or down
    Cue,
    Up,
    Down,
    NextMe,
    Rescan,
    /// O / F: the output window of this ME (the one whose window the key was pressed in), else the active one's:
    /// opened or hidden, fullscreen
    OutputWindow(Option<usize>),
    Fullscreen(Option<usize>),
    /// B: fade to black, or back
    FadeToBlack,
    /// D: automix on (every 16 beats, AUTO), or off
    Automix,
    AlwaysOnTop,
    /// the scene under the cursor in the editor
    Edit,
    /// P: a screenshot of the multiview into --screenshot-dir <dir>
    Screenshot,
    Quit,
}

impl Shell {
    /// A key pressed in a window.
    pub(super) fn key(&mut self, k: KeyAction) {
        let Some(handle) = self.switcher.clone() else { return };
        let s = handle.snapshot();
        let n = s.mes.len();
        if n == 0 {
            return;
        }
        if k != KeyAction::Quit {
            self.keys.quit_armed = None;
        }
        let me = s.active_me.index().min(n - 1);
        self.keys.cursor.resize(n, None);
        let at = self.keys.cursor[me].as_ref().and_then(|id| s.scenes.iter().position(|e| e.id == *id)).unwrap_or(0);
        // the n-th scene for the active ME (there is none: nothing happens); the cursor goes there
        let mut on_nth = |i: usize, c: &dyn Fn(SceneId) -> MeCommand| {
            let e = s.scenes.get(i)?;
            self.keys.cursor[me] = Some(e.id.clone());
            Some(Command::Me(MeId(me), c(SceneId(e.id.clone()))))
        };
        let c = match k {
            KeyAction::Me(c) => Some(Command::Me(MeId(me), c)),
            KeyAction::CueNth(i) => on_nth(i, &MeCommand::Cue),
            KeyAction::ProgramNth(i) => on_nth(i, &MeCommand::Program),
            KeyAction::Cue => on_nth(at, &MeCommand::Cue),
            KeyAction::Up | KeyAction::Down => {
                let len = s.scenes.len().max(1);
                let i = if k == KeyAction::Up { (at + len - 1) % len } else { (at + 1) % len };
                self.keys.cursor[me] = s.scenes.get(i).map(|e| e.id.clone());
                None
            }
            KeyAction::NextMe => Some(Command::Show(ShowCommand::ActiveMe(MeId((me + 1) % n)))),
            KeyAction::Rescan => Some(Command::Show(ShowCommand::Rescan)),
            KeyAction::OutputWindow(at) => {
                let i = at.unwrap_or(me);
                let open = s.mes.get(i).and_then(|m| m.window).is_some_and(|w| w.open);
                Some(Command::Outputs(OutputCommand::Window(MeId(i), WindowCommand::Show { open: !open, display: None })))
            }
            KeyAction::Fullscreen(at) => Some(Command::Outputs(OutputCommand::Window(MeId(at.unwrap_or(me)), WindowCommand::Fullscreen))),
            KeyAction::FadeToBlack => Some(Command::Me(MeId(me), MeCommand::FadeToBlack(!s.mes[me].view.fade_to_black.on))),
            KeyAction::Automix => Some(Command::Me(MeId(me), MeCommand::Automix(s.mes[me].view.automix.is_none().then(Automix::default)))),
            KeyAction::AlwaysOnTop => Some(Command::Outputs(OutputCommand::SetAlwaysOnTop(AlwaysOnTop(!s.always_on_top.0)))),
            KeyAction::Edit => {
                self.edit(s.scenes.get(at).map(|e| e.id.as_str()));
                None
            }
            KeyAction::Screenshot => {
                self.keys.screenshot = true;
                None
            }
            KeyAction::Quit => {
                if self.keys.quit_armed.is_some_and(|t| t.elapsed().as_secs_f64() < 2.0) {
                    self.quitting.quit = true;
                } else {
                    self.keys.quit_armed = Some(Instant::now());
                    log::info!("press Q again to quit");
                }
                None
            }
        };
        if let Some(c) = c {
            handle.send(c);
        }
    }

    /// Opens the editor for scene `id` in the browser on this machine.
    fn edit(&self, id: Option<&str>) {
        let Some((base, pin)) = &self.local_web else { return log::info!("editor: the web page is off") };
        let Some(id) = id else { return };
        let url = format!("{}/edit/{}?pin={}", base, id.replace(' ', "%20"), pin);
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        match std::process::Command::new(opener).arg(&url).spawn() {
            Ok(_) => log::info!("editor: {}", url),
            Err(e) => log::warn!("{} {}: {}", opener, url, e),
        }
    }
}

/// `ctrl`: Ctrl (or Cmd) held, Ctrl+digit is the PGM row
pub(super) fn window_key(k: &Key, ctrl: bool) -> Option<KeyAction> {
    Some(match k.as_ref() {
        Key::Named(NamedKey::ArrowUp) => KeyAction::Up,
        Key::Named(NamedKey::ArrowDown) => KeyAction::Down,
        Key::Named(NamedKey::Enter) => KeyAction::Cue,
        Key::Named(NamedKey::Space) => KeyAction::Me(MeCommand::Auto),
        Key::Named(NamedKey::Tab) => KeyAction::NextMe,
        Key::Character(c) => {
            let c = c.chars().next()?;
            return match (ctrl, c) {
                (true, d @ '1'..='9') => Some(KeyAction::ProgramNth(d as usize - '1' as usize)),
                (true, _) => None,
                (false, c) => char_key(c),
            };
        }
        _ => return None,
    })
}

pub(super) fn char_key(c: char) -> Option<KeyAction> {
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
        't' => Some(KeyAction::AlwaysOnTop),
        'q' => Some(KeyAction::Quit),
        'e' => Some(KeyAction::Edit),
        'k' => Some(KeyAction::Up),
        'j' => Some(KeyAction::Down),
        d @ '1'..='9' => Some(KeyAction::CueNth(d as usize - '1' as usize)),
        _ => None,
    }
}
