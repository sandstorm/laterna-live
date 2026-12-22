//! `SceneView`: the 3D view of a clip with a camera (laterna-core's `api::scene_view`). Its own thread, with its own GL context in the
//! MEs' share group and its own copy of the clip's scene, renders it at `SIZE` from the editor camera a few times a second, draws the
//! shot camera, the path and its keys over it (`overlay`, `path`) and hands the picture out as a JPEG for the snapshot.
//!
//! Apart from the MEs, so that program is never touched: no ME reads this copy of the scene, and the thread waits for nothing an ME
//! holds. It runs only while a page asks for it (`ShowCommand::ViewScene`, for `VIEWED_FOR`); then its copy of the scene is dropped.
//! What it costs the GPU: the scene once more at 640 x 360, `FPS` times a second, and a readback of 0.9 MB.

mod overlay;
mod path;
mod thread;

use std::sync::Arc;
use std::time::Instant;

use arc_swap::ArcSwapOption;
use laterna_base_gl::ShareGroup;
use laterna_core::api::scene_view::{ScenePicture, SceneViewRequest, VIEWED_FOR};
use parking_lot::{Condvar, Mutex};

use crate::source::TrackParts;

/// The picture's size: enough to see where the camera goes on a tablet, little for the GPU.
pub const SIZE: (i32, i32) = (640, 360);
/// Pictures a second at most.
pub const FPS: f64 = 15.0;

/// What the desk and the thread share.
#[derive(Default)]
struct Link {
    asked: Mutex<Asked>,
    wake: Condvar,
    picture: ArcSwapOption<ScenePicture>,
}

#[derive(Default)]
struct Asked {
    request: Option<(SceneViewRequest, Instant)>,
    quit: bool,
}

impl Asked {
    /// The request that still holds at `now`.
    fn holding(&self, now: Instant) -> Option<&SceneViewRequest> {
        self.request.as_ref().filter(|(_, said)| now.duration_since(*said) < VIEWED_FOR).map(|(request, _)| request)
    }
}

/// The desk's handle: the thread starts with the first request and ends with the handle.
pub struct SceneView {
    link: Arc<Link>,
    group: ShareGroup,
    parts: Option<TrackParts>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl SceneView {
    /// `parts`: where the timelines are (None: the show plays none, nothing is shown).
    pub fn new(group: ShareGroup, parts: Option<TrackParts>) -> SceneView {
        SceneView { link: Default::default(), group, parts, thread: None }
    }

    /// A page shows `request` (said again and again while it does).
    pub fn ask(&mut self, request: SceneViewRequest) {
        self.link.asked.lock().request = Some((request, Instant::now()));
        self.link.wake.notify_all();
        if self.thread.is_none() {
            let Some(parts) = self.parts.clone() else { return };
            let (link, group) = (self.link.clone(), self.group);
            let spawned = std::thread::Builder::new().name("scene view".into()).spawn(move || thread::run(&link, group, parts));
            match spawned {
                Ok(thread) => self.thread = Some(thread),
                Err(e) => log::warn!("3D view: {}", e),
            }
        }
    }

    /// The newest picture, while a page asks for one.
    pub fn picture(&self) -> Option<Arc<ScenePicture>> {
        self.link.asked.lock().holding(Instant::now())?;
        self.link.picture.load_full()
    }
}

impl Drop for SceneView {
    fn drop(&mut self) {
        self.link.asked.lock().quit = true;
        self.link.wake.notify_all();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests;
