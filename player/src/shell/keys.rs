//! Keys in the windows and `--demo` scripts: commands for the active ME, the keys' cursor over the scenes, and what
//! only the window side does (quit, capture the multiview, the editor in a browser).
//!   Tab: next ME   ↑/↓ select   Enter or 1-9: cue to PVW   Ctrl+1-9: straight to PGM (a hot cut; PVW stays)
//!   Space: AUTO   C: CUT   B: FTB   +/-: rate   E: the selected patch in the editor   D: automix   S: rescan
//!   O: output window   F: fullscreen   T: on top   P: snap   Q twice: quit
//!
//! `--demo "<script>"` presses keys at fixed times, once: "0.5:2 1:space 2.2:snap 3:b 4:tab" (names: space, enter,
//! up, down, tab, ctrl+1..9, key1-auto …, bright-50 (the ME at 50 %), or the key's character; `snap` writes the
//! multiview to `--snap <dir>`/snap_N.png). `--seconds` quits after that long. Together with `--no-window` this is
//! the switcher's test.

use std::time::Instant;

use winit::keyboard::{Key, NamedKey};

use laterna_core::api::command::{Command, KeyCommand, MeCommand, MeId, OutputCommand, SceneId, ShowCommand, WindowCommand};

use super::Shell;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum KeyAction {
    /// for the active ME
    Me(MeCommand),
    /// the n-th scene (0..) to PVW, straight to PGM
    CueNth(usize),
    ProgramNth(usize),
    /// key k: the n-th scene as its source
    KeySourceNth(usize, usize),
    /// the scene under the cursor to PVW, the cursor up or down
    Cue,
    Up,
    Down,
    NextMe,
    Rescan,
    /// O / F: the output window of this ME (the one whose window the key was pressed in), else the active one's
    Window(Option<usize>, WindowCommand),
    OnTop,
    /// the scene under the cursor in the editor
    Edit,
    /// P: the multiview into --snap <dir>
    Capture,
    Quit,
    /// quit and start again (as after new MEs from Setup)
    Restart,
}

/// "0.5:2 1:space 2:snap" → [(0.5, "2"), (1, "space"), (2, "snap")]
pub fn parse_script(s: &str) -> Result<Vec<(f64, String)>, String> {
    let mut v = s
        .split_whitespace()
        .map(|item| {
            let (t, k) = item.split_once(':').ok_or(format!("--demo: {} (want seconds:key)", item))?;
            Ok((t.parse::<f64>().map_err(|_| format!("--demo: bad time in {}", item))?, k.to_string()))
        })
        .collect::<Result<Vec<_>, String>>()?;
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(v)
}

impl Shell {
    /// A key in the windows or a --demo script.
    pub(super) fn key(&mut self, k: KeyAction) {
        let Some(handle) = self.handle.clone() else { return };
        let s = handle.snapshot();
        let n = s.mes.len();
        if n == 0 {
            return;
        }
        if k != KeyAction::Quit {
            self.keys.quit_armed = None;
        }
        let me = s.active.min(n - 1);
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
            KeyAction::KeySourceNth(k, i) => on_nth(i, &|id| MeCommand::Key(k, KeyCommand::Source(id))),
            KeyAction::Cue => on_nth(at, &MeCommand::Cue),
            KeyAction::Up | KeyAction::Down => {
                let len = s.scenes.len().max(1);
                let i = if k == KeyAction::Up { (at + len - 1) % len } else { (at + 1) % len };
                self.keys.cursor[me] = s.scenes.get(i).map(|e| e.id.clone());
                None
            }
            KeyAction::NextMe => Some(Command::Show(ShowCommand::ActiveMe(MeId((me + 1) % n)))),
            KeyAction::Rescan => Some(Command::Show(ShowCommand::Rescan)),
            KeyAction::Window(at, w) => Some(Command::Outputs(OutputCommand::Window(MeId(at.unwrap_or(me)), w))),
            KeyAction::OnTop => Some(Command::Outputs(OutputCommand::OnTop(!s.on_top))),
            KeyAction::Edit => {
                self.edit(s.scenes.get(at).map(|e| e.id.as_str()));
                None
            }
            KeyAction::Capture => {
                self.keys.snap = true;
                None
            }
            KeyAction::Restart => {
                self.quitting.restart = true;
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

/// A key in a --demo script: space, enter, up, down, tab, ctrl+1..9, key1-src-4 …, bright-50, restart, or the key's
/// character.
pub(super) fn script_key(k: &str) -> Option<KeyAction> {
    match k {
        "space" => Some(KeyAction::Me(MeCommand::Auto)),
        "enter" => Some(KeyAction::Cue),
        "up" => Some(KeyAction::Up),
        "down" => Some(KeyAction::Down),
        "tab" => Some(KeyAction::NextMe),
        "restart" => Some(KeyAction::Restart),
        k if k.starts_with("ctrl+") => k[5..].parse::<usize>().ok().filter(|d| (1..=9).contains(d)).map(|d| KeyAction::ProgramNth(d - 1)),
        k if k.starts_with("key") => key_word(k),
        k if k.starts_with("bright-") => k[7..].parse::<f32>().ok().filter(|p| (0.0..=100.0).contains(p)).map(|p| KeyAction::Me(MeCommand::Brightness(p / 100.0))),
        k => k.chars().next().and_then(char_key),
    }
}

/// A downstream key in a --demo script: key1-src-4 (patch 4 as key 1's source), key1-cut, key1-auto, key2-tie.
pub(super) fn key_word(w: &str) -> Option<KeyAction> {
    let mut p = w.strip_prefix("key")?.split('-');
    let k = p.next()?.parse::<usize>().ok().filter(|k| *k >= 1)? - 1;
    let c = match (p.next()?, p.next()) {
        ("src", Some(i)) => return Some(KeyAction::KeySourceNth(k, i.parse::<usize>().ok().filter(|i| *i >= 1)? - 1)),
        ("cut", None) => KeyCommand::Cut,
        ("auto", None) => KeyCommand::Auto,
        ("tie", None) => KeyCommand::Tie,
        _ => return None,
    };
    Some(KeyAction::Me(MeCommand::Key(k, c)))
}

pub(super) fn char_key(c: char) -> Option<KeyAction> {
    let me = |c| Some(KeyAction::Me(c));
    match c.to_ascii_lowercase() {
        ' ' => me(MeCommand::Auto),
        'c' => me(MeCommand::Cut),
        'b' => me(MeCommand::Ftb),
        '+' | '=' => me(MeCommand::RateUp),
        '-' | '_' => me(MeCommand::RateDown),
        'd' => me(MeCommand::Automix(None)),
        's' => Some(KeyAction::Rescan),
        'f' => Some(KeyAction::Window(None, WindowCommand::Fullscreen)),
        'o' => Some(KeyAction::Window(None, WindowCommand::Toggle)),
        'p' => Some(KeyAction::Capture),
        't' => Some(KeyAction::OnTop),
        'q' => Some(KeyAction::Quit),
        'e' => Some(KeyAction::Edit),
        'k' => Some(KeyAction::Up),
        'j' => Some(KeyAction::Down),
        d @ '1'..='9' => Some(KeyAction::CueNth(d as usize - '1' as usize)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_is_parsed_and_sorted() {
        let s = parse_script("2:snap 0.5:2  1:space").unwrap();
        assert_eq!(s, vec![(0.5, "2".to_string()), (1.0, "space".to_string()), (2.0, "snap".to_string())]);
        assert!(parse_script("1-space").is_err());
        assert!(parse_script("x:space").is_err());
    }

    #[test]
    fn script_keys() {
        assert_eq!(key_word("key1-src-4"), Some(KeyAction::KeySourceNth(0, 3)));
        assert_eq!(key_word("key2-auto"), Some(KeyAction::Me(MeCommand::Key(1, KeyCommand::Auto))));
        assert_eq!(key_word("key1-tie"), Some(KeyAction::Me(MeCommand::Key(0, KeyCommand::Tie))));
        assert_eq!(key_word("key0-cut"), None);
        assert_eq!(key_word("key1-src-0"), None);
        assert_eq!(key_word("dsk1-cut-2"), None);
        assert_eq!(script_key("ctrl+3"), Some(KeyAction::ProgramNth(2)));
        assert_eq!(script_key("bright-50"), Some(KeyAction::Me(MeCommand::Brightness(0.5))));
        assert_eq!(script_key("2"), Some(KeyAction::CueNth(1)));
        assert_eq!(script_key("o"), Some(KeyAction::Window(None, WindowCommand::Toggle)));
    }
}
