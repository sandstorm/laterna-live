//! `SoundOutputs`: where the show's songs are heard: outputs with names ("PA L", "Click"), each one channel of a sound
//! device, and which channel of a file goes to which of them. An output is the show's (`SoundRole::Pa`) or the editor's
//! (`SoundRole::Monitor`): the one never hears what goes to the other.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// An output's number, its own within the show: songs name it, so that it can be renamed.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SoundOutputId(pub u32);

/// What an output is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum SoundRole {
    /// the show's sound: timelines, the music player, the test sound
    #[default]
    Pa,
    /// the timeline open in the Timelines editor, while it plays and while it is scrubbed; nothing of the show
    Monitor,
}

/// One channel of a sound device, by a name of its own.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SoundOutput {
    pub id: SoundOutputId,
    pub name: String,
    /// the device's name ("": the system's output)
    #[serde(default)]
    pub device: String,
    /// the device's channel, from 1 on
    pub channel: u16,
    /// dB (0: as in the file)
    #[serde(default)]
    pub level: f64,
    /// what it carries (an output of a file from before roles: the show's)
    #[serde(default)]
    pub role: SoundRole,
}

/// The show's sound outputs. JSON: `{"outputs": [{"id": 1, "name": "PA L", "device": "Fireface", "channel": 1, "level":
/// -3.0, "role": "pa"}], "delay": 40.0}`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SoundOutputs {
    pub outputs: Vec<SoundOutput>,
    /// how much later the show's sound is heard than the show clock says, in milliseconds: a picture needs a few frames to the
    /// wall (below 0: earlier). Not the monitor's: it goes with the editor's playhead
    #[serde(default)]
    pub delay: f64,
}

/// Per channel of a file, the outputs it is heard on.
pub type ChannelOutputs = Vec<Vec<SoundOutputId>>;

/// dB
const LEVEL: std::ops::RangeInclusive<f64> = -60.0..=12.0;
/// milliseconds
const DELAY: std::ops::RangeInclusive<f64> = -500.0..=1000.0;
const CHANNELS: std::ops::RangeInclusive<u16> = 1..=64;

impl Default for SoundOutputs {
    /// Left and right of the system's output.
    fn default() -> SoundOutputs {
        let output = |id: u16, name: &str| SoundOutput { id: SoundOutputId(id as u32), name: name.into(), device: String::new(), channel: id, level: 0.0, role: SoundRole::Pa };
        SoundOutputs { outputs: vec![output(1, "Left"), output(2, "Right")], delay: 0.0 }
    }
}

impl SoundOutput {
    /// What a sample is multiplied with.
    pub fn gain(&self) -> f32 {
        10f64.powf(self.level / 20.0) as f32
    }
}

impl SoundOutputs {
    pub fn find(&self, id: SoundOutputId) -> Option<&SoundOutput> {
        self.outputs.iter().find(|output| output.id == id)
    }

    /// The outputs of `role`, in order.
    pub fn of_role(&self, role: SoundRole) -> impl Iterator<Item = &SoundOutput> {
        self.outputs.iter().filter(move |output| output.role == role)
    }

    /// The show's output `id` (None: there is none, or it is a monitor).
    pub fn find_pa(&self, id: SoundOutputId) -> Option<&SoundOutput> {
        self.find(id).filter(|output| output.role == SoundRole::Pa)
    }

    /// Where a file with `channels` channels is heard if nobody chose: one channel on the first two of the show's outputs,
    /// else each on the output at its place (a channel without one is not heard).
    pub fn usual(&self, channels: usize) -> ChannelOutputs {
        let pa: Vec<_> = self.of_role(SoundRole::Pa).collect();
        let at = |i: usize| pa.get(i).map(|output| output.id);
        match channels {
            1 => vec![[at(0), at(1)].into_iter().flatten().collect()],
            _ => (0..channels).map(|i| at(i).into_iter().collect()).collect(),
        }
    }

    /// Where a file with `channels` channels is heard, as `chosen` for the song (None: as usual); outputs that are gone,
    /// or monitors now, are left out.
    pub fn of(&self, channels: usize, chosen: Option<&ChannelOutputs>) -> ChannelOutputs {
        let Some(chosen) = chosen else { return self.usual(channels) };
        let there = |outputs: &Vec<SoundOutputId>| outputs.iter().copied().filter(|id| self.find_pa(*id).is_some()).collect();
        (0..channels).map(|i| chosen.get(i).map(there).unwrap_or_default()).collect()
    }

    /// Only what makes sense: every number once, levels, channels and the delay within their ranges.
    pub fn cleaned(self) -> SoundOutputs {
        let mut ids = BTreeSet::new();
        let finite = |value: f64| if value.is_finite() { value } else { 0.0 };
        let outputs = self.outputs.into_iter().filter(|output| ids.insert(output.id)).map(|output| SoundOutput {
            name: output.name.trim().chars().take(40).collect(),
            channel: output.channel.clamp(*CHANNELS.start(), *CHANNELS.end()),
            level: finite(output.level).clamp(*LEVEL.start(), *LEVEL.end()),
            ..output
        });
        SoundOutputs { outputs: outputs.collect(), delay: finite(self.delay).clamp(*DELAY.start(), *DELAY.end()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn three() -> SoundOutputs {
        serde_json::from_value(json!({"outputs": [
            {"id": 1, "name": "PA L", "device": "Fireface", "channel": 3},
            {"id": 2, "name": "PA R", "device": "Fireface", "channel": 4, "level": -6.0},
            {"id": 7, "name": "Click", "device": "Fireface", "channel": 8}]}))
        .unwrap()
    }

    fn ids(channels: ChannelOutputs) -> Vec<Vec<u32>> {
        channels.into_iter().map(|outputs| outputs.into_iter().map(|id| id.0).collect()).collect()
    }

    #[test]
    fn channels_to_outputs() {
        let outputs = three();
        assert_eq!(ids(outputs.usual(1)), [vec![1, 2]], "one channel: both sides");
        assert_eq!(ids(outputs.usual(2)), [[1], [2]]);
        assert_eq!(ids(outputs.usual(4)), [vec![1], vec![2], vec![7], vec![]], "the fourth has no output: it is mixed into none");
        let chosen = [vec![7], vec![1, 9]].map(|ids| ids.into_iter().map(SoundOutputId).collect()).to_vec();
        assert_eq!(ids(outputs.of(3, Some(&chosen))), [vec![7], vec![1], vec![]], "output 9 is gone, the third channel was not chosen");
    }

    #[test]
    fn monitors_hear_nothing_of_the_show() {
        let mut outputs = three();
        outputs.outputs[0].role = SoundRole::Monitor;
        assert_eq!(ids(outputs.usual(2)), [[2], [7]], "the first two of the show's");
        assert_eq!(ids(outputs.usual(1)), [vec![2, 7]]);
        let chosen = [vec![1, 2]].map(|ids| ids.into_iter().map(SoundOutputId).collect()).to_vec();
        assert_eq!(ids(outputs.of(1, Some(&chosen))), [vec![2]], "chosen before it was a monitor");
        assert_eq!(outputs.of_role(SoundRole::Monitor).map(|output| output.id.0).collect::<Vec<_>>(), [1]);
    }

    #[test]
    fn roles_in_json() {
        assert!(three().outputs.iter().all(|output| output.role == SoundRole::Pa), "files from before roles: the show's");
        let mut outputs = three();
        outputs.outputs[2].role = SoundRole::Monitor;
        let json = serde_json::to_value(&outputs).unwrap();
        assert_eq!(json["outputs"][2]["role"], "monitor");
        assert_eq!(json["outputs"][0]["role"], "pa");
        assert_eq!(serde_json::from_value::<SoundOutputs>(json).unwrap(), outputs);
    }

    #[test]
    fn cleaned() {
        let mut outputs = three();
        outputs.outputs[2].id = SoundOutputId(1);
        outputs.outputs[0].channel = 0;
        outputs.outputs[1].level = 99.0;
        outputs.delay = f64::NAN;
        let cleaned = outputs.cleaned();
        assert_eq!((cleaned.outputs.len(), cleaned.outputs[0].channel, cleaned.outputs[1].level, cleaned.delay), (2, 1, 12.0, 0.0));
        assert!((three().outputs[1].gain() - 0.501).abs() < 0.001);
    }
}
