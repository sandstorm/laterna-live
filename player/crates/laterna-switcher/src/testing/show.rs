//! A show of test scenes, and a test source started on its own and read back.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, OffscreenGlContext};
use laterna_show_types::ids::SceneId;
use laterna_core::show::catalog::{Catalog, Scene};
use laterna_core::show::config::Group;
use laterna_core::show::state::{RenderScale, Role, SceneLook, ShowState};
use laterna_core::testing::MemoryStore;

use crate::show::Show;
use crate::source::{SourceSpec, SourceThread, Status};
use super::sources::{TestLoader, GLOW, PAIR, RED, TIMELINE, TIMES};

/// A show of one group "video" with four scenes: `video/01-red` (RED), `video/02-glow` (GLOW), `video/03-lt-key` (RED,
/// a key: it restarts on take) and `video/04-red` (RED); its state in memory.
pub fn test_show() -> (Show, Arc<MemoryStore>) {
    let root = PathBuf::from("/test");
    let groups = vec![Group { name: "video".into(), folder: root.join("video"), auto_restart: None }];
    let scene = |name: &str, file: &str| Scene { id: SceneId(format!("video/{}", name)), name: name.into(), group: 0, file: root.join("video").join(name).join(file) };
    let scenes = vec![scene("01-red", RED), scene("02-glow", GLOW), scene("03-lt-key", RED), scene("04-red", RED)];
    let state = ShowState::default().with_look(&"video/03-lt-key".into(), SceneLook::default().with_role(Role::Key));
    let store = Arc::new(MemoryStore::new(state));
    let show = Show::with(Catalog::fixed(root.clone(), groups, scenes), Box::new(store.clone()), Arc::new(TestLoader), laterna_core::show::settings::AutoRestart(false)).expect("a test show");
    (show, store)
}

/// A show of one group "video" with a timeline, `video/02-timeline`, and scenes for it: `video/01-red` (RED),
/// `video/03-glow` (GLOW), `video/04-times` (TIMES).
pub fn timeline_show() -> Show {
    let root = PathBuf::from("/test");
    let groups = vec![Group { name: "video".into(), folder: root.join("video"), auto_restart: None }];
    let scene = |name: &str, file: &str| Scene { id: SceneId(format!("video/{}", name)), name: name.into(), group: 0, file: root.join("video").join(name).join(file) };
    let catalog = Catalog::fixed(root.clone(), groups, vec![scene("01-red", RED), scene("02-timeline", TIMELINE), scene("03-glow", GLOW), scene("04-times", TIMES)]);
    Show::with(catalog, Box::new(Arc::new(MemoryStore::new(ShowState::default()))), Arc::new(TestLoader), laterna_core::show::settings::AutoRestart(false)).expect("a test show")
}

/// A show of one group "video" with two scenes of two colours (PAIR): `video/01-pair`, `video/02-pair`.
pub fn pair_show() -> Show {
    let root = PathBuf::from("/test");
    let groups = vec![Group { name: "video".into(), folder: root.join("video"), auto_restart: None }];
    let scene = |name: &str| Scene { id: SceneId(format!("video/{}", name)), name: name.into(), group: 0, file: root.join("video").join(name).join(PAIR) };
    let catalog = Catalog::fixed(root.clone(), groups, vec![scene("01-pair"), scene("02-pair")]);
    Show::with(catalog, Box::new(Arc::new(MemoryStore::new(ShowState::default()))), Arc::new(TestLoader), laterna_core::show::settings::AutoRestart(false)).expect("a test show")
}

/// A show of two groups, "video" (`video/01-red`, RED) and "songs" (`songs/01-red`, RED, and `songs/02-timeline`, a
/// timeline); a scan finds the scenes of the groups it is given.
pub fn grouped_show() -> Show {
    let root = PathBuf::from("/test");
    let group = |name: &str| Group { name: name.into(), folder: root.join(name), auto_restart: None };
    let groups = vec![group("video"), group("songs")];
    let scan = |_: &std::path::Path, groups: &[Group]| {
        let scene = |group: usize, name: &str, file: &str| Scene { id: SceneId(format!("{}/{}", groups[group].name, name)), name: name.into(), group, file: groups[group].folder.join(name).join(file) };
        let of = |(at, group): (usize, &Group)| if group.name == "songs" { vec![scene(at, "01-red", RED), scene(at, "02-timeline", TIMELINE)] } else { vec![scene(at, "01-red", RED)] };
        Ok(groups.iter().enumerate().flat_map(of).collect())
    };
    let catalog = Catalog::new(root.clone(), groups, Box::new(scan)).expect("test scenes");
    Show::with(catalog, Box::new(Arc::new(MemoryStore::new(ShowState::default()))), Arc::new(TestLoader), laterna_core::show::settings::AutoRestart(false)).expect("a test show")
}

/// A source thread of the test source `file` in `gl`'s share group.
pub fn spawn(name: &str, file: &str, size: (i32, i32), scale: RenderScale, held: bool, gl: &OffscreenGlContext) -> SourceThread {
    let spec = SourceSpec { name: name.into(), file: file.into(), loader: Arc::new(TestLoader), size, scale, held };
    SourceThread::spawn(spec, gl.share_group()).unwrap()
}

/// Waits until it loaded (10 s at most).
pub fn wait_ready(source: &SourceThread) {
    let started = Instant::now();
    while source.status() != Status::Ready && started.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(source.status(), Status::Ready, "{:?}", source.load_note());
}

/// The pixel at `at` of its newest frame, read as reader `reader` (RGBA).
pub fn read_pixel(gl: &OffscreenGlContext, source: &SourceThread, reader: usize, at: (i32, i32)) -> [u8; 4] {
    pixel_if_drawn(gl, source, reader, at).expect("a frame")
}

/// `read_pixel`; None: it has no frame yet.
pub fn pixel_if_drawn(gl: &OffscreenGlContext, source: &SourceThread, reader: usize, (x, y): (i32, i32)) -> Option<[u8; 4]> {
    let g = &gl.gl;
    let tex = source.acquire(g, reader)?;
    let px;
    unsafe {
        let mut fbo = 0;
        (g.GenFramebuffers)(1, &mut fbo);
        (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
        (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, tex, 0);
        px = g.read_pixels([x, y, 1, 1]);
        (g.BindFramebuffer)(gl::FRAMEBUFFER, 0);
        (g.DeleteFramebuffers)(1, &fbo);
    }
    source.release(g, reader);
    Some([px[0], px[1], px[2], px[3]])
}
