//! P: the multiview saved as a picture (`--screenshots <dir>`).

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use laterna_switcher::multiview::Captured;

/// Where the screenshots go, and how many there are.
pub(super) struct Screenshots {
    /// `None`: P only says so.
    dir: Option<PathBuf>,
    /// Numbers the next file.
    taken: usize,
}

impl Screenshots {
    pub(super) fn new(dir: Option<PathBuf>) -> Screenshots {
        Screenshots { dir, taken: 0 }
    }

    /// Saves the picture that `capture` asks for, on a thread of its own (it is there with the multiview's next frame).
    pub(super) fn take(&mut self, capture: impl FnOnce() -> Receiver<Captured>) {
        let Some(dir) = self.dir.clone() else { return log::info!("screenshot: no --screenshots <dir>") };
        self.taken += 1;
        let file = dir.join(format!("screenshot_{}.png", self.taken));
        let picture = capture();
        std::thread::spawn(move || {
            let Ok(Captured { width, height, rgba }) = picture.recv_timeout(Duration::from_secs(5)) else { return log::warn!("screenshot: the multiview is not drawn") };
            let _ = std::fs::create_dir_all(dir);
            match std::fs::write(&file, laterna_base_media::png::encode_rgba(width, height, &rgba)) {
                Ok(()) => log::info!("screenshot: {}", file.display()),
                Err(e) => log::warn!("{}: {}", file.display(), e),
            }
        });
    }
}
