//! Commands for an ME, a scene's values and the show.

use laterna_core::api::command::{MeCommand, MeId, SceneId, ShowCommand, ValueCommand};

use crate::me::Cmd;
use super::desk::Desk;

impl Desk {
    pub(super) fn me_command(&mut self, me: usize, c: MeCommand) {
        let Some(h) = self.mes.get(me) else { return log::warn!("no ME {}", me) };
        if let MeCommand::Brightness(v) = &c {
            self.show.state.set_brightness(&h.name, *v as f64);
        }
        h.send(Cmd::Me(c));
    }

    /// A scene's control values: kept in the state, sent to its running sources.
    pub(super) fn values(&mut self, id: SceneId, c: ValueCommand) {
        let (controls, id) = (&self.show.controls, id.as_str());
        match c {
            ValueCommand::Set { name, value } => controls.set_param(id, &name, value),
            ValueCommand::Hue { name, pos } => controls.set_hue(id, &name, pos),
            ValueCommand::Follow { name, follow } => {
                if let Err(e) = controls.set_follow(id, &name, &follow) {
                    log::warn!("{}: {}", id, e);
                }
            }
            ValueCommand::NextFollow { name } => controls.next_anim(id, &name),
            ValueCommand::StorePreset(k) => controls.store_preset(id, k),
            ValueCommand::RecallPreset(k) => controls.recall_preset(id, k),
            ValueCommand::Reset => controls.reset(id),
            ValueCommand::Randomize => controls.randomize(id),
            ValueCommand::Live { param, value } => {
                // live in the scene's copies on every ME (on air only when saves reload on air too)
                for h in &self.mes {
                    h.send(Cmd::Edit { scene: id.to_string(), param: param.clone(), value: value.clone(), on_air: self.reload_on_air });
                }
            }
        }
    }

    pub(super) fn show_command(&mut self, c: ShowCommand) {
        let show = self.show.clone();
        match c {
            ShowCommand::Rescan => match show.catalog.rescan() {
                Ok(n) => log::info!("rescan: {} scenes", n),
                Err(e) => log::warn!("rescan: {}", e),
            },
            ShowCommand::SceneSaved(id) => self.route_saved(id.as_str()),
            ShowCommand::Layout(l) => show.state.set_layout(l),
            ShowCommand::Role(id, role) => show.state.change(|s| s.clone().with_role(id.as_str(), role)),
            ShowCommand::Beat(b) => show.controls.beat(b),
            ShowCommand::Select(id) => show.state.set_sel(id.map(|i| i.0)),
            ShowCommand::ActiveMe(MeId(i)) => {
                if let Some(h) = self.mes.get(i) {
                    self.active = i;
                    log::info!("active ME: {}", h.name);
                }
            }
            ShowCommand::Bank(MeId(i), n) => {
                if let Some(h) = self.mes.get(i) {
                    show.state.set_bank(&h.name, n);
                }
            }
            ShowCommand::ReloadOnAir(on) => {
                self.reload_on_air = on;
                log::info!("{}", if on { "saving in the editor reloads the patch on air too" } else { "saving in the editor reloads the patch on preview only" });
            }
            ShowCommand::Mes(mes, reply) => reply.send(self.set_mes(&mes)),
            ShowCommand::Controller(c) => self.controller = c,
        }
    }
}
