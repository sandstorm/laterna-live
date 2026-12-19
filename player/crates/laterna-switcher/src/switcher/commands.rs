//! Commands for an ME, a scene's values and the show.

use laterna_core::api::command::{MeCommand, MeId, SceneId, ShowCommand, SceneCommand};
use laterna_core::show::settings::EditorReload;

use crate::me::Cmd;
use super::desk::{record, Desk};

impl Desk {
    pub(super) fn me_command(&mut self, me: usize, command: MeCommand) {
        let Some(handle) = self.me(me) else { return log::warn!("no ME {}", me) };
        if let MeCommand::Brightness(brightness) = &command {
            self.show.state.set_brightness(&handle.name, *brightness);
        }
        handle.send(Cmd::Me(command));
    }

    /// A scene's control values: kept in the state, sent to its running sources.
    pub(super) fn values(&mut self, id: SceneId, command: SceneCommand) {
        let (controls, id) = (&self.show.controls, id.as_str());
        match command {
            SceneCommand::SetValue { name, value } => controls.set_param(id, &name, value),
            SceneCommand::Hue { name, pos } => controls.set_hue(id, &name, pos),
            SceneCommand::SetAnimation { name, animation } => controls.set_animation(id, &name, animation),
            SceneCommand::CycleAnimation { name } => controls.cycle_animation(id, &name),
            SceneCommand::StorePreset(slot) => controls.store_preset(id, slot.number()),
            SceneCommand::RecallPreset(slot) => controls.recall_preset(id, slot.number()),
            SceneCommand::Reset => controls.reset(id),
            SceneCommand::Randomize => controls.randomize(id),
            SceneCommand::Live { param, value } => {
                // live in the scene's copies on every ME (on program only when saves reload it too)
                for me in self.running_mes() {
                    me.send(Cmd::Edit { scene: id.to_string(), param: param.clone(), value: value.clone(), reload: self.operator.editor_reload });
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
            ShowCommand::SetLook(id, look) => show.state.set_look(id.as_str(), look),
            ShowCommand::Beat(beat) => show.controls.beat(beat),
            ShowCommand::Select(id) => show.state.set_selected(id),
            ShowCommand::ActiveMe(me) => self.set_active_me(me),
            ShowCommand::Bank(MeId(i), bank) => {
                if let Some(me) = self.me(i) {
                    show.state.set_bank(&me.name, bank.index());
                }
            }
            ShowCommand::SetEditorReload(reload) => self.set_editor_reload(reload),
            ShowCommand::Mes(id, mes) => {
                let answer = self.set_mes(&mes);
                record(&self.answers, |a| a.with_mes(id, answer));
            }
            ShowCommand::Surface(surface) => self.operator.surface = surface,
        }
    }

    /// The ME control surfaces act on, if there is one `id`.
    fn set_active_me(&mut self, id: MeId) {
        if let Some(name) = self.me(id.index()).map(|me| me.name.clone()) {
            self.operator.active_me = id;
            log::info!("active ME: {}", name);
        }
    }

    fn set_editor_reload(&mut self, reload: EditorReload) {
        self.operator.editor_reload = reload;
        log::info!("{}", if reload == EditorReload::AlsoProgram { "saving in the editor reloads the patch on air too" } else { "saving in the editor reloads the patch on preview only" });
    }
}
