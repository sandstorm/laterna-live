//! The displays plugged in: listed once a second, told to the switcher when they change (Setup lists them).

use std::time::{Duration, Instant};

use winit::event_loop::ActiveEventLoop;

/// The displays plugged in, as last told to the switcher, and when to look again.
pub(super) struct Displays {
    /// The displays as last told to the switcher (`name w×h`, the main one marked). Empty before the first listing.
    told: Vec<String>,
    /// When to list the displays again (once a second).
    next_listing: Instant,
    /// When to check the output windows' displays against the show again (once a second, `check_due`).
    #[cfg(target_os = "macos")]
    next_check: Instant,
}

impl Displays {
    pub(super) fn new() -> Displays {
        let now = Instant::now();
        Displays {
            told: vec![],
            next_listing: now,
            #[cfg(target_os = "macos")]
            next_check: now,
        }
    }

    /// Once a second: the displays plugged in, if they changed since they were last told (then they count as told).
    pub(super) fn changed(&mut self, el: &ActiveEventLoop) -> Option<Vec<String>> {
        if Instant::now() < self.next_listing {
            return None;
        }
        self.next_listing = Instant::now() + Duration::from_secs(1);
        let main = el.primary_monitor();
        let displays: Vec<String> = el
            .available_monitors()
            .enumerate()
            .map(|(k, m)| {
                let (name, s) = (m.name().unwrap_or(format!("display {}", k)), m.size());
                format!("{} {}×{}{}", name, s.width, s.height, if main.as_ref() == Some(&m) { " (main display)" } else { "" })
            })
            .collect();
        if displays == self.told {
            return None;
        }
        self.told = displays.clone();
        Some(displays)
    }

    /// Once a second: time to check the output windows' displays against the show.
    #[cfg(target_os = "macos")]
    pub(super) fn check_due(&mut self) -> bool {
        if Instant::now() < self.next_check {
            return false;
        }
        self.next_check = Instant::now() + Duration::from_secs(1);
        true
    }
}
