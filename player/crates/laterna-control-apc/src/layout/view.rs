//! `ApcView`: the active ME as the controller shows it, read from one snapshot, and the faders' targets.

use laterna_core::show::ids::ControlName;
use laterna_core::api::command::{Command, MeCommand};
use laterna_core::show::ids::{MeId, SceneId};
use laterna_core::api::me_view::DskView;
use laterna_core::api::snapshot::{ParamKind, Snapshot};
use laterna_core::show::banks::{banks, columns, Slots};
use laterna_core::show::catalog::Scene;
use laterna_core::show::config::MeName;
use laterna_core::show::state::Row;

use super::grid::Half;
use crate::device::FADERS;
use crate::pickup::Target;

/// The active ME as the controller shows it, from one snapshot.
pub(super) struct ApcView<'a> {
    pub(super) show: &'a Snapshot,
    pub(super) me: usize,
    pub(super) banks: Slots,
    /// the bank shown
    pub(super) bank: usize,
    /// which eight columns and sliders
    pub(super) half: Half,
}

impl<'a> ApcView<'a> {
    pub(super) fn of(s: &'a Snapshot, half: Half) -> Option<ApcView<'a>> {
        let me = s.active_me.index().min(s.mes.len().checked_sub(1)?);
        let m = &s.mes[me];
        let banks = banks(&s.state, &m.name, &s.scenes, m.view.dsks.len());
        Some(ApcView { me, banks, bank: m.bank.index(), half, show: s })
    }
    pub(super) fn me_name(&self) -> &MeName {
        &self.show.mes[self.me].name
    }
    /// the scene on a pad column (0..8) of the bank shown
    pub(super) fn at(&self, col: usize) -> Option<&'a Scene> {
        let column = self.half.first_column() + col;
        // a scene past the ME's columns is kept in the bank but has no button, as on the page
        if column >= columns(&self.show.state, self.me_name()) {
            return None;
        }
        self.banks[self.bank].get(column).copied().flatten().map(|i| &self.show.scenes[i])
    }
    /// the active ME's DSK `k` (None: it has fewer)
    pub(super) fn dsk(&self, k: usize) -> Option<&'a DskView> {
        self.show.mes[self.me].view.dsks.get(k)
    }
    /// a scene's button on a row is shown on this ME (the show state's `visible`)
    pub(super) fn visible(&self, row: Row, e: &Scene) -> bool {
        self.show.state.visible(self.me_name(), row, &e.id)
    }
    pub(super) fn selected(&self) -> Option<SceneId> {
        self.show.selected().cloned()
    }
    pub(super) fn act(&self, c: MeCommand) -> Command {
        Command::Me(MeId(self.me), c)
    }

    /// the fader targets of the SEL scene (its first eight, or the next) and the brightness
    pub(super) fn targets(&self) -> Vec<Option<Target>> {
        let mut targets: Vec<Option<Target>> = vec![None; FADERS];
        let sel = self.selected().and_then(|id| Some((id.clone(), self.show.scene(&id)?.1)));
        if let Some((id, info)) = sel {
            let values = self.show.state.controls(&id).values().clone();
            let ranged = info.params.iter().filter_map(|p| match p.kind {
                ParamKind::Float { min: Some(min), max: Some(max) } if max > min => {
                    let value = values.get(p.name.as_str()).and_then(|v| v.as_f64()).or(p.default.as_f64()).unwrap_or(min);
                    Some(Target::Param { id: id.clone(), name: ControlName(p.name.clone()), label: p.label.clone(), min, max, value })
                }
                ParamKind::Color => {
                    let pos = info.hues.get(p.name.as_str()).copied()?;
                    Some(Target::Hue { id: id.clone(), name: ControlName(p.name.clone()), label: p.label.clone(), pos })
                }
                _ => None,
            });
            for (k, target) in ranged.skip(self.half.first_column()).take(FADERS - 1).enumerate() {
                targets[k] = Some(target);
            }
        }
        let me = &self.show.mes[self.me].view;
        // the last fader: the transition bar, with Shift the brightness
        targets[FADERS - 1] = Some(match self.half {
            Half::First => Target::TransitionBar(bar_now(me.bar_rest.get(), me.transition_position)),
            Half::Second => Target::Brightness(me.brightness),
        });
        targets
    }
}

/// Where the transition bar stands: where it rests (0 or 1), or as far as a transition mixes from there.
fn bar_now(rest: f64, mix: Option<f64>) -> f64 {
    let mix = mix.unwrap_or(0.0);
    if rest > 0.5 { 1.0 - mix } else { mix }
}
