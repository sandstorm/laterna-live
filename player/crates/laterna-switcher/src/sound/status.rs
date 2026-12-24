//! `SoundStatus`: the sound devices there are, the ones that are open, and what is not heard and why; for the snapshot.
//! What was asked of the sound threads waits here too: devices to be looked for, a test sound, the delay test's clicks, the timeline the monitor follows and
//! where its playhead was moved by hand.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use laterna_base_media::audio::Speakers;
use laterna_core::show::show_seconds::ShowSeconds;
use laterna_core::show::ids::SceneId;
use laterna_core::api::song_view::{SoundDevice, SoundView};
use laterna_core::show::state::SoundOutputId;
use parking_lot::Mutex;

pub struct SoundStatus {
    view: Mutex<SoundView>,
    /// the devices are to be looked for (again)
    look: AtomicBool,
    /// a test sound is to be heard on this output
    test: Mutex<Option<SoundOutputId>>,
    /// the delay test's clicks: the show clock's seconds of the frames they are for
    clicks: Mutex<Vec<ShowSeconds>>,
    monitor: Mutex<Monitored>,
}

/// What the editors said about the monitor.
#[derive(Default)]
struct Monitored {
    /// the timeline open in an editor, as said last
    edited: Option<SceneId>,
    /// the one the monitor follows: the one edited or scrubbed last
    scene: Option<SceneId>,
    /// where its playhead was moved by hand, since the sound thread looked
    scrubbed: Vec<Scrubbed>,
}

/// An editor's playhead was at `at` (seconds of the timeline) at `moment` (seconds of the page's clock); it came at `arrived`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Scrubbed {
    pub(super) at: f64,
    pub(super) moment: f64,
    pub(super) arrived: Instant,
}

/// The most scrub marks that wait for the sound thread: one that does not run does not gather them for ever.
const MOST_WAITING: usize = 200;

impl Default for SoundStatus {
    fn default() -> SoundStatus {
        SoundStatus { view: Mutex::default(), look: AtomicBool::new(true), test: Mutex::default(), clicks: Mutex::default(), monitor: Mutex::default() }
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

    /// A click on all of the show's outputs for each of these frames (the show clock's seconds): the delay test.
    pub fn clicks(&self, times: &[ShowSeconds]) {
        self.clicks.lock().extend_from_slice(times);
    }

    pub(super) fn take_clicks(&self) -> Vec<ShowSeconds> {
        std::mem::take(&mut self.clicks.lock())
    }

    /// The timeline open in an editor is `scene` now: when that changes, the monitor follows it.
    pub fn edited(&self, scene: Option<SceneId>) {
        let mut monitor = self.monitor.lock();
        if monitor.edited != scene {
            (monitor.edited, monitor.scene) = (scene.clone(), scene);
        }
    }

    /// An editor's playhead on `scene` was moved by hand (`TimelineCommand::Scrub`): the monitor follows that timeline from now on.
    pub fn scrub(&self, scene: SceneId, at: f64, moment: f64, arrived: Instant) {
        let mut monitor = self.monitor.lock();
        if monitor.scene.as_ref() != Some(&scene) {
            monitor.scrubbed.clear();
        }
        monitor.scene = Some(scene);
        if monitor.scrubbed.len() >= MOST_WAITING {
            monitor.scrubbed.remove(0);
        }
        monitor.scrubbed.push(Scrubbed { at, moment, arrived });
    }

    /// The timeline the monitor follows, and where its playhead was moved by hand since the last call.
    pub(super) fn take_monitor(&self) -> (Option<SceneId>, Vec<Scrubbed>) {
        let mut monitor = self.monitor.lock();
        (monitor.scene.clone(), std::mem::take(&mut monitor.scrubbed))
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
