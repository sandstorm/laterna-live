//! The pictures on the PVW buttons: a patch without a `thumbnail.*` in its folder gets one after the start
//! (`thumbnail.png`), one patch after the other. Each is rendered by laterna-render in a process of its own (at low
//! priority; shot.rs): a patch that crashes or hangs cannot touch the show. One that stays black gets none.
//!
//! The show comes first: they wait until it has run without loading, mixing or late frames for a while, are small, and
//! leave the GPU alone most of the time. A patch that gave no picture is not tried again until it changes (NONE).
//! Setup ("Show") can have all of them made anew, as fast as they render (`renew`, run by renders.rs).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use laterna_core::show::catalog::Scene;
use laterna_core::api::handle::SwitcherHandle;
use laterna_core::api::me_view::MeView;
use laterna_core::api::snapshot::Snapshot;
use laterna_core::ports::SourceKind;
use laterna_core::show::config::MeName;

mod picture;
mod shot;

use shot::{shot, Pace};

/// the show starts first
const AFTER: Duration = Duration::from_secs(20);
/// the show has run undisturbed for this long before each one
const QUIET: Duration = Duration::from_secs(5);
/// in a patch's folder: it gave no picture
const NONE: &str = ".thumbnail.none";
/// between two frames, at least (ms)
const PACE: u32 = 30;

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

impl Thumbnails {
    /// `mes`: the MEs' names and sizes; `show`: what they are doing.
    pub fn start(root: PathBuf, mes: Vec<(MeName, (i32, i32))>, show: SwitcherHandle) -> Thumbnails {
        let stop = Arc::new(AtomicBool::new(false));
        let st = stop.clone();
        let thread = std::thread::Builder::new().name("thumbnails".into()).spawn(move || run(&root, &mes, &show, &st)).ok();
        Thumbnails { stop, thread }
    }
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
    !v.loading.is_empty() || v.transition_position.is_some() || v.timing.as_ref().is_none_or(|t| t.late > 0)
}

/// Until no ME was busy for QUIET; false: stopped meanwhile.
fn wait_quiet(show: &SwitcherHandle, stop: &AtomicBool) -> bool {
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

/// The scene folder has a thumbnail (`thumbnail.*`).
fn has_thumbnail(dir: &Path) -> bool {
    ["png", "jpg", "webp"].iter().any(|x| dir.join(format!("thumbnail.{}", x)).is_file())
}

/// It gave no picture, and has not changed since.
fn gave_none(patch: &Path) -> bool {
    let time = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    matches!((time(&patch.with_file_name(NONE)), time(patch)), (Some(none), Some(patch)) if none >= patch)
}

fn run(root: &Path, mes: &[(MeName, (i32, i32))], show: &SwitcherHandle, stop: &AtomicBool) {
    let Ok(exe) = crate::laterna_render::exe() else { return };
    if !wait(AFTER, stop) {
        return;
    }
    let snapshot = show.snapshot();
    let todo: Vec<Scene> = snapshot.scenes.iter().filter(|e| !has_thumbnail(&root.join(e.id.as_str())) && !gave_none(&e.file)).cloned().collect();
    if todo.is_empty() {
        return;
    }
    log::info!("thumbnails: {} patches have none; making them in the background while the show is quiet", todo.len());
    let (mut made, mut without) = (0, vec![]);
    for e in &todo {
        if !wait_quiet(show, stop) {
            return;
        }
        let size = size_for(&snapshot.groups[e.group].folder, mes);
        match shot(&exe, &e.file, size, Pace::Gentle(PACE), stop).and_then(|png| {
            // (the editor may have saved one meanwhile)
            if has_thumbnail(&root.join(e.id.as_str())) {
                return Ok(());
            }
            save(&root.join(e.id.as_str()), &png)
        }) {
            Ok(()) => made += 1,
            Err(_) if stop.load(Ordering::Relaxed) => return,
            Err(why) => {
                let _ = std::fs::write(e.file.with_file_name(NONE), &why);
                without.push(format!("{} ({})", e.id, why));
            }
        }
    }
    log::info!("thumbnails: {} made{}", made, if without.is_empty() { String::new() } else { format!("; none for {}", without.join(", ")) });
}

/// The scene's thumbnail from now on, in place at once: the pages load it as soon as it is there.
fn save(dir: &Path, png: &[u8]) -> Result<(), String> {
    let part = dir.join(".thumbnail.part");
    std::fs::write(&part, png).and_then(|_| std::fs::rename(&part, dir.join("thumbnail.png"))).map_err(|e| e.to_string())
}

/// The scenes a thumbnail can be made of: all but the timelines.
pub fn scenes(snapshot: &Snapshot) -> Vec<Scene> {
    snapshot.scenes.iter().zip(&snapshot.info).filter(|(_, info)| info.kind != SourceKind::Timeline).map(|(scene, _)| scene.clone()).collect()
}

/// A new thumbnail of `scene` as fast as it renders (Setup asked for it); one that stays black gets none.
pub fn renew(exe: &Path, root: &Path, scene: &Scene, size: (i32, i32), stop: &AtomicBool) -> Result<(), String> {
    let png = shot(exe, &scene.file, size, Pace::Full, stop)?;
    save(&root.join(scene.id.as_str()), &png)?;
    let _ = std::fs::remove_file(scene.file.with_file_name(NONE));
    Ok(())
}

/// The picture size a group's patches are most likely made for: that of the ME called like its folder, else the largest.
pub fn size_for(folder: &Path, mes: &[(MeName, (i32, i32))]) -> (i32, i32) {
    let name = folder.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let own = mes.iter().find(|m| m.0.to_lowercase() == name);
    own.or(mes.iter().max_by_key(|m| m.1 .0 as i64 * m.1 .1 as i64)).map_or((1920, 1080), |m| m.1)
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
        let mes = [(MeName::from("LED"), (768, 256)), (MeName::from("STAGE"), (1920, 1080))];
        assert_eq!(size_for(Path::new("/show/led"), &mes), (768, 256));
        assert_eq!(size_for(Path::new("/show/1-basics"), &mes), (1920, 1080));
    }
}
