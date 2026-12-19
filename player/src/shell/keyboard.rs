//! The keyboard: keys pressed in the windows, collected as `KeyAction`s (keys.rs), turned once a frame into commands
//! for the switcher and what only the main thread does (quit, a screenshot, the editor).

use std::time::{Duration, Instant};

use laterna_core::api::command::{Command, MeCommand, MeId, OutputCommand, SceneId, ShowCommand};
use laterna_core::api::snapshot::Snapshot;
use laterna_core::show::automix::Automix;
use laterna_core::show::settings::AlwaysOnTop;
use winit::keyboard::Key;

use super::keys::{window_key, KeyAction};

/// Quitting needs Q twice within this time.
const QUIT_TWICE: Duration = Duration::from_secs(2);

/// The keyboard's state between frames.
#[derive(Default)]
pub(super) struct Keyboard {
    /// Whether Ctrl (or Cmd) is held down right now; Ctrl+digit is the PGM row. Set by the windows' modifier events.
    ctrl: bool,
    /// For each ME, the scene the arrow keys (and the last digit) moved to. `None` (or an ME not in it yet): the
    /// first scene. Enter cues it, E opens it in the editor.
    scene_at: Vec<Option<String>>,
    /// Keys pressed since the last frame, in order; `take` carries them out.
    pressed: Vec<KeyAction>,
    /// When Q was pressed. Q again within `QUIT_TWICE` quits; any other key clears it.
    quit_armed: Option<Instant>,
}

/// What the keys pressed since the last frame ask of the main thread.
#[derive(Default)]
pub(super) struct KeysTaken {
    /// commands for the switcher, in the order of the keys
    pub(super) commands: Vec<Command>,
    /// P: save the next multiview frame as a screenshot
    pub(super) screenshot: bool,
    /// Q twice, or the multiview window closed: quit
    pub(super) quit: bool,
    /// E: open this scene in the editor
    pub(super) edit: Option<String>,
}

impl Keyboard {
    /// Ctrl (or Cmd) held down, or let go.
    pub(super) fn set_ctrl(&mut self, held: bool) {
        self.ctrl = held;
    }

    /// Key `k` pressed in a window; `output_window`: the ME whose output window it was (O and F act on that one).
    pub(super) fn key(&mut self, k: &Key, output_window: Option<usize>) {
        let Some(a) = window_key(k, self.ctrl) else { return };
        self.pressed.push(match a {
            KeyAction::OutputWindow(None) => KeyAction::OutputWindow(output_window),
            KeyAction::Fullscreen(None) => KeyAction::Fullscreen(output_window),
            a => a,
        });
    }

    /// A quit request like Q (the multiview window's close button).
    pub(super) fn quit(&mut self) {
        self.pressed.push(KeyAction::Quit);
    }

    /// The keys pressed since the last frame, carried out against the switcher's latest snapshot `s`.
    pub(super) fn take(&mut self, s: &Snapshot) -> KeysTaken {
        let mut taken = KeysTaken::default();
        for k in std::mem::take(&mut self.pressed) {
            self.carry_out(k, s, &mut taken);
        }
        taken
    }

    fn carry_out(&mut self, k: KeyAction, s: &Snapshot, taken: &mut KeysTaken) {
        let n = s.mes.len();
        if n == 0 {
            return;
        }
        if k != KeyAction::Quit {
            self.quit_armed = None;
        }
        let me = s.active_me.index().min(n - 1);
        self.scene_at.resize(n, None);
        let at = self.scene_at[me].as_ref().and_then(|id| s.scenes.iter().position(|e| e.id == *id)).unwrap_or(0);
        // the n-th scene for the active ME (there is none: nothing happens); the keys' position goes there
        let mut on_nth = |i: usize, c: &dyn Fn(SceneId) -> MeCommand| {
            let e = s.scenes.get(i)?;
            self.scene_at[me] = Some(e.id.clone());
            Some(Command::Me(MeId(me), c(SceneId(e.id.clone()))))
        };
        let c = match k {
            KeyAction::Me(c) => Some(Command::Me(MeId(me), c)),
            KeyAction::CueNth(i) => on_nth(i, &|scene| MeCommand::Cue { scene }),
            KeyAction::ProgramNth(i) => on_nth(i, &|scene| MeCommand::Program { scene }),
            KeyAction::Cue => on_nth(at, &|scene| MeCommand::Cue { scene }),
            KeyAction::Up | KeyAction::Down => {
                let len = s.scenes.len().max(1);
                let i = if k == KeyAction::Up { (at + len - 1) % len } else { (at + 1) % len };
                self.scene_at[me] = s.scenes.get(i).map(|e| e.id.clone());
                None
            }
            KeyAction::NextMe => Some(Command::Show(ShowCommand::ActiveMe { me: MeId((me + 1) % n) })),
            KeyAction::Rescan => Some(Command::Show(ShowCommand::Rescan)),
            KeyAction::OutputWindow(at) => {
                let i = at.unwrap_or(me);
                let open = s.mes.get(i).and_then(|m| m.window).is_some_and(|w| w.open);
                Some(Command::Outputs(OutputCommand::ShowWindow { me: MeId(i), open: !open, display: None }))
            }
            KeyAction::Fullscreen(at) => Some(Command::Outputs(OutputCommand::Fullscreen { me: MeId(at.unwrap_or(me)) })),
            KeyAction::FadeToBlack => Some(Command::Me(MeId(me), MeCommand::FadeToBlack { on: !s.mes[me].view.fade_to_black.on })),
            KeyAction::Automix => Some(Command::Me(MeId(me), MeCommand::Automix { automix: s.mes[me].view.automix.is_none().then(Automix::default) })),
            KeyAction::AlwaysOnTop => Some(Command::Outputs(OutputCommand::SetAlwaysOnTop { on: AlwaysOnTop(!s.always_on_top.0) })),
            KeyAction::Edit => {
                if let Some(e) = s.scenes.get(at) {
                    taken.edit = Some(e.id.clone());
                }
                None
            }
            KeyAction::Screenshot => {
                taken.screenshot = true;
                None
            }
            KeyAction::Quit => {
                if self.quit_armed.is_some_and(|t| t.elapsed() < QUIT_TWICE) {
                    taken.quit = true;
                } else {
                    self.quit_armed = Some(Instant::now());
                    log::info!("press Q again to quit");
                }
                None
            }
        };
        taken.commands.extend(c);
    }
}
