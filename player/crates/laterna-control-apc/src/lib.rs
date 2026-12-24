//! Akai APC Mini MK2 as a show's hardware controller (one device; it follows the active ME and switches it).
//!
//! `device` talks to the APC (MIDI in and out), `layout` says what its pads, buttons and faders mean for the show,
//! `pickup` keeps the faders from making values jump. This file connects them to the show's `SwitcherHandle`: it looks for
//! the device, hands its inputs to the layout, the layout's commands to the show and the show's LEDs to the device.

pub mod device;
mod layout;
mod pickup;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use laterna_core::api::command::{InternalCommand, ControllerView};
use laterna_core::api::handle::SwitcherHandle;

use device::{Device, Finder};
use layout::ApcMemory;

/// The running controller: stops (and darkens the device) when dropped.
pub struct ApcThread {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for ApcThread {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Looks for the device (now and every two seconds) and runs it.
pub fn start(show: SwitcherHandle) -> ApcThread {
    let stop = Arc::new(AtomicBool::new(false));
    let stop_seen = stop.clone();
    let thread = std::thread::Builder::new()
        .name("apc".into())
        .spawn(move || run(&show, &stop_seen))
        .expect("apc thread");
    ApcThread { stop, thread: Some(thread) }
}

/// The APC while it is plugged in, and what it shows.
type Apc = Option<(Device, ApcMemory)>;

/// The controller's thread: every 15 ms one step, every 2 s a look whether the device came or went.
fn run(show: &SwitcherHandle, stop: &AtomicBool) {
    let mut shown = Shown::default();
    let mut apc: Apc = None;
    let mut next_scan = Instant::now();
    let finder = match Finder::new() {
        Ok(finder) => finder,
        Err(e) => return log::warn!("controller: no MIDI: {}", e),
    };
    while !stop.load(Ordering::Relaxed) {
        if Instant::now() >= next_scan {
            next_scan = Instant::now() + Duration::from_secs(2);
            scan(finder.is_present(), &mut apc, show, &mut shown);
            // (what it missed while it woke up, it gets now)
            if let Some((device, _)) = apc.as_mut() {
                device.send_all_again();
            }
        }
        if let Some((device, memory)) = apc.as_mut() {
            step(device, memory, show, &mut shown);
        }
        finder.wait(Duration::from_millis(15));
    }
    if let Some((mut device, _)) = apc {
        device.dark();
    }
}

/// Opens the device when it appeared; forgets it (and tells the show) when it is gone.
fn scan(is_present: bool, apc: &mut Apc, show: &SwitcherHandle, shown: &mut Shown) {
    match (&apc, is_present) {
        (None, true) => match Device::open() {
            Ok(device) => {
                log::info!("controller: {}", device.name());
                *apc = Some((device, ApcMemory::default()));
            }
            Err(e) => log::warn!("controller: {}", e),
        },
        (Some((device, _)), false) => {
            log::info!("controller gone: {}", device.name());
            *apc = None;
            shown.publish(show, ControllerView::default());
        }
        _ => {}
    }
}

/// The device's inputs to commands, time passing, the controller's view to the show, the show to the LEDs.
fn step(device: &mut Device, memory: &mut ApcMemory, show: &SwitcherHandle, shown: &mut Shown) {
    for input in device.inputs() {
        for command in memory.input(input, &show.snapshot(), Instant::now()) {
            show.send(command);
        }
    }
    let (snapshot, now) = (show.snapshot(), Instant::now());
    for command in memory.tick(&snapshot, now) {
        show.send(command);
    }
    if let Some(view) = memory.controller(&snapshot, device.name()) {
        shown.publish(show, view);
    }
    device.show(&memory.leds(&snapshot, now));
}

/// The controller's view as last sent to the show.
#[derive(Default)]
struct Shown(ControllerView);

impl Shown {
    /// Sends `c` (`InternalCommand::Controller`) when it differs from what was sent.
    fn publish(&mut self, show: &SwitcherHandle, c: ControllerView) {
        if c != self.0 {
            self.0 = c.clone();
            show.send(InternalCommand::Controller(c));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::api::handle::pair;

    /// The view of the faders goes out once, when it changes.
    #[test]
    fn the_page_sees_the_controller_once() {
        let (show, inbox) = pair();
        let mut shown = Shown::default();
        let c = ControllerView { device: Some("APC mini mk2 Control".into()), me: "LED".into(), ..Default::default() };
        shown.publish(&show, c.clone());
        shown.publish(&show, c.clone());
        assert_eq!(inbox.commands().collect::<Vec<_>>(), [InternalCommand::Controller(c).into()]);
        shown.publish(&show, ControllerView::default());
        assert_eq!(inbox.commands().collect::<Vec<_>>(), [InternalCommand::Controller(ControllerView::default()).into()]);
    }
}
