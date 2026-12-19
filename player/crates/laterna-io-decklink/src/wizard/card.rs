//! The card as the driver (or a simulated card) describes it: its devices, their profiles and output modes.

use crate::ffi;

use super::model::connectors;
use super::sim::{sim_describe, SIM_MODES};

#[derive(Clone, Debug)]
pub(super) struct Device {
    pub(super) index: usize,
    pub(super) name: String,
    pub(super) model: String,
    pub(super) duplex: String,
    pub(super) profile: String,
    pub(super) ext_key: bool,
    pub(super) playback: bool,
    pub(super) profiles: Vec<(String, bool)>,
    /// SDI connector numbers (first = fill, second = key with the keyer), when known for the model
    pub(super) connectors: Option<Vec<u32>>,
}

/// Where the configuration comes from: the driver, or a simulated card for trying the wizard without hardware.
pub(super) enum Card {
    Driver,
    Sim { profile: String, empty: bool },
}

impl Card {
    pub(super) fn devices(&self) -> Vec<Device> {
        let text = match self {
            Card::Driver => ffi::describe(),
            Card::Sim { empty: true, .. } => String::new(),
            Card::Sim { profile, .. } => sim_describe(profile),
        };
        let mut devices = parse_describe(&text);
        let n = devices.len();
        for d in devices.iter_mut() {
            d.connectors = connectors(d, n);
        }
        devices
    }

    /// the card's configuration now
    pub(super) fn profile(&self) -> Option<String> {
        self.devices().first().map(|d| d.profile.clone())
    }

    pub(super) fn set_profile(&mut self, device: &Device, id: &str) -> Result<(), String> {
        match self {
            Card::Sim { profile, .. } => {
                *profile = id.to_string();
                Ok(())
            }
            Card::Driver => ffi::set_profile(device.index, id),
        }
    }

    /// The device's output modes: (name, keyer possible = the card takes BGRA in this mode).
    pub(super) fn modes(&self, device: &Device) -> Vec<(String, bool)> {
        let text = match self {
            Card::Sim { .. } => SIM_MODES.to_string(),
            Card::Driver => crate::list(),
        };
        let mut listed = None;
        let mut out = vec![];
        for line in text.lines() {
            if !line.starts_with(' ') {
                listed = line.split_once(':').and_then(|(i, _)| i.parse::<usize>().ok());
            } else if (listed == Some(device.index) || matches!(self, Card::Sim { .. })) && line.len() > 18 && !line.contains("not supported") {
                // "    %-14s %-4s ...": the name may contain a space ("625i50 PAL")
                out.push((line[4..18].trim().to_string(), !line.contains("YUV only")));
            }
        }
        out
    }
}

pub(super) fn parse_describe(text: &str) -> Vec<Device> {
    let mut devices: Vec<Device> = vec![];
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        match fields.first() {
            Some(&"device") if fields.len() >= 12 => devices.push(Device {
                index: fields[1].parse().unwrap_or(0),
                name: fields[2].into(),
                model: fields[3].into(),
                duplex: fields[6].into(),
                profile: fields[7].into(),
                ext_key: fields[8] == "1",
                playback: fields[10] == "1",
                profiles: vec![],
                connectors: None,
            }),
            Some(&"profile") if fields.len() >= 4 => {
                if let Some(d) = devices.iter_mut().find(|d| d.index.to_string() == fields[1]) {
                    d.profiles.push((fields[2].into(), fields[3] == "1"));
                }
            }
            _ => {}
        }
    }
    devices
}
