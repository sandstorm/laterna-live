//! One patch's picture, rendered by laterna-render in a process of its own at low priority.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::picture::{contrast, small, Picture};

/// a render that takes longer is ended
const AT_MOST: Duration = Duration::from_secs(90);
/// between two frames, at least (ms)
const PACE: u32 = 30;
/// at 60 a second: the clearest of them is taken (some patches fade in, some flash)
const FRAMES: [u32; 3] = [40, 90, 200];

/// The patch's picture as a PNG.
pub fn shot(exe: &Path, patch: &Path, (w, h): (i32, i32), stop: &AtomicBool) -> Result<Vec<u8>, String> {
    // (more than picture::WIDTH: fine lines stay)
    let part = (w / 480).max(1);
    let out = std::env::temp_dir().join(format!("cn-shot-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    let frames = FRAMES.map(|f| f.to_string()).join(",");
    let mut child = Command::new("nice")
        .args(["-n", "15"])
        .arg(exe)
        .args(["render", "--seed", "7", "--frames", &frames, "--width", &(w / part).to_string(), "--height", &(h / part).to_string(), "--pace", &PACE.to_string()])
        .arg("--patch")
        .arg(patch)
        .arg("--out")
        .arg(&out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let t = Instant::now();
    let ended = loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => break Ok(()),
            Ok(Some(_)) => break Err("does not render"),
            Err(_) => break Err("lost"),
            Ok(None) if t.elapsed() > AT_MOST || stop.load(Ordering::Relaxed) => {
                let _ = child.kill();
                let _ = child.wait();
                break Err("takes too long");
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
        }
    };
    let pictures: Vec<Picture> = FRAMES
        .iter()
        .filter_map(|f| std::fs::read(out.join(format!("frame_{:04}.png", f))).ok())
        .filter_map(|png| laterna_base_media::image::decode(&png).ok())
        .map(|image| small(image.width, image.height, &image.data))
        .collect();
    let _ = std::fs::remove_dir_all(&out);
    // (too slow for all of them: what there is)
    let best = pictures.into_iter().map(|p| (contrast(&p), p)).max_by(|a, b| a.0.total_cmp(&b.0));
    match (best, ended) {
        (Some((c, p)), _) if c > 2.0 => Ok(laterna_base_media::png::encode_rgba(p.0, p.1, &p.2)),
        (_, Err(why)) => Err(why.into()),
        _ => Err("black".into()),
    }
}
