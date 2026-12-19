//! Commands for an ME, a scene's values and the show.

use laterna_core::api::command::{MeCommand, MeId, SceneId, ShowCommand, ValueCommand};
use laterna_core::show::settings::EditorReload;

use crate::me::Cmd;
use super::desk::{record, Desk};

impl Desk {
    pub(super) fn me_command(&mut self, me: usize, command: MeCommand) {
        let Some(handle) = self.mes.get(me) else { return log::warn!("no ME {}", me) };
        if let MeCommand::Brightness(brightness) = &command {
            self.show.state.set_brightness(&handle.name, *brightness);
        }
        handle.send(Cmd::Me(command));
    }

    /// A scene's control values: kept in the state, sent to its running sources.
    pub(super) fn values(&mut self, id: SceneId, command: ValueCommand) {
        let (controls, id) = (&self.show.controls, id.as_str());
        match command {
            ValueCommand::Set { name, value } => controls.set_param(id, &name, value),
            ValueCommand::Hue { name, pos } => controls.set_hue(id, &name, pos),
            ValueCommand::SetAnimation { name, animation } => controls.set_animation(id, &name, animation),
            ValueCommand::CycleAnimation { name } => controls.cycle_animation(id, &name),
            ValueCommand::StorePreset(slot) => controls.store_preset(id, slot.number()),
            ValueCommand::RecallPreset(slot) => controls.recall_preset(id, slot.number()),
            ValueCommand::Reset => controls.reset(id),
            ValueCommand::Randomize => controls.randomize(id),
            ValueCommand::Live { param, value } => {
                // live in the scene's copies on every ME (on program only when saves reload it too)
                for me in &self.mes {
                    me.send(Cmd::Edit { scene: id.to_string(), param: param.clone(), value: value.clone(), reload: self.editor_reload });
                }
            }
        }
    }

    pub(super) fn show_command(&mut self, command: ShowCommand) {
        let show = self.show.clone();
        match command {
            ShowCommand::Rescan => match show.catalog.rescan() {
                Ok(count) => log::info!("rescan: {} scenes", count),
                Err(e) => log::warn!("rescan: {}", e),
            },
            ShowCommand::SceneSaved(id) => self.route_saved(id.as_str()),
            ShowCommand::SetArrangement(arrangement) => show.state.set_arrangement(arrangement),
            ShowCommand::Role(id, role) => show.state.change(|state| state.clone().with_role(id.as_str(), role)),
            ShowCommand::Beat(beat) => show.controls.beat(beat),
            ShowCommand::Select(id) => show.state.set_selected(id.map(|id| id.0)),
            ShowCommand::ActiveMe(me) => self.set_active_me(me),
            ShowCommand::Bank(MeId(i), bank) => {
                if let Some(me) = self.mes.get(i) {
                    show.state.set_bank(&me.name, bank.index());
                }
            }
            ShowCommand::SetEditorReload(reload) => self.set_editor_reload(reload),
            ShowCommand::Mes(id, mes) => {
                let answer = self.set_mes(&mes);
                record(&self.answers, |a| a.with_mes(id, answer));
            }
            ShowCommand::Controller(controller) => self.controller = controller,
        }
    }

    /// The ME control surfaces act on, if there is one `id`.
    fn set_active_me(&mut self, id: MeId) {
        if let Some(me) = self.mes.get(id.index()) {
            self.active_me = id;
            log::info!("active ME: {}", me.name);
        }
    }

    fn set_editor_reload(&mut self, reload: EditorReload) {
        self.editor_reload = reload;
        log::info!("{}", if reload == EditorReload::AlsoProgram { "saving in the editor reloads the patch on air too" } else { "saving in the editor reloads the patch on preview only" });
    }
}
