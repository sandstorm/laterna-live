//! What is installed: the driver's version, the devices and their output modes.

use crate::ffi;

/// The installed Desktop Video driver's API version, None without a driver.
pub fn driver_version() -> Option<String> {
    Some(ffi::driver_version()).filter(|version| !version.is_empty())
}

/// Devices and their output modes, as text: a line "<index>: <name>" per device, its modes indented below.
pub fn list() -> String {
    ffi::list()
}

/// "<device>:<mode>" for every device and output mode (shell completion of --decklink).
pub fn specs() -> Vec<String> {
    let mut out = vec![];
    let mut device = None;
    for line in list().lines() {
        let is_device = !line.starts_with(' ');
        if let Some((index, _)) = line.split_once(": ").filter(|_| is_device) {
            device = Some(index.to_string());
        } else if let (Some(device), Some(mode)) = (&device, line.split_whitespace().next()) {
            out.push(format!("{}:{}", device, mode));
        }
    }
    out
}
