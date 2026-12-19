//! Operate's messages (its socket, or POST /api/message) and what each becomes.

use laterna_core::api::command::{BankId, Command, DskCommand, DskId, MeCommand, MeId, OutputCommand, PresetSlot, SceneId, ShowCommand, SceneCommand, WindowCommand};
use laterna_core::api::me_view::{DskView, MeView};
use laterna_core::api::snapshot::{ParamValue, Snapshot};
use laterna_core::show::automix::Automix;
use laterna_core::show::config::MeName;
use laterna_core::show::settings::{AlwaysOnTop, EditorReload};
use laterna_core::show::state::{Animation, Arrangement, SceneLook};
use serde::Deserialize;
use serde_json::Value;
use ts_rs::TS;

use super::beat::BeatMessage;

/// One message: `{"act": …}`, `{"arrangement": …}`, `{"param": …}`, … (one key, its name in camelCase).
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Message {
    Act(Act),
    /// the grid's layout from now on (order, buttons, banks)
    Arrangement(Arrangement),
    /// how a scene is set up from now on (role, name, restart on take, frame rate cap, render scale)
    Look(LookMessage),
    /// a control's value
    Param(ParamMessage),
    /// a colour's hue fader
    Hue(HueMessage),
    /// what moves a value from now on (null: it is fixed)
    SetAnimation(SetAnimationMessage),
    /// the button over a fader: fixed, the beat, the sound, fixed again
    CycleAnimation(ControlName),
    Preset(PresetMessage),
    /// every value of the scene back to its default
    Reset(String),
    /// new floats, colours and points within their ranges
    Randomize(String),
    Beat(BeatMessage),
    /// the SEL scene (null: none)
    Selected(Option<SceneId>),
    /// the bank an ME shows
    Bank(BankMessage),
    /// the multiview window above other windows, or not
    AlwaysOnTop(AlwaysOnTop),
    /// a scene saved in the editor reloads on preview only, or on program too
    EditorReload(EditorReload),
    /// an ME runs itself from now on, or not
    Automix(AutomixMessage),
}

/// ME `me` (null: the active one) runs itself this way from now on (`automix` null: off).
#[derive(Deserialize, TS)]
pub struct AutomixMessage {
    #[serde(default)]
    pub me: Option<MeId>,
    pub automix: Option<Automix>,
}

/// What Operate's buttons and keys do: an action on ME `me` (null: the active one), for scene `id`, DSK `dsk`
/// (0..), with a number `value` (brightness 0..1).
#[derive(Deserialize, TS)]
pub struct Act {
    pub action: Action,
    #[ts(optional)]
    pub me: Option<MeId>,
    #[ts(optional)]
    pub id: Option<String>,
    #[ts(optional)]
    pub dsk: Option<DskId>,
    #[ts(optional)]
    pub value: Option<f64>,
}

#[derive(Clone, Copy, PartialEq, Debug, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Cue,
    Program,
    Cut,
    Auto,
    Ftb,
    #[serde(rename = "rate+")]
    RateUp,
    #[serde(rename = "rate-")]
    RateDown,
    Brightness,
    /// the active ME
    Me,
    Rescan,
    /// the ME's output window opened or hidden
    Output,
    Fullscreen,
    DisplayRate,
    ShowRate,
    DskArm,
    DskAuto,
    #[serde(rename = "dskrate+")]
    DskRateUp,
    #[serde(rename = "dskrate-")]
    DskRateDown,
}

/// A control of scene `id`, by its name.
#[derive(Deserialize, TS)]
pub struct ControlName {
    pub id: String,
    pub name: String,
}

#[derive(Deserialize, TS)]
pub struct ParamMessage {
    pub id: String,
    pub name: String,
    /// parsed here, so that an error names the control
    #[ts(as = "ParamValue")]
    pub value: Value,
}

#[derive(Deserialize, TS)]
pub struct HueMessage {
    pub id: String,
    pub name: String,
    /// 0..1
    pub pos: f64,
}

#[derive(Deserialize, TS)]
pub struct SetAnimationMessage {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub animation: Option<Animation>,
}

#[derive(Deserialize, TS)]
pub struct PresetMessage {
    pub id: String,
    /// 1..14
    pub slot: PresetSlot,
    pub op: PresetOp,
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum PresetOp {
    Store,
    Recall,
}

#[derive(Deserialize, TS)]
pub struct BankMessage {
    pub me: MeName,
    #[serde(default)]
    pub n: BankId,
}

/// Scene `scene` is set up as `look` from now on.
#[derive(Deserialize, TS)]
pub struct LookMessage {
    pub scene: SceneId,
    pub look: SceneLook,
}

impl Message {
    /// The command. `snapshot`: the show as Operate saw it (the toggles, the active ME, the MEs' names).
    pub fn command(self, snapshot: &Snapshot) -> Result<Command, String> {
        let values = |id: String, command| Ok(Command::Scene(SceneId(id), command));
        let show = |command| Ok(Command::Show(command));
        match self {
            Message::Act(act) => act.command(snapshot),
            Message::Arrangement(arrangement) => show(ShowCommand::SetArrangement(arrangement)),
            Message::Look(look) => show(ShowCommand::SetLook(look.scene, look.look)),
            Message::Param(param) => {
                let value = ParamValue::from_json(&param.value).map_err(|e| format!("{}: {}", param.name, e))?;
                values(param.id, SceneCommand::SetValue { name: param.name, value })
            }
            Message::Hue(hue) => values(hue.id, SceneCommand::Hue { name: hue.name, pos: hue.pos }),
            Message::SetAnimation(set) => values(set.id, SceneCommand::SetAnimation { name: set.name, animation: set.animation }),
            Message::CycleAnimation(next) => values(next.id, SceneCommand::CycleAnimation { name: next.name }),
            Message::Preset(preset) => {
                let command = if let PresetOp::Store = preset.op { SceneCommand::StorePreset(preset.slot) } else { SceneCommand::RecallPreset(preset.slot) };
                values(preset.id, command)
            }
            Message::Reset(id) => values(id, SceneCommand::Reset),
            Message::Randomize(id) => values(id, SceneCommand::Randomize),
            Message::Beat(beat) => show(ShowCommand::Beat(beat.into())),
            Message::Selected(id) => show(ShowCommand::Select(id)),
            Message::Bank(bank) => {
                let me = snapshot.mes.iter().position(|me| me.name == bank.me.as_str()).ok_or("bank {me, n}: no such ME")?;
                show(ShowCommand::Bank(MeId(me), bank.n))
            }
            Message::AlwaysOnTop(on_top) => Ok(Command::Outputs(OutputCommand::SetAlwaysOnTop(on_top))),
            Message::EditorReload(reload) => show(ShowCommand::SetEditorReload(reload)),
            Message::Automix(automix) => Ok(Command::Me(automix.me.unwrap_or(snapshot.active_me), MeCommand::Automix(automix.automix))),
        }
    }
}

impl Act {
    /// The command. `snapshot`: the show as Operate saw it (the toggles, the active ME).
    pub fn command(self, snapshot: &Snapshot) -> Result<Command, String> {
        use Action::*;
        let me = self.me.unwrap_or(snapshot.active_me);
        if let Some(dsk) = self.dsk {
            let view = me_view(snapshot, me)?.dsk(dsk).ok_or(format!("there is no DSK {}", dsk.index() + 1))?;
            return Ok(Command::Me(me, MeCommand::Dsk(dsk, self.dsk_command(view)?)));
        }
        let on = |command| Ok(Command::Me(me, command));
        let output = |command| Ok(Command::Outputs(command));
        match self.action {
            Cue => on(MeCommand::Cue(self.scene()?)),
            Program => on(MeCommand::Program(self.scene()?)),
            Cut => on(MeCommand::Cut),
            Auto => on(MeCommand::Auto),
            Ftb => on(MeCommand::FadeToBlack(!me_view(snapshot, me)?.fade_to_black.on)),
            RateUp => on(MeCommand::RateUp),
            RateDown => on(MeCommand::RateDown),
            Brightness => on(MeCommand::Brightness(laterna_core::show::brightness::Brightness::new(self.value.ok_or("brightness needs a value")? as f32))),
            Me => Ok(Command::Show(ShowCommand::ActiveMe(me))),
            Rescan => Ok(Command::Show(ShowCommand::Rescan)),
            Output => {
                let open = snapshot.mes.get(me.index()).and_then(|m| m.window).is_some_and(|w| w.open);
                output(OutputCommand::Window(me, WindowCommand::Show { open: !open, display: None }))
            }
            Fullscreen => output(OutputCommand::Window(me, WindowCommand::Fullscreen)),
            DisplayRate => output(OutputCommand::DisplayRate(me)),
            ShowRate => output(OutputCommand::ShowRate(me)),
            action => Err(format!("{:?} needs a DSK (\"dsk\")", action)),
        }
    }

    /// The command for a DSK (the act names one: "dsk"), as it is now (`view`).
    fn dsk_command(&self, view: &DskView) -> Result<DskCommand, String> {
        use Action::*;
        Ok(match self.action {
            DskArm => view.arm(self.scene()?),
            DskAuto => view.auto(),
            DskRateUp => DskCommand::RateUp,
            DskRateDown => DskCommand::RateDown,
            action => return Err(format!("{:?} is no DSK action", action)),
        })
    }

    /// The scene it names ("id").
    fn scene(&self) -> Result<SceneId, String> {
        self.id.clone().map(SceneId).ok_or(format!("{:?}: which scene (\"id\")?", self.action))
    }
}

/// ME `me` as Operate saw it.
fn me_view(snapshot: &Snapshot, me: MeId) -> Result<&MeView, String> {
    snapshot.mes.get(me.index()).map(|m| &*m.view).ok_or(format!("there is no ME {}", me.index() + 1))
}
