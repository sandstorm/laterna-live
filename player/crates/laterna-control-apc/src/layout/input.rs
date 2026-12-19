//! Presses and fader moves to `Command`s.

use std::time::Instant;

use laterna_core::api::command::{BankId, BeatCommand, Command, DskCommand, DskId, MeCommand, MeId, PresetSlot, SceneId, ShowCommand, ValueCommand};
use laterna_core::api::snapshot::{ParamValue, Snapshot};
use laterna_core::show::brightness::Brightness;

use super::grid::{AUTO, CUT, DSK_ROWS, MES, PRESET_COLS, ROW_BANK, ROW_DSK, ROW_PGM, ROW_PRESETS, ROW_PVW, ROW_SEL, TAP, preset_pad, preset_slot};
use super::state::ApcMemory;
use super::view::ApcView;
use crate::device::{Button, Input};
use crate::pickup::Target;

/// A command for the values of scene `id`.
pub(super) fn values(id: &str, c: ValueCommand) -> Command {
    Command::Values(id.into(), c)
}

impl ApcMemory {
    /// What the show is asked to do for one input, `s` the show now.
    pub fn input(&mut self, i: Input, s: &Snapshot, now: Instant) -> Vec<Command> {
        match i {
            Input::Button { button: Button::Shift, down: false } => {
                self.shift = false;
                vec![]
            }
            Input::Pad { row, col, down: false } => self.release(row, col, s),
            Input::Button { down: false, .. } => vec![],
            Input::Fader { index, value } => self.fader(index, value, s, now),
            _ => {
                let Some(v) = ApcView::of(s) else { return vec![] };
                match i {
                    Input::Pad { row, col, .. } => self.pad(&v, row, col, now),
                    Input::Button { button, .. } => self.button(&v, button),
                    Input::Fader { .. } => vec![],
                }
            }
        }
    }

    /// A preset pad let go before it stored: recall.
    fn release(&mut self, row: usize, col: usize, s: &Snapshot) -> Vec<Command> {
        match self.held.take_if(|h| preset_pad(h.0) == (row, col)) {
            Some((slot, id, _)) if s.state.presets(&id)[slot] => vec![values(&id, ValueCommand::RecallPreset(PresetSlot(slot as u8 + 1)))],
            _ => vec![],
        }
    }

    fn button(&mut self, v: &ApcView, b: Button) -> Vec<Command> {
        match b {
            Button::Shift => {
                self.shift = true;
                vec![]
            }
            CUT => vec![v.act(MeCommand::Cut)],
            AUTO => vec![v.act(MeCommand::Auto)],
            TAP => vec![Command::Show(ShowCommand::Beat(BeatCommand::Tap))],
            Button::Scene(k) if k < MES && (k as usize) < v.show.mes.len() => vec![Command::Show(ShowCommand::ActiveMe(MeId(k as usize)))],
            Button::Scene(_) => vec![],
            Button::Track(k) => {
                let k = k as usize;
                if self.shift {
                    if k < v.dsks() {
                        return vec![v.act(MeCommand::Dsk(DskId(k as u8), DskCommand::Auto))];
                    }
                } else if let Some(Target::Param { id, name, .. } | Target::Hue { id, name, .. }) = &v.targets()[k] {
                    return vec![values(id, ValueCommand::CycleAnimation { name: name.clone() })];
                }
                vec![]
            }
        }
    }

    fn pad(&mut self, v: &ApcView, row: usize, col: usize, now: Instant) -> Vec<Command> {
        if row >= ROW_PRESETS {
            let Some(id) = v.selected() else { return vec![] };
            let slot = preset_slot(row, col);
            if col == PRESET_COLS {
                return vec![values(&id, if row == ROW_PRESETS { ValueCommand::Randomize } else { ValueCommand::Reset })];
            }
            if self.shift {
                return vec![self.store(&id, slot, now)];
            }
            self.held = Some((slot, id, now));
            return vec![];
        }
        if row == ROW_BANK {
            return vec![Command::Show(ShowCommand::Bank(MeId(v.me), BankId(col as u8)))];
        }
        let Some(e) = v.at(col) else { return vec![] };
        let id = SceneId(e.id.clone());
        // switching selects
        let select = Command::Show(ShowCommand::Select(Some(id.clone())));
        match row {
            // SEL: the shared one; again: none
            ROW_SEL => vec![Command::Show(ShowCommand::Select((v.selected().as_deref() != Some(id.as_str())).then_some(id)))],
            r if (ROW_DSK..ROW_DSK + DSK_ROWS).contains(&r) => {
                let k = r - ROW_DSK;
                if k < v.dsks() && v.visible(&DskId(k as u8).name(), e) {
                    vec![select, v.act(MeCommand::Dsk(DskId(k as u8), DskCommand::Arm(id)))]
                } else {
                    vec![]
                }
            }
            ROW_PGM if v.visible("pgm", e) => vec![select, v.act(MeCommand::Program(id))],
            ROW_PVW if v.visible("pvw", e) => vec![select, v.act(MeCommand::Cue(id))],
            _ => vec![],
        }
    }

    fn fader(&mut self, k: usize, hw: f64, s: &Snapshot, now: Instant) -> Vec<Command> {
        let Some(v) = ApcView::of(s) else { return vec![] };
        self.faders.bind(v.me, v.selected());
        let targets = v.targets();
        if !self.faders.moved(k, hw, targets[k].as_ref(), now) {
            return vec![];
        }
        match &targets[k] {
            Some(Target::Param { id, name, min, max, .. }) => vec![values(id, ValueCommand::Set { name: name.clone(), value: ParamValue::Float(min + hw * (max - min)) })],
            Some(Target::Hue { id, name, .. }) => vec![values(id, ValueCommand::Hue { name: name.clone(), pos: hw })],
            Some(Target::Brightness(_)) => vec![v.act(MeCommand::Brightness(Brightness::new(hw as f32)))],
            None => vec![],
        }
    }
}
