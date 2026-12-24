//! `ApcMemory`: what the controller remembers between inputs (Shift, a preset pad held, the faders' pickup), time
//! passing, and where the controller is for the show's view.

use std::time::Instant;

use laterna_core::api::command::{Command, SurfaceView, SceneCommand};
use laterna_core::show::ids::{BankId, PresetSlot, SceneId};
use laterna_core::api::snapshot::Snapshot;

use super::grid::{Half, HOLD};
use super::input::values;
use super::view::ApcView;
use crate::pickup::Pickup;

/// What the controller remembers between inputs: Shift, a preset pad held, the faders' pickup.
#[derive(Default)]
pub struct ApcMemory {
    /// the second while Shift is held
    pub(super) half: Half,
    /// the preset pad held now: its slot (0..), the SEL scene and since when
    pub(super) held: Option<(usize, String, Instant)>,
    pub(super) faders: Pickup,
}

impl ApcMemory {
    /// Time passing: a preset pad held long enough stores.
    pub fn tick(&mut self, s: &Snapshot, now: Instant) -> Vec<Command> {
        let mut out = vec![];
        if let Some((slot, id, _)) = self.held.take_if(|h| now.saturating_duration_since(h.2) >= HOLD) {
            out.push(store(&id, slot));
        }
        if let Some(v) = ApcView::of(s, self.half) {
            self.faders.bind(v.me, v.selected());
        }
        out
    }

    /// Where the controller is (the active ME, its bank, the SEL scene, the faders); `None` without an ME.
    pub fn surface(&self, s: &Snapshot, device: &str) -> Option<SurfaceView> {
        let v = ApcView::of(s, self.half)?;
        let faders = self.faders.view(self.half, &v.targets());
        Some(SurfaceView { device: Some(device.to_string()), me: v.me_name().clone(), bank: BankId(v.bank as u8), first_column: self.half.first_column() as u8, selected: v.selected().map(SceneId), faders })
    }
}

/// Stores the SEL scene's values as preset `slot` (0..).
pub(super) fn store(id: &str, slot: usize) -> Command {
    values(id, SceneCommand::StorePreset { slot: PresetSlot(slot as u8 + 1) })
}
