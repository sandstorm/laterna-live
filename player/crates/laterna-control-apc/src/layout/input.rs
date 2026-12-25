//! Presses and fader moves to `Command`s.

use std::time::Instant;

use laterna_core::api::command::{BeatCommand, Command, ShowCommand, SceneCommand};
use laterna_show_mixing::{BarPosition, Brightness, MeCommand};
use laterna_show_types::ids::{BankId, DskId, MeId, PresetSlot, SceneId};
use laterna_core::api::snapshot::{ParamValue, Snapshot};
use laterna_core::show::state::{Row, SettingsCommand};

use super::grid::{Half, AUTO, CUT, DSK_AUTO, DSK_ROWS, MES, PRESET_COLS, ROW_BANK, ROW_DSK, ROW_PGM, ROW_PRESETS, ROW_PVW, ROW_SEL, TAP, preset_pad, preset_slot};
use super::state::{store, ApcMemory};
use super::view::ApcView;
use crate::device::{Button, Input};
use crate::pickup::Target;

/// A command for the values of `scene`.
pub(super) fn values(scene: &SceneId, c: SceneCommand) -> Command {
    Command::Scene(scene.clone(), c)
}

impl ApcMemory {
    /// What the show is asked to do for one input, `s` the show now.
    pub fn input(&mut self, i: Input, s: &Snapshot, now: Instant) -> Vec<Command> {
        match i {
            Input::Button { button: Button::Shift, down: false } => {
                self.half = Half::First;
                vec![]
            }
            Input::Pad { row, col, down: false } => self.release(row, col, s),
            Input::Button { down: false, .. } => vec![],
            Input::Fader { index, value } => self.fader(index, value, s, now),
            _ => {
                let Some(v) = ApcView::of(s, self.half) else { return vec![] };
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
            Some((slot, id, _)) if s.state.controls(&id).filled_slots()[slot] => vec![values(&id, SceneCommand::RecallPreset { slot: PresetSlot(slot as u8 + 1) })],
            _ => vec![],
        }
    }

    fn button(&mut self, v: &ApcView, b: Button) -> Vec<Command> {
        match b {
            Button::Shift => {
                self.half = Half::Second;
                vec![]
            }
            CUT => vec![v.act(MeCommand::Cut)],
            AUTO => vec![v.act(MeCommand::Auto)],
            TAP => vec![Command::Show(ShowCommand::Beat(BeatCommand::Tap))],
            b if DSK_AUTO.contains(&b) => {
                let k = DSK_AUTO.iter().position(|&auto| auto == b).unwrap_or(0);
                v.dsk(k).map(|dsk| v.act(MeCommand::Dsk { dsk: DskId(k as u8), command: dsk.auto() })).into_iter().collect()
            }
            Button::Scene(k) if k < MES && (k as usize) < v.show.mes.len() => vec![Command::Show(ShowCommand::ActiveMe { me: MeId(k as usize) })],
            Button::Scene(_) => vec![],
            Button::Track(k) => {
                let k = k as usize;
                if let Some(Target::Param { id, name, .. } | Target::Hue { id, name, .. }) = &v.targets()[k] {
                    return vec![values(id, SceneCommand::CycleAnimation { name: name.clone() })];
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
                return vec![values(&id, if row == ROW_PRESETS { SceneCommand::Randomize } else { SceneCommand::Reset })];
            }
            if self.half == Half::Second {
                return vec![store(&id, slot)];
            }
            self.held = Some((slot, id, now));
            return vec![];
        }
        if row == ROW_BANK {
            return vec![Command::Show(ShowCommand::Bank { me: MeId(v.me), bank: BankId(col as u8) })];
        }
        let Some(e) = v.at(col) else { return vec![] };
        let id = e.id.clone();
        // switching selects
        let select = Command::Show(ShowCommand::Settings(SettingsCommand::Select { scene: Some(id.clone()) }));
        match row {
            // SEL: the shared one; again: none
            ROW_SEL => vec![Command::Show(ShowCommand::Settings(SettingsCommand::Select { scene: (v.selected().as_ref() != Some(&id)).then_some(id) }))],
            r if (ROW_DSK..ROW_DSK + DSK_ROWS).contains(&r) => {
                let k = r - ROW_DSK;
                match v.dsk(k).filter(|_| v.visible(Row::Dsk(DskId(k as u8)), e)) {
                    Some(dsk) => vec![select, v.act(MeCommand::Dsk { dsk: DskId(k as u8), command: dsk.arm(id) })],
                    None => vec![],
                }
            }
            ROW_PGM if v.visible(Row::Pgm, e) => vec![select, v.act(MeCommand::Program { scene: id })],
            ROW_PVW if v.visible(Row::Pvw, e) => vec![select, v.act(MeCommand::Cue { scene: id })],
            _ => vec![],
        }
    }

    fn fader(&mut self, k: usize, hw: f64, s: &Snapshot, now: Instant) -> Vec<Command> {
        let Some(v) = ApcView::of(s, self.half) else { return vec![] };
        self.faders.bind(v.me, v.selected());
        let targets = v.targets();
        if !self.faders.moved(k, self.half, hw, targets[k].as_ref(), now) {
            return vec![];
        }
        match &targets[k] {
            Some(Target::Param { id, name, min, max, .. }) => vec![values(id, SceneCommand::SetValue { name: name.clone(), value: ParamValue::Float(min + hw * (max - min)) })],
            Some(Target::Hue { id, name, .. }) => vec![values(id, SceneCommand::Hue { name: name.clone(), pos: hw })],
            Some(Target::TransitionBar(_)) => vec![v.act(MeCommand::TransitionBar { position: BarPosition::new(hw) })],
            Some(Target::Brightness(_)) => vec![v.act(MeCommand::Brightness { brightness: Brightness::new(hw as f32) })],
            None => vec![],
        }
    }
}
