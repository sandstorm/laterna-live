//! laterna-render in a process of its own, at low priority: a scene that crashes or hangs cannot touch the show. The
//! thumbnails and the audio measurement render with it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// laterna-render, next to this executable (laterna:build puts both into target/release).
pub fn exe() -> Result<PathBuf, String> {
    let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("laterna-render")));
    beside.filter(|exe| exe.is_file()).ok_or_else(|| "laterna-render is missing".into())
}

/// The frames a render wrote; the folder goes when this is dropped.
pub struct Frames {
    dir: PathBuf,
}

impl Frames {
    /// Frame `k` as a PNG (None: it was not written).
    pub fn png(&self, k: u32) -> Option<Vec<u8>> {
        std::fs::read(self.dir.join(format!("frame_{:04}.png", k))).ok()
    }

    /// Frame `k`, premultiplied RGBA.
    pub fn rgba(&self, k: u32) -> Option<laterna_base_media::image::Rgba> {
        laterna_base_media::image::decode(&self.png(k)?).ok()
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// `laterna-render render <args> --out <a folder of its own>`; it is ended when it takes longer than `at_most` or `stop`
/// is set. The frames it wrote, and whether it got through (Err: why not).
pub fn render(exe: &Path, args: &[OsString], at_most: Duration, stop: &AtomicBool) -> (Frames, Result<(), String>) {
    // (one folder per render: the background thumbnails and a render from Setup may run at once)
    static RENDERS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("laterna-render-{}-{}", std::process::id(), RENDERS.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    let frames = Frames { dir };
    let spawned = Command::new("nice")
        .args(["-n", "15"])
        .arg(exe)
        .arg("render")
        .args(args)
        .arg("--out")
        .arg(&frames.dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(e) => return (frames, Err(e.to_string())),
    };
    let t = Instant::now();
    let ended = loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => break Ok(()),
            Ok(Some(_)) => break Err("does not render".into()),
            Err(_) => break Err("lost".into()),
            Ok(None) if t.elapsed() > at_most || stop.load(Ordering::Relaxed) => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(if stop.load(Ordering::Relaxed) { "stopped" } else { "takes too long" }.into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
        }
    };
    (frames, ended)
}
