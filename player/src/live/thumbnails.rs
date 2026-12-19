//! The pictures on the PVW buttons: a patch without a `screenshot.*` in its folder gets one after the start
//! (`screenshot.png`), one patch after the other. Each is rendered by this program in a process of its own (`render`, at
//! low priority): a patch that crashes or hangs cannot touch the show. One that stays black gets none.
//!
//! The show comes first: they wait until it has run without loading, mixing or late frames for a while, are small, and
//! leave the GPU alone most of the time. A patch that gave no picture is not tried again until it changes (NONE).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::me::{say, Log};
use laterna_core::catalog::{Catalog, Scene};
use laterna_core::handle::Handle;
use laterna_core::snapshot::MeView;

/// the show starts first
const AFTER: Duration = Duration::from_secs(20);
/// the show has run undisturbed for this long before each one
const QUIET: Duration = Duration::from_secs(5);
const AT_MOST: Duration = Duration::from_secs(90);
/// between two frames, at least (ms)
const PACE: u32 = 30;
/// in a patch's folder: it gave no picture
const NONE: &str = ".screenshot.none";
/// at 60 a second: the clearest of them is taken (some patches fade in, some flash)
const FRAMES: [u32; 3] = [40, 90, 200];
/// about this wide
const WIDTH: u32 = 320;
/// behind what is transparent
const BACKDROP: [u32; 3] = [0x1c, 0x1f, 0x2b];

/// Stops (and ends the render that runs) when dropped.
pub struct Thumbnails {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Thumbnails {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// `mes`: the MEs' names and sizes; `show`: what they are doing.
pub fn start(catalog: Arc<Catalog>, root: PathBuf, mes: Vec<(String, (i32, i32))>, show: Handle, log: Log) -> Thumbnails {
    let stop = Arc::new(AtomicBool::new(false));
    let st = stop.clone();
    let thread = std::thread::Builder::new().name("screenshots".into()).spawn(move || run(&catalog, &root, &mes, &show, &log, &st)).ok();
    Thumbnails { stop, thread }
}

/// false: stopped meanwhile
fn wait(d: Duration, stop: &AtomicBool) -> bool {
    let t = Instant::now();
    while t.elapsed() < d && !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(50));
    }
    !stop.load(Ordering::Relaxed)
}

fn busy(v: &MeView) -> bool {
    !v.loading.is_empty() || v.mix.is_some() || v.timing.as_ref().is_none_or(|t| t.late > 0)
}

/// Until no ME was busy for QUIET; false: stopped meanwhile.
fn wait_quiet(show: &Handle, stop: &AtomicBool) -> bool {
    let mut since = Instant::now();
    while since.elapsed() < QUIET {
        if !wait(Duration::from_millis(250), stop) {
            return false;
        }
        if show.snapshot().mes.iter().any(|m| busy(&m.view)) {
            since = Instant::now();
        }
    }
    true
}

/// The scene folder has a thumbnail (`screenshot.*`).
fn has_screenshot(dir: &Path) -> bool {
    ["png", "jpg", "webp"].iter().any(|x| dir.join(format!("screenshot.{}", x)).is_file())
}

/// It gave no picture, and has not changed since.
fn gave_none(patch: &Path) -> bool {
    let time = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    matches!((time(&patch.with_file_name(NONE)), time(patch)), (Some(none), Some(patch)) if none >= patch)
}

fn run(catalog: &Catalog, root: &Path, mes: &[(String, (i32, i32))], show: &Handle, log: &Log, stop: &AtomicBool) {
    // laterna-render, next to this executable (laterna:build puts both into target/release)
    let Some(exe) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("laterna-render"))) else { return };
    if !wait(AFTER, stop) {
        return;
    }
    let todo: Vec<Scene> = catalog.scenes().iter().filter(|e| !has_screenshot(&root.join(&e.id)) && !gave_none(&e.file)).cloned().collect();
    if todo.is_empty() {
        return;
    }
    say(log, format!("screenshots: {} patches have none; making them in the background while the show is quiet", todo.len()));
    let (mut made, mut without) = (0, vec![]);
    for e in &todo {
        if !wait_quiet(show, stop) {
            return;
        }
        let size = size_for(&catalog.groups()[e.group].folder, mes);
        match shot(&exe, &e.file, size, stop).and_then(|png| {
            let dir = root.join(&e.id);
            // (the editor may have saved one meanwhile)
            if has_screenshot(&root.join(&e.id)) {
                return Ok(());
            }
            // in place at once: the pages load it as soon as it is there
            let part = dir.join(".screenshot.part");
            std::fs::write(&part, png).and_then(|_| std::fs::rename(&part, dir.join("screenshot.png"))).map_err(|e| e.to_string())
        }) {
            Ok(()) => made += 1,
            Err(_) if stop.load(Ordering::Relaxed) => return,
            Err(why) => {
                let _ = std::fs::write(e.file.with_file_name(NONE), &why);
                without.push(format!("{} ({})", e.id, why));
            }
        }
    }
    say(log, format!("screenshots: {} made{}", made, if without.is_empty() { String::new() } else { format!("; none for {}", without.join(", ")) }));
}

/// The picture size a group's patches are most likely made for: that of the ME called like its folder, else the largest.
fn size_for(folder: &Path, mes: &[(String, (i32, i32))]) -> (i32, i32) {
    let name = folder.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let own = mes.iter().find(|m| m.0.to_lowercase() == name);
    own.or(mes.iter().max_by_key(|m| m.1 .0 as i64 * m.1 .1 as i64)).map_or((1920, 1080), |m| m.1)
}

/// The patch's picture as a PNG.
fn shot(exe: &Path, patch: &Path, (w, h): (i32, i32), stop: &AtomicBool) -> Result<Vec<u8>, String> {
    // (more than WIDTH: fine lines stay)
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
    let pictures: Vec<Picture> = FRAMES.iter().filter_map(|f| std::fs::read(out.join(format!("frame_{:04}.png", f))).ok()).filter_map(|b| laterna_base_media::image::decode(&b).ok()).map(|i| small(i.width, i.height, &i.data)).collect();
    let _ = std::fs::remove_dir_all(&out);
    // (too slow for all of them: what there is)
    let best = pictures.into_iter().map(|p| (contrast(&p), p)).max_by(|a, b| a.0.total_cmp(&b.0));
    match (best, ended) {
        (Some((c, p)), _) if c > 2.0 => Ok(laterna_base_media::png::encode_rgba(p.0, p.1, &p.2)),
        (_, Err(why)) => Err(why.into()),
        _ => Err("black".into()),
    }
}

type Picture = (u32, u32, Vec<u8>);

/// About WIDTH wide (the mean of each block), opaque. `px`: premultiplied RGBA.
fn small(w: u32, h: u32, px: &[u8]) -> Picture {
    let k = (w / WIDTH).max(1);
    let (sw, sh) = (w / k, h / k);
    let mut out = Vec::with_capacity((sw * sh * 4) as usize);
    for y in 0..sh {
        for x in 0..sw {
            let mut sum = [0u32; 4];
            for by in 0..k {
                for bx in 0..k {
                    let i = (((y * k + by) * w + x * k + bx) * 4) as usize;
                    (0..4).for_each(|c| sum[c] += px[i + c] as u32);
                }
            }
            let [r, g, b, a] = sum.map(|s| s / (k * k));
            for (c, v) in [r, g, b].into_iter().enumerate() {
                out.push((v + BACKDROP[c] * (255 - a) / 255).min(255) as u8);
            }
            out.push(255);
        }
    }
    (sw, sh, out)
}

/// How much there is to see: the spread of the brightness.
fn contrast((_, _, px): &Picture) -> f64 {
    let l: Vec<f64> = px.chunks_exact(4).map(|p| (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0).collect();
    let mean = l.iter().sum::<f64>() / l.len().max(1) as f64;
    // an even colour that is not black is a picture too
    let spread = (l.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / l.len().max(1) as f64).sqrt();
    spread.max(if mean > 45.0 { 3.0 } else { 0.0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_tried_again_until_it_changes() {
        let dir = std::env::temp_dir().join(format!("cn-none-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let patch = dir.join("patch.json");
        std::fs::write(&patch, "{}").unwrap();
        assert!(!gave_none(&patch));
        std::fs::write(dir.join(NONE), "black").unwrap();
        assert!(gave_none(&patch));
        let later = std::time::SystemTime::now() + Duration::from_secs(5);
        std::fs::File::options().write(true).open(&patch).unwrap().set_modified(later).unwrap();
        assert!(!gave_none(&patch));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sizes() {
        let mes = [("LED".to_string(), (768, 256)), ("STAGE".to_string(), (1920, 1080))];
        assert_eq!(size_for(Path::new("/show/led"), &mes), (768, 256));
        assert_eq!(size_for(Path::new("/show/1-basics"), &mes), (1920, 1080));
    }

    #[test]
    fn pictures() {
        let half: Vec<u8> = (0..640 * 4).flat_map(|i| if i % 640 < 320 { [255, 255, 255, 255] } else { [0, 0, 0, 0] }).collect();
        let p = small(640, 4, &half);
        assert_eq!((p.0, p.1, &p.2[..4], &p.2[319 * 4..320 * 4]), (320, 2, &[255, 255, 255, 255][..], &[0x1c, 0x1f, 0x2b, 255][..]));
        assert!(contrast(&p) > 50.0);
        let even = |v: u8| small(4, 4, &[v, v, v, 255].repeat(16));
        assert!(contrast(&even(0)) < 2.0 && contrast(&small(4, 4, &[0; 64])) < 2.0, "black, or nothing at all");
        assert!(contrast(&even(120)) > 2.0);
    }
}
