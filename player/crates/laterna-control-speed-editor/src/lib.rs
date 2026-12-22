//! The Blackmagic DaVinci Resolve Speed Editor as the Timelines editor's keyboard.
//!
//! `device` talks to it (USB HID, its login in `auth`), `report` reads and writes its reports. This file connects them to the show:
//! what it reports goes to the snapshot (`InternalCommand::SpeedEditor`), where the page with the Timelines screen reads it; the
//! lights that page asks for (`Snapshot::speed_editor`) go to the device. The show itself does nothing with the keys.

mod auth;
pub mod device;
pub mod report;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use laterna_core::api::command::InternalCommand;
use laterna_core::api::handle::SwitcherHandle;
use laterna_core::api::speed_editor::{SpeedEditorBattery, SpeedEditorInput, SpeedEditorWheel};

use device::{Device, Finder};
use report::Report;

/// How often it looks whether the device came, while it is not there.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How long a read waits: what came meanwhile goes to the show together.
const STEP: Duration = Duration::from_millis(15);

/// The running Speed Editor: stops (and darkens the device) when dropped.
pub struct SpeedEditorThread {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for SpeedEditorThread {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Looks for the device (now and every two seconds while it is not there) and runs it.
pub fn start(show: SwitcherHandle) -> SpeedEditorThread {
    let stop = Arc::new(AtomicBool::new(false));
    let stop_seen = stop.clone();
    let thread = std::thread::Builder::new()
        .name("speed-editor".into())
        .spawn(move || run(&show, &stop_seen))
        .expect("speed editor thread");
    SpeedEditorThread { stop, thread: Some(thread) }
}

fn run(show: &SwitcherHandle, stop: &AtomicBool) {
    let mut finder = match Finder::new() {
        Ok(finder) => finder,
        Err(e) => return log::warn!("speed editor: no USB HID: {}", e),
    };
    let mut reported = Reported::default();
    let mut device: Option<Device> = None;
    let mut last_error = String::new();
    while !stop.load(Ordering::Relaxed) {
        let Some(open) = device.as_mut() else {
            device = finder.look().and_then(|(path, link)| match finder.open(&path, link) {
                Ok(device) => {
                    log::info!("controller: {} ({:?})", device.name(), link);
                    let input = SpeedEditorInput { device: Some(device.name().to_string()), link: Some(link), battery: None, ..reported.0.clone() };
                    reported.publish(show, input);
                    Some(device)
                }
                Err(e) => {
                    if e != last_error {
                        log::warn!("{}", e);
                    }
                    last_error = e;
                    None
                }
            });
            if device.is_none() {
                sleep_unless(stop, LOOK_EVERY);
            }
            continue;
        };
        if let Err(e) = step(open, show, &mut reported) {
            log::info!("controller gone: {} ({})", open.name(), e);
            device = None;
            reported.publish(show, SpeedEditorInput { device: None, link: None, battery: None, ..reported.0.clone() }.with_held(vec![]));
        }
    }
    if let Some(mut device) = device {
        let _ = device.light(&[]);
    }
}

/// What came within `STEP` to the show, the page's lights and wheel mode to the device.
fn step(device: &mut Device, show: &SwitcherHandle, reported: &mut Reported) -> Result<(), String> {
    let mut input = reported.0.clone();
    let view = show.snapshot().speed_editor.clone();
    if view.wheel != device.wheel() {
        device.set_wheel(view.wheel)?;
        // (the absolute mode starts at 0; reports still under way in the old mode are left out by `with_report`)
        input.shuttle = 0;
    }
    let mut wait = STEP;
    while let Some(report) = device.read(wait)? {
        input = with_report(input, report, device.wheel());
        wait = Duration::ZERO;
    }
    reported.publish(show, input);
    device.light(&view.lights)
}

/// The input after `report`, with the wheel in the mode `wheel` (a report of the other mode came before the mode changed).
fn with_report(input: SpeedEditorInput, report: Report, wheel: SpeedEditorWheel) -> SpeedEditorInput {
    match report {
        Report::Keys(held) => input.with_held(held),
        Report::Jog(steps) if wheel == SpeedEditorWheel::Relative => input.turned(steps.into()),
        Report::Shuttle(at) if wheel == SpeedEditorWheel::Absolute => SpeedEditorInput { shuttle: at, ..input },
        Report::Jog(_) | Report::Shuttle(_) => input,
        Report::Battery { charging, level } => SpeedEditorInput { battery: Some(SpeedEditorBattery { charging, level: level.min(100) }), ..input },
    }
}

fn sleep_unless(stop: &AtomicBool, d: Duration) {
    let until = Instant::now() + d;
    while !stop.load(Ordering::Relaxed) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The input as last sent to the show.
#[derive(Default)]
struct Reported(SpeedEditorInput);

impl Reported {
    /// Sends `input` when it differs from what was sent.
    fn publish(&mut self, show: &SwitcherHandle, input: SpeedEditorInput) {
        if input != self.0 {
            self.0 = input.clone();
            show.send(InternalCommand::SpeedEditor(input));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::api::handle::pair;
    use laterna_core::api::speed_editor::SpeedEditorKey::*;

    /// Reports as they come from the device, one after the other: what the show is told.
    #[test]
    fn reports_become_the_input_and_go_out_once() {
        let recorded: [&[u8]; 5] = [
            &[4, 0x09, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],    // TRIM IN down
            &[3, 0, 0x14, 0, 0, 0, 0],                       // the wheel 20 steps on
            &[3, 0, 0xfb, 0xff, 0xff, 0xff, 0],              // 5 back
            &[4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],        // up
            &[7, 0, 90],                                     // the battery
        ];
        let input = recorded.iter().filter_map(|bytes| report::parse(bytes)).fold(SpeedEditorInput::default(), |input, report| with_report(input, report, SpeedEditorWheel::Relative));
        assert_eq!((input.jog, input.held.len(), input.presses.get(&TrimIn)), (15, 0, Some(&1)));
        assert_eq!(input.battery, Some(SpeedEditorBattery { charging: false, level: 90 }));
        let (show, inbox) = pair();
        let mut reported = Reported::default();
        reported.publish(&show, input.clone());
        reported.publish(&show, input.clone());
        assert_eq!(inbox.commands().collect::<Vec<_>>(), [InternalCommand::SpeedEditor(input).into()]);
    }

    /// In SHTL the wheel says where it stands; a step report still under way from before the mode changed counts as nothing.
    #[test]
    fn the_absolute_wheel_gives_its_position() {
        let absolute = SpeedEditorWheel::Absolute;
        let at = [&[3u8, 3, 0x00, 0x08, 0, 0, 0][..], &[3, 0, 0x68, 0x01, 0, 0, 0]].iter().filter_map(|bytes| report::parse(bytes)).fold(SpeedEditorInput::default(), |input, report| with_report(input, report, absolute));
        assert_eq!((at.shuttle, at.jog), (2048, 0));
    }
}
