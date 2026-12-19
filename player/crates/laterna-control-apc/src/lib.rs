//! Akai APC Mini MK2 as a show's hardware surface (one device; it follows the active ME and switches it).
//!
//! `device` talks to the APC (MIDI in and out), `layout` says what its pads, buttons and faders mean for the show,
//! `pickup` keeps the faders from making values jump. This file connects them to the show's `Handle`: it looks for
//! the device, hands its inputs to the layout, the layout's commands to the show and the show's LEDs to the device.

pub mod device;
mod layout;
mod pickup;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use laterna_core::api::command::{Command, ControllerView, ShowCommand};
use laterna_core::api::handle::Handle;

use device::Device;
use layout::Layout;

/// The running controller: stops (and darkens the device) when dropped.
pub struct Running {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Looks for the device (now and every two seconds) and runs it.
pub fn start(show: Handle) -> Running {
    let stop = Arc::new(AtomicBool::new(false));
    let st = stop.clone();
    let thread = std::thread::Builder::new()
        .name("apc".into())
        .spawn(move || {
            let mut shown = Shown::default();
            let mut apc: Option<(Device, Layout)> = None;
            let mut next_scan = Instant::now();
            while !st.load(Ordering::Relaxed) {
                if Instant::now() >= next_scan {
                    next_scan = Instant::now() + Duration::from_secs(2);
                    match (&apc, device::present()) {
                        (None, true) => match Device::open() {
                            Ok(d) => {
                                log::info!("controller: {}", d.name());
                                apc = Some((d, Layout::default()));
                            }
                            Err(e) => log::warn!("controller: {}", e),
                        },
                        (Some((d, _)), false) => {
                            log::info!("controller gone: {}", d.name());
                            apc = None;
                            shown.publish(&show, ControllerView::default());
                        }
                        _ => {}
                    }
                }
                if let Some((d, l)) = apc.as_mut() {
                    for i in d.inputs() {
                        for c in l.input(i, &show.snapshot(), Instant::now()) {
                            show.send(c);
                        }
                    }
                    let (s, now) = (show.snapshot(), Instant::now());
                    for c in l.tick(&s, now) {
                        show.send(c);
                    }
                    if let Some(c) = l.controller(&s, d.name()) {
                        shown.publish(&show, c);
                    }
                    d.show(&l.leds(&s, now));
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            if let Some((mut d, _)) = apc {
                d.dark();
            }
        })
        .expect("apc thread");
    Running { stop, thread: Some(thread) }
}

/// The controller's view as last sent to the show.
#[derive(Default)]
struct Shown(ControllerView);

impl Shown {
    /// Sends `c` (`ShowCommand::Controller`) when it differs from what was sent.
    fn publish(&mut self, show: &Handle, c: ControllerView) {
        if c != self.0 {
            self.0 = c.clone();
            show.send(Command::Show(ShowCommand::Controller(c)));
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
        let (show, owner) = pair();
        let mut shown = Shown::default();
        let c = ControllerView { device: Some("APC mini mk2 Control".into()), me: "LED".into(), ..Default::default() };
        shown.publish(&show, c.clone());
        shown.publish(&show, c.clone());
        assert_eq!(owner.commands().collect::<Vec<_>>(), [Command::Show(ShowCommand::Controller(c))]);
        shown.publish(&show, ControllerView::default());
        assert_eq!(owner.commands().collect::<Vec<_>>(), [Command::Show(ShowCommand::Controller(ControllerView::default()))]);
    }
}
