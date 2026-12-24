//! The songs' sound: a thread (`player`) keeps a device's queue filled with what the playing timelines and the music player
//! have at the moment it is heard. The show clock leads: `drift` says how much faster or slower a `voice` plays to stay with it, `playback`
//! mixes the voices onto the device's channels and fades where the sound does not go on. A timeline is heard once, on
//! however many MEs it is, and whether it is on air or not. A device that is not there stops nothing.
//! The monitor outputs carry the timeline open in an editor instead, never the show: while it plays, and while its playhead is moved
//! by hand (`scrub` says where the read heads go, `tape` reads the songs there).

mod click;
mod drift;
mod playback;
mod player;
mod scrub;
mod status;
mod tape;
mod test_sound;
mod voice;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

use laterna_base_media::audio::Speakers;
use laterna_core::show::published::Reader;
use laterna_core::show::state::{Playlist, SoundOutputs};

use crate::playing::songs::loader::Loader;
use crate::playing::Playing;
use player::Player;

pub use status::SoundStatus;

/// Reads and plays the show's songs until dropped.
pub struct SoundThreads {
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

/// What the sound reads of the show, and where it says what is heard. Clones are the same.
#[derive(Clone)]
pub struct SoundReads {
    pub outputs: Reader<SoundOutputs>,
    /// the music player's songs, outputs and volume
    pub playlist: Reader<Playlist>,
    pub playing: Playing,
    pub status: Arc<SoundStatus>,
}

/// Starts reading the songs of `reads` and playing them on `speakers`.
pub fn start(reads: SoundReads, speakers: Arc<dyn Speakers>) -> SoundThreads {
    let stop = Arc::new(AtomicBool::new(false));
    let (reading, playing) = (stop.clone(), stop.clone());
    let (for_loader, for_player, for_devices, opening) = (reads.playing.clone(), reads.clone(), reads.status.clone(), speakers.clone());
    let spawn = |name: &str, run: Box<dyn FnOnce() + Send>| std::thread::Builder::new().name(name.into()).spawn(run).map_err(|e| log::warn!("{}", e)).ok();
    let threads = [
        spawn("songs", Box::new(move || Loader::new(for_loader).run(&reading))),
        // (made there: a device's stream stays on one thread)
        spawn("song sound", Box::new(move || Player::new(for_player, opening).run(&playing))),
        // (listing devices can take a while: neither of the others waits for it)
        spawn("sound devices", Box::new({
            let stop = stop.clone();
            move || for_devices.keep_devices(&*speakers, &stop)
        })),
    ];
    SoundThreads { stop, threads: threads.into_iter().flatten().collect() }
}

impl Drop for SoundThreads {
    /// (one that is busy, with a device or a long song, ends on its own)
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        std::thread::sleep(std::time::Duration::from_millis(20));
        for thread in self.threads.drain(..).filter(|thread| thread.is_finished()) {
            let _ = thread.join();
        }
    }
}
