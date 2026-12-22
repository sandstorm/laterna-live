//! The 3D view renders the clip asked for, at the moment asked for, apart from any ME.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, OffscreenGlContext};
use laterna_core::api::command::SceneId;
use laterna_core::api::scene_view::{CameraView, SceneViewRequest};
use laterna_core::show::timeline::{ClipId, Timeline, TimelineEdit};
use serde_json::json;

use super::{SceneView, SIZE};
use crate::show::timelines::{LiveTimeline, Transport};
use crate::source::join_orphans;
use crate::testing::timeline_show;

#[test]
fn the_clip_at_the_moment_asked_for() {
    let _gl = gl::TEST_LOCK.lock();
    let context = OffscreenGlContext::new(16, 16).unwrap();
    context.release_current();
    gl::SERIALIZE.store(true, Ordering::Relaxed);
    let show = timeline_show();
    let clip = json!({"id": 1, "start": 0, "length": 20, "scene": "video/03-glow", "keyframes": {"level": [{"at": 0, "value": 0, "ease": "line"}, {"at": 10, "value": 1, "ease": "line"}]}});
    let edit: TimelineEdit = serde_json::from_value(json!({"do": "putClip", "target": {"me": "A"}, "clip": clip})).unwrap();
    let timeline = Timeline::default().edited(vec![edit]).unwrap();
    let scene = SceneId::from("video/02-timeline");
    show.timelines.set([(scene.clone(), LiveTimeline { timeline: Arc::new(timeline), transport: Transport::Stopped(0.0) })].into());
    let mut view = SceneView::new(context.share_group(), show.sources.track_parts());
    let eye = CameraView { pos: [0.0, 1.0, 6.0], target: [0.0; 3], roll: 0.0, fov: 40.0 };
    for (at, red) in [(10.0, 255), (5.0, 128)] {
        let request = SceneViewRequest { timeline: scene.clone(), clip: ClipId(1), at, eye: Some(eye), selected: None, grid: true };
        let started = Instant::now();
        loop {
            view.ask(request.clone());
            let seen = view.picture().filter(|picture| picture.request == request).map(|picture| {
                let rgba = laterna_base_media::image::decode(&picture.jpeg).unwrap();
                assert_eq!((rgba.width as i32, rgba.height as i32), SIZE);
                // (a corner: no line goes there)
                rgba.data[4 * (SIZE.0 as usize * 2 + 2)]
            });
            if seen.is_some_and(|seen| seen.abs_diff(red) <= 6) {
                break;
            }
            assert!(started.elapsed() < Duration::from_secs(10), "at {} s: {:?}, not {}", at, seen, red);
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    drop(view);
    join_orphans();
    gl::SERIALIZE.store(false, Ordering::Relaxed);
}
