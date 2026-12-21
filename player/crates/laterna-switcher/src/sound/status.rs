//! `SoundStatus`: the sound devices there are, the one that is open, and what is not heard and why; for the snapshot.
//! What was asked of the sound threads waits here too: devices to be looked for, a test sound.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use laterna_base_media::audio::Speakers;
use laterna_core::api::song_view::{SoundDevice, SoundView};
use laterna_core::show::state::SoundOutputId;
use parking_lot::Mutex;

pub struct SoundStatus {
    view: Mutex<SoundView>,
    /// the devices are to be looked for (again)
    look: AtomicBool,
    /// a test sound is to be heard on this output
    test: Mutex<Option<SoundOutputId>>,
}

impl Default for SoundStatus {
    fn default() -> SoundStatus {
        SoundStatus { view: Mutex::default(), look: AtomicBool::new(true), test: Mutex::default() }
    }
}

impl SoundStatus {
    pub fn view(&self) -> SoundView {
        self.view.lock().clone()
    }

    /// The devices are listed again soon.
    pub fn find_devices(&self) {
        self.look.store(true, Ordering::Relaxed);
    }

    /// A test sound on `output`, soon.
    pub fn test(&self, output: SoundOutputId) {
        *self.test.lock() = Some(output);
    }

    pub(super) fn take_test(&self) -> Option<SoundOutputId> {
        self.test.lock().take()
    }

    /// Lists the devices whenever they are asked for, until `stop`.
    pub(super) fn keep_devices(&self, speakers: &dyn Speakers, stop: &AtomicBool) {
        while !stop.load(Ordering::Relaxed) {
            if self.look.swap(false, Ordering::Relaxed) {
                let devices = speakers.list().into_iter().map(|(name, channels)| SoundDevice { name, channels }).collect();
                self.view.lock().devices = devices;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// `open`: the device that is, for people. A new warning is logged.
    pub(super) fn set(&self, open: Option<String>, warnings: Vec<String>) {
        let mut view = self.view.lock();
        for warning in warnings.iter().filter(|warning| !view.warnings.contains(warning)) {
            log::warn!("sound: {}", warning);
        }
        if let Some(device) = open.as_ref().filter(|_| view.open != open) {
            log::info!("sound: {}", device);
        }
        (view.open, view.warnings) = (open, warnings);
    }
}
