//! The Speed Editor over USB or Bluetooth HID: found, opened once and kept, logged in (`auth`), read, lit. Nothing of the show.

use std::time::{Duration, Instant};

use hidapi::{BusType, DeviceInfo, HidApi, HidDevice};
use laterna_core::api::speed_editor::{SpeedEditorKey, SpeedEditorLink, SpeedEditorWheel};

use crate::auth;
use crate::report::{self, Report};

const VENDOR: u16 = 0x1edb;
const PRODUCT: u16 = 0xda0e;
/// The feature report of the login.
const LOGIN: u8 = 6;
/// It logs in again this long before its login runs out.
const MARGIN: Duration = Duration::from_secs(60);

/// Whether a Speed Editor is there, plugged in or paired over Bluetooth, as the system lists its HID devices (listing opens none of them).
pub struct Finder(HidApi);

impl Finder {
    pub fn new() -> Result<Finder, String> {
        HidApi::new().map(Finder).map_err(|e| e.to_string())
    }

    /// Looks again; the device's path and link (None: none is there). With a cable and Bluetooth at once, the cable.
    pub fn look(&mut self) -> Option<(std::ffi::CString, SpeedEditorLink)> {
        if let Err(e) = self.0.refresh_devices() {
            log::warn!("speed editor: {}", e);
        }
        let found = self.0.device_list().filter(|d| is_speed_editor(d)).map(|d| (d.path().to_owned(), link_of(d.bus_type())));
        found.min_by_key(|(_, link)| *link != SpeedEditorLink::Usb)
    }

    pub fn open(&self, path: &std::ffi::CStr, link: SpeedEditorLink) -> Result<Device, String> {
        let hid = self.0.open_path(path).map_err(|e| e.to_string())?;
        let name = hid.get_product_string().ok().flatten().unwrap_or_else(|| "Speed Editor".into());
        let mut device = Device { hid, name, link, login_until: Instant::now(), lit: None, wheel: SpeedEditorWheel::Relative };
        device.log_in()?;
        device.write(&report::wheel_mode(device.wheel))?;
        Ok(device)
    }
}

/// Its vendor, and its product number or name: over Bluetooth the system may give another product number than over USB.
fn is_speed_editor(d: &DeviceInfo) -> bool {
    d.vendor_id() == VENDOR && (d.product_id() == PRODUCT || d.product_string().is_some_and(|name| name.to_lowercase().contains("speed editor")))
}

fn link_of(bus: BusType) -> SpeedEditorLink {
    match bus {
        BusType::Bluetooth => SpeedEditorLink::Bluetooth,
        _ => SpeedEditorLink::Usb,
    }
}

/// An opened Speed Editor.
pub struct Device {
    hid: HidDevice,
    name: String,
    link: SpeedEditorLink,
    login_until: Instant,
    /// the keys lit (None: not known; sent with the next `light`)
    lit: Option<Vec<SpeedEditorKey>>,
    /// how its wheel reports
    wheel: SpeedEditorWheel,
}

impl Device {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn link(&self) -> SpeedEditorLink {
        self.link
    }

    /// The next report, waiting for it at most `wait` (None: none came). Logs in again when it is time. Err: the device is gone.
    pub fn read(&mut self, wait: Duration) -> Result<Option<Report>, String> {
        if Instant::now() + MARGIN >= self.login_until {
            self.log_in()?;
        }
        let mut buf = [0u8; 64];
        let n = self.hid.read_timeout(&mut buf, wait.as_millis() as i32).map_err(|e| e.to_string())?;
        Ok(report::parse(&buf[..n]))
    }

    /// Lights `keys` (only when they differ from those lit).
    pub fn light(&mut self, keys: &[SpeedEditorKey]) -> Result<(), String> {
        if self.lit.as_deref() == Some(keys) {
            return Ok(());
        }
        for bytes in report::lights(keys) {
            self.write(&bytes)?;
        }
        self.lit = Some(keys.to_vec());
        Ok(())
    }

    pub fn wheel(&self) -> SpeedEditorWheel {
        self.wheel
    }

    /// Makes the wheel report as `wheel` says (when it does not already); absolute: from 0 where it stands now.
    pub fn set_wheel(&mut self, wheel: SpeedEditorWheel) -> Result<(), String> {
        if wheel != self.wheel {
            self.write(&report::wheel_mode(wheel))?;
            self.wheel = wheel;
        }
        Ok(())
    }

    /// The login: the device's challenge answered (bmd.py's `authenticate`). It says how long the login holds.
    fn log_in(&mut self) -> Result<(), String> {
        let step = |what: &str| format!("speed editor: login: {}", what);
        self.feature(&[LOGIN, 0, 0, 0, 0, 0, 0, 0, 0, 0])?;
        let challenge = self.read_login(0).ok_or_else(|| step("no challenge"))?;
        // (its own challenge to the computer; the answer is not checked)
        self.feature(&[LOGIN, 1, 0, 0, 0, 0, 0, 0, 0, 0])?;
        self.read_login(2).ok_or_else(|| step("no answer"))?;
        let mut answer = vec![LOGIN, 3];
        answer.extend(auth::response(challenge).to_le_bytes());
        self.feature(&answer)?;
        let status = self.read_login(4).ok_or_else(|| step("refused"))?;
        let seconds = (status & 0xffff).max(60);
        self.login_until = Instant::now() + Duration::from_secs(seconds);
        log::debug!("speed editor: logged in for {} s", seconds);
        Ok(())
    }

    /// The login's report of step `step`: its 8 bytes as a number.
    fn read_login(&self, step: u8) -> Option<u64> {
        let mut buf = [0u8; 10];
        buf[0] = LOGIN;
        let n = self.hid.get_feature_report(&mut buf).ok()?;
        // (bytes the system did not fill stay 0)
        (n >= 2 && buf[..2] == [LOGIN, step]).then(|| u64::from_le_bytes(buf[2..10].try_into().unwrap_or_default()))
    }

    fn feature(&self, bytes: &[u8]) -> Result<(), String> {
        self.hid.send_feature_report(bytes).map_err(|e| format!("speed editor: {}", e))
    }

    fn write(&self, bytes: &[u8]) -> Result<(), String> {
        self.hid.write(bytes).map(|_| ()).map_err(|e| format!("speed editor: {}", e))
    }
}
