//! Operate's messages (its socket, or POST /api/message) and what each becomes.

use laterna_core::api::command::{BankId, Command, DskCommand, DskId, MeCommand, MeId, OutputCommand, PresetSlot, SceneId, ShowCommand, ValueCommand, WindowCommand};
use laterna_core::api::snapshot::{ParamValue, Snapshot};
use laterna_core::show::config::MeName;
use laterna_core::show::settings::{AlwaysOnTop, EditorReload};
use laterna_core::show::state::{Follow, Layout, Role};
use serde::Deserialize;
use serde_json::Value;
use ts_rs::TS;

use super::beat::BeatMessage;

/// One message: `{"act": …}`, `{"layout": …}`, `{"param": …}`, … (one key, its name in camelCase).
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Message {
    Act(Act),
    /// the layout from now on (order, rows, caps, scales, banks, names)
    Layout(Layout),
    /// a control's value
    Param(ParamMessage),
    /// a colour's hue fader
    Hue(HueMessage),
    /// what a value follows from now on (null: it is fixed)
    Anim(AnimMessage),
    /// the button over a fader: fixed, the beat, the sound, fixed again
    Follow(ControlName),
    Preset(PresetMessage),
    /// every value of the scene back to its default
    Reset(String),
    /// new floats, colours and points within their ranges
    Randomize(String),
    Beat(BeatMessage),
    /// the SEL scene (null: none)
    Sel(Option<String>),
    /// the bank an ME shows
    Bank(BankMessage),
    Role(RoleMessage),
    /// the multiview window above other windows, or not
    AlwaysOnTop(AlwaysOnTop),
    /// a scene saved in the editor reloads on preview only, or on program too
    EditorReload(EditorReload),
}

/// What Operate's buttons and keys do: an action on ME `me` (null: the active one), for scene `id`, DSK `dsk`
/// (0..), with a number `value` (brightness 0..1, automix beats).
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
    Automix,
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
pub struct AnimMessage {
    pub id: String,
    pub name: String,
    #[serde(default)]
    #[ts(as = "Option<Follow>")]
    pub anim: Value,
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

#[derive(Deserialize, TS)]
pub struct RoleMessage {
    pub id: String,
    pub role: Role,
}

impl Message {
    /// The command. `snapshot`: the show as Operate saw it (the toggles, the active ME, the MEs' names).
    pub fn command(self, snapshot: &Snapshot) -> Result<Command, String> {
        let values = |id: String, command| Ok(Command::Values(SceneId(id), command));
        let show = |command| Ok(Command::Show(command));
        match self {
            Message::Act(act) => act.command(snapshot),
            Message::Layout(layout) => show(ShowCommand::Layout(layout)),
            Message::Param(param) => {
                let value = ParamValue::from_json(&param.value).map_err(|e| format!("{}: {}", param.name, e))?;
                values(param.id, ValueCommand::Set { name: param.name, value })
            }
            Message::Hue(hue) => values(hue.id, ValueCommand::Hue { name: hue.name, pos: hue.pos }),
            Message::Anim(anim) => {
                let follow = if anim.anim.is_null() { None } else { Some(Follow::from_json(&anim.anim).map_err(|e| format!("{}: {}", anim.name, e))?) };
                values(anim.id, ValueCommand::Follow { name: anim.name, follow })
            }
            Message::Follow(next) => values(next.id, ValueCommand::NextFollow { name: next.name }),
            Message::Preset(preset) => {
                let command = if let PresetOp::Store = preset.op { ValueCommand::StorePreset(preset.slot) } else { ValueCommand::RecallPreset(preset.slot) };
                values(preset.id, command)
            }
            Message::Reset(id) => values(id, ValueCommand::Reset),
            Message::Randomize(id) => values(id, ValueCommand::Randomize),
            Message::Beat(beat) => show(ShowCommand::Beat(beat.into())),
            Message::Sel(id) => show(ShowCommand::Select(id.map(SceneId))),
            Message::Bank(bank) => {
                let me = snapshot.mes.iter().position(|me| me.name == bank.me.as_str()).ok_or("bank {me, n}: no such ME")?;
                show(ShowCommand::Bank(MeId(me), bank.n))
            }
            Message::Role(role) => show(ShowCommand::Role(SceneId(role.id), role.role)),
            Message::AlwaysOnTop(on_top) => Ok(Command::Outputs(OutputCommand::SetAlwaysOnTop(on_top))),
            Message::EditorReload(reload) => show(ShowCommand::SetEditorReload(reload)),
        }
    }
}

impl Act {
    /// The command. `snapshot`: the show as Operate saw it (the toggles, the active ME).
    pub fn command(self, snapshot: &Snapshot) -> Result<Command, String> {
        use Action::*;
        let me = self.me.unwrap_or(snapshot.active_me);
        if let Some(dsk) = self.dsk {
            return Ok(Command::Me(me, MeCommand::Dsk(dsk, self.dsk_command()?)));
        }
        let on = |command| Ok(Command::Me(me, command));
        let output = |command| Ok(Command::Outputs(command));
        match self.action {
            Cue => on(MeCommand::Cue(self.scene()?)),
            Program => on(MeCommand::Program(self.scene()?)),
            Cut => on(MeCommand::Cut),
            Auto => on(MeCommand::Auto),
            Ftb => on(MeCommand::Ftb),
            RateUp => on(MeCommand::RateUp),
            RateDown => on(MeCommand::RateDown),
            Brightness => on(MeCommand::Brightness(laterna_core::show::brightness::Brightness::new(self.value.ok_or("brightness needs a value")? as f32))),
            Automix => on(MeCommand::Automix(self.value.map(|v| v.clamp(0.0, 256.0) as u16))),
            Me => Ok(Command::Show(ShowCommand::ActiveMe(me))),
            Rescan => Ok(Command::Show(ShowCommand::Rescan)),
            Output => output(OutputCommand::Window(me, WindowCommand::Toggle)),
            Fullscreen => output(OutputCommand::Window(me, WindowCommand::Fullscreen)),
            DisplayRate => output(OutputCommand::DisplayRate(me)),
            ShowRate => output(OutputCommand::ShowRate(me)),
            action => Err(format!("{:?} needs a DSK (\"dsk\")", action)),
        }
    }

    /// The command for a DSK (the act names one: "dsk").
    fn dsk_command(&self) -> Result<DskCommand, String> {
        use Action::*;
        Ok(match self.action {
            DskArm => DskCommand::Arm(self.scene()?),
            DskAuto => DskCommand::Auto,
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
