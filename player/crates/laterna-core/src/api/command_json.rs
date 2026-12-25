//! `Command`'s JSON: one object, its target first, then what to do (`"do"`) and its values:
//!
//! ```text
//!   {"me": 0, "do": "cue", "scene": "led/x"}                          an ME          MeCommand
//!   {"me": 0, "dsk": 1, "do": "arm", "scene": "lt/a", "armed": true}  one of its DSKs DskCommand
//!   {"scene": "led/x", "do": "setValue", "name": "speed", "value": 0.5}  a scene     SceneCommand
//!   {"timeline": "shows/a", "do": "seek", "at": 60.0}                a timeline  TimelineCommand
//!   {"do": "chooseSong", "song": 3}                                    the music     MusicCommand
//!   {"do": "showWindow", "me": 0, "open": true}                        the outputs   OutputCommand
//!   {"do": "tap"}                                                      the tempo     BeatCommand
//!   {"do": "select", "scene": "led/x"}                                 the settings  SettingsCommand
//!   {"do": "rescan"}                                                   the show      ShowCommand
//! ```
//!
//! Each family is an enum tagged by "do"; a name belongs to one family only (the DSK's and the timeline's, picked by "dsk" and "timeline", aside), so
//! "do" says which family reads the rest.

use serde::de::value::MapDeserializer;
use serde::de::{DeserializeOwned, Error as _};
use serde::ser::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{json, Map, Value};

use crate::api::command::{BeatCommand, Command, OutputCommand, ShowCommand};
use crate::show::state::SettingsCommand;
use laterna_show_mixing::MeCommand;
use laterna_show_music::MusicCommand;

impl Serialize for Command {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let fields = match self {
            Command::Me(me, MeCommand::Dsk { dsk, command }) => with_target(&[("me", json!(me)), ("dsk", json!(dsk))], command),
            Command::Me(me, command) => with_target(&[("me", json!(me))], command),
            Command::Scene(scene, command) => with_target(&[("scene", json!(scene))], command),
            Command::Timeline(scene, command) => with_target(&[("timeline", json!(scene))], command),
            Command::Music(command) => with_target(&[], command),
            Command::Outputs(command) => with_target(&[], command),
            Command::Show(ShowCommand::Beat(command)) => with_target(&[], command),
            Command::Show(ShowCommand::Settings(command)) => with_target(&[], command),
            Command::Show(command) => with_target(&[], command),
        };
        fields.map_err(S::Error::custom)?.serialize(s)
    }
}

/// `command`'s fields (with "do") after its target's.
fn with_target(target: &[(&str, Value)], command: &impl Serialize) -> Result<Map<String, Value>, serde_json::Error> {
    let Value::Object(fields) = serde_json::to_value(command)? else { return Err(serde::ser::Error::custom("a command is an object")) };
    Ok(target.iter().map(|(key, value)| (key.to_string(), value.clone())).chain(fields).collect())
}

impl<'de> Deserialize<'de> for Command {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Command, D::Error> {
        let v = Value::deserialize(d)?;
        let what = v.get("do").and_then(Value::as_str).ok_or_else(|| D::Error::custom("a command needs \"do\""))?;
        let wrong = |e: serde_json::Error| D::Error::custom(format!("{}: {}", what, e));
        if v.get("dsk").is_some() {
            let command = serde_json::from_value(v.clone()).map_err(wrong)?;
            return Ok(Command::Me(target(&v, "me")?, MeCommand::Dsk { dsk: target(&v, "dsk")?, command }));
        }
        if v.get("timeline").is_some() {
            let command = serde_json::from_value(v.clone()).map_err(wrong)?;
            return Ok(Command::Timeline(target(&v, "timeline")?, command));
        }
        if let Some(command) = family::<MeCommand>(&v) {
            return Ok(Command::Me(target(&v, "me")?, command.map_err(wrong)?));
        }
        if let Some(command) = family(&v) {
            return Ok(Command::Scene(target(&v, "scene")?, command.map_err(wrong)?));
        }
        if let Some(command) = family::<MusicCommand>(&v) {
            return Ok(Command::Music(command.map_err(wrong)?));
        }
        if let Some(command) = family::<OutputCommand>(&v) {
            return Ok(Command::Outputs(command.map_err(wrong)?));
        }
        if let Some(command) = family::<BeatCommand>(&v) {
            return Ok(Command::Show(ShowCommand::Beat(command.map_err(wrong)?)));
        }
        if let Some(command) = family::<SettingsCommand>(&v) {
            return Ok(Command::Show(ShowCommand::Settings(command.map_err(wrong)?)));
        }
        match family::<ShowCommand>(&v) {
            Some(command) => Ok(Command::Show(command.map_err(wrong)?)),
            None => Err(D::Error::custom(format!("there is no command \"{}\"", what))),
        }
    }
}

/// The target `key` of command `v` (`{"me": 0, …}`).
fn target<T: DeserializeOwned, E: serde::de::Error>(v: &Value, key: &str) -> Result<T, E> {
    let what = v["do"].as_str().unwrap_or_default();
    match v.get(key) {
        Some(t) => T::deserialize(t).map_err(|e| E::custom(format!("{}: \"{}\": {}", what, key, e))),
        None => Err(E::custom(format!("{}: which {}? (\"{}\")", what, key, key))),
    }
}

/// `v` as a command of family `T`, if "do" is one of its names (None: another family's).
fn family<T: DeserializeOwned>(v: &Value) -> Option<Result<T, serde_json::Error>> {
    let what = v["do"].as_str().unwrap_or_default();
    names::<T>().contains(&what).then(|| T::deserialize(v))
}

/// The names of family `T`'s commands ("do"), as serde has them: asked for a command without a name, it lists them.
fn names<T: DeserializeOwned>() -> &'static [&'static str] {
    T::deserialize(MapDeserializer::<_, Names>::new([("do", "")].into_iter())).err().map_or(&[], |Names(names)| names)
}

/// An error of serde's that keeps only the names it expected instead of an unknown one.
#[derive(Debug, thiserror::Error)]
#[error("one of {0:?}")]
struct Names(&'static [&'static str]);

impl serde::de::Error for Names {
    fn custom<T: std::fmt::Display>(_: T) -> Names {
        Names(&[])
    }

    fn unknown_variant(_: &str, expected: &'static [&'static str]) -> Names {
        Names(expected)
    }
}

#[cfg(feature = "ts")]
use laterna_show_mixing::DskCommand;
#[cfg(feature = "ts")]
use laterna_show_timeline::TimelineCommand;
#[cfg(feature = "ts")]
use crate::api::command::SceneCommand;
#[cfg(feature = "ts")]
use laterna_show_types::ids::{DskId, MeId, SceneId};

/// The TypeScript type of `Command`'s JSON (only for the bindings).
#[cfg(feature = "ts")]
#[derive(ts_rs::TS)]
#[ts(rename = "Command", untagged)]
pub enum CommandJson {
    Dsk {
        me: MeId,
        dsk: DskId,
        #[ts(flatten)]
        command: DskCommand,
    },
    Me {
        me: MeId,
        #[ts(flatten)]
        command: MeCommand,
    },
    Scene {
        scene: SceneId,
        #[ts(flatten)]
        command: SceneCommand,
    },
    Timeline {
        timeline: SceneId,
        #[ts(flatten)]
        command: TimelineCommand,
    },
    Music(MusicCommand),
    Outputs(OutputCommand),
    Beat(BeatCommand),
    Settings(SettingsCommand),
    Show(ShowCommand),
}

#[cfg(test)]
mod tests;
