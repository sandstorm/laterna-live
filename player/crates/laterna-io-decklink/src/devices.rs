//! What is installed: the driver's version, the devices and their output modes.

use std::fmt::{Display, Formatter};

use crate::ffi;

/// The installed Desktop Video driver's API version, None without a driver.
pub fn driver_version() -> Option<String> {
    Some(ffi::driver_version()).filter(|version| !version.is_empty())
}

/// A device and its output modes. As text (`Display`): a line "<index>: <label>", its modes indented below.
#[derive(Clone, PartialEq, Debug)]
pub struct Device {
    pub index: usize,
    /// what the driver calls it
    pub name: String,
    /// it can send
    pub output: bool,
    pub external_keying: bool,
    pub internal_keying: bool,
    pub modes: Vec<Mode>,
}

/// An output mode of a device.
#[derive(Clone, PartialEq, Debug)]
pub struct Mode {
    /// the driver's, e.g. "1080p50" or "625i50 PAL"
    pub name: String,
    /// its four-character code
    pub code: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub pixels: Pixels,
}

/// What the card takes in a mode.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pixels {
    /// with alpha: the keyers work
    Bgra,
    /// no alpha: no keying
    Yuv,
    /// nothing: the mode is not supported
    None,
}

/// The devices there are, with their modes (none without the driver).
pub fn devices() -> Vec<Device> {
    parse(&ffi::list())
}

impl Device {
    /// Its name and what it can do beyond sending a picture.
    pub fn label(&self) -> String {
        let more = [(!self.output, "  (no output)"), (self.external_keying, "  [external keying]"), (self.internal_keying, "  [internal keying]")];
        more.iter().filter(|(is, _)| *is).fold(self.name.clone(), |label, (_, text)| label + text)
    }
}

impl Mode {
    /// The mode as a spec names it: "625i50" of "625i50 PAL".
    pub fn in_spec(&self) -> &str {
        self.name.split_whitespace().next().unwrap_or_default()
    }
}

impl Display for Device {
    fn fmt(&self, f: &mut Formatter) -> std::fmt::Result {
        writeln!(f, "{}: {}", self.index, self.label())?;
        self.modes.iter().try_for_each(|mode| writeln!(f, "    {}", mode))
    }
}

impl Display for Mode {
    fn fmt(&self, f: &mut Formatter) -> std::fmt::Result {
        let pixels = match self.pixels {
            Pixels::Bgra => "",
            Pixels::Yuv => "  (YUV only: no keying)",
            Pixels::None => "  (not supported)",
        };
        write!(f, "{:<14} {:<4} {:>5}x{:<5} {:>8.3} fps{}", self.name, self.code, self.width, self.height, self.fps, pixels)
    }
}

/// The shim's lines (`cn_dl_list`); one it does not know is left out.
pub(crate) fn parse(lines: &str) -> Vec<Device> {
    let mut devices: Vec<Device> = vec![];
    for line in lines.lines() {
        match line.split('\t').collect::<Vec<_>>()[..] {
            ["device", index, name, output, external, internal] => {
                let Ok(index) = index.parse() else { continue };
                devices.push(Device { index, name: name.into(), output: output == "1", external_keying: external == "1", internal_keying: internal == "1", modes: vec![] });
            }
            ["mode", name, code, width, height, duration, scale, pixels] => {
                let number = |text: &str| text.parse::<u32>().unwrap_or(0);
                let (duration, scale) = (number(duration), number(scale));
                let fps = if duration > 0 { scale as f64 / duration as f64 } else { 0.0 };
                let pixels = match pixels {
                    "bgra" => Pixels::Bgra,
                    "yuv" => Pixels::Yuv,
                    _ => Pixels::None,
                };
                let mode = Mode { name: name.into(), code: code.into(), width: number(width), height: number(height), fps, pixels };
                if let Some(device) = devices.last_mut() {
                    device.modes.push(mode);
                }
            }
            _ => {}
        }
    }
    devices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_and_modes() {
        let lines = "device\t0\tDeckLink Duo (1)\t1\t1\t0\nmode\t625i50 PAL\tpal \t720\t576\t1000\t25000\tbgra\nmode\t1080p59.94\tHp59\t1920\t1080\t1001\t60000\tyuv\ndevice\t1\tDeckLink Duo (3)\t0\t0\t0\n";
        let devices = parse(lines);
        assert_eq!(devices.iter().map(|device| (device.index, device.modes.len())).collect::<Vec<_>>(), [(0, 2), (1, 0)]);
        assert_eq!(devices[0].modes.iter().map(Mode::in_spec).collect::<Vec<_>>(), ["625i50", "1080p59.94"]);
        let text = "0: DeckLink Duo (1)  [external keying]\n    625i50 PAL     pal    720x576     25.000 fps\n    1080p59.94     Hp59  1920x1080    59.940 fps  (YUV only: no keying)\n";
        assert_eq!(devices[0].to_string(), text);
        assert_eq!(devices[1].to_string(), "1: DeckLink Duo (3)  (no output)\n");
        assert!(parse("").is_empty());
    }
}
