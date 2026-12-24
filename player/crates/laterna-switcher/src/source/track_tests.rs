//! A timeline's track as a source: its clips, their fades and values at a moment, seen in its picture.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, OffscreenGlContext};
use laterna_show_types::ids::{DskId, SceneId};
use laterna_core::show::state::FrameRateCap;
use laterna_core::api::command::SceneCommand;
use laterna_show_timeline::{Timeline, TimelineEdit, TrackTarget};
use laterna_core::testing::{capture_log, log_lines};
use laterna_core::FrameRate;
use laterna_source::ParamValue;
use serde_json::json;

use crate::clock::{Clock, Tick};
use laterna_show_timeline::{PlayingTimeline, Transport};
use crate::show::Show;
use crate::testing::{read_pixel, times, timeline_show, wait_ready};
use super::orphans::join_orphans;
use super::registry::SourceRequest;
use super::source_thread::SourceThread;

/// The show's timeline `video/02-timeline` with one track, and what is seen of it. GL in turns, as the program does it on
/// ANGLE over OpenGL: there draws of several threads at once get lost.
struct Seen {
    show: Show,
    clock: Arc<Clock>,
    /// (None only while it is dropped)
    source: Option<Arc<SourceThread>>,
    gl: OffscreenGlContext,
    tick: u64,
}

impl Seen {
    fn new(dsk: Option<u8>) -> Seen {
        capture_log();
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        gl.release_current();
        gl::SERIALIZE.store(true, Ordering::Relaxed);
        let show = timeline_show();
        let clock = Arc::new(Clock::default());
        show.timelines.set_clock(clock.clone());
        let scene = show.catalog.find(&"video/02-timeline".into()).unwrap();
        let target = TrackTarget { me: "A".into(), dsk: dsk.map(DskId) };
        let request = SourceRequest { scene: &scene, size: (16, 16), scale: Default::default(), target, fresh: false, held: false, own: false };
        let source = show.sources.source(request, gl.share_group()).unwrap();
        wait_ready(&source);
        Seen { show, clock, source: Some(source), gl, tick: 0 }
    }

    fn set(&self, timeline: &Timeline, transport: Transport) {
        let live = PlayingTimeline { timeline: Arc::new(timeline.clone()), transport };
        self.show.timelines.set(Arc::new([(SceneId::from("video/02-timeline"), live)].into()));
    }

    /// The next frame's red and alpha.
    fn frame(&mut self) -> [u8; 2] {
        self.clock.advance(FrameRate::per_second(50));
        self.tick += 1;
        let source = self.source.as_ref().unwrap();
        source.tick(Tick::frame(self.tick, FrameRate::per_second(50)), FrameRateCap::default());
        std::thread::sleep(Duration::from_millis(15));
        let _turn = self.gl.turn();
        let pixel = read_pixel(&self.gl, source, 0, (8, 8));
        [pixel[0], pixel[3]]
    }

    /// Frames until red and alpha are about `wanted` (10 s at most).
    fn until(&mut self, what: &str, wanted: [u8; 2]) {
        let started = Instant::now();
        loop {
            let seen = self.frame();
            if seen.iter().zip(wanted).all(|(seen, wanted)| seen.abs_diff(wanted) <= 2) {
                return;
            }
            assert!(started.elapsed() < Duration::from_secs(10), "{}: {:?}, not {:?}\n{}", what, seen, wanted, log_lines());
        }
    }
}

impl Drop for Seen {
    fn drop(&mut self) {
        // (its thread and the clips' end before GL is free for all again)
        self.source = None;
        join_orphans();
        gl::SERIALIZE.store(false, Ordering::Relaxed);
    }
}

fn timeline(dsk: Option<u8>, clips: serde_json::Value) -> Timeline {
    let mut target = json!({"me": "A"});
    if let Some(dsk) = dsk {
        target["dsk"] = json!(dsk);
    }
    let edits: Vec<TimelineEdit> = clips.as_array().unwrap().iter().map(|clip| serde_json::from_value(json!({"do": "putClip", "target": target, "clip": clip})).unwrap()).collect();
    Timeline::default().edited(edits).unwrap()
}

/// Red, then after a fade of 4 s a scene whose level has keyframes; between clips nothing.
#[test]
fn clips_fades_and_values() {
    let _gl = gl::TEST_LOCK.lock();
    let mut seen = Seen::new(None);
    let timeline = timeline(None, json!([
        {"id": 1, "start": 2, "length": 4, "scene": "video/01-red"},
        {"id": 3, "start": 40, "length": 10, "scene": "video/01-red", "fadeOut": 4},
        {"id": 2, "start": 6, "length": 20, "scene": "video/03-glow", "fade": 4, "keyframes": {"level": [{"at": 10, "value": 0, "ease": "line"}, {"at": 20, "value": 1, "ease": "line"}]}},
    ]));
    for (at, wanted) in [(3.0, [255, 255]), (0.0, [0, 0]), (7.0, [191, 255]), (9.0, [64, 255]), (12.0, [0, 255]), (21.0, [128, 255]), (30.0, [0, 0]), (45.0, [255, 255]), (48.0, [128, 128])] {
        seen.set(&timeline, Transport::Stopped(at));
        seen.until(&format!("at {} s", at), wanted);
    }
}

/// A clip follows the timeline's preset; the scene's own values, set live, do not reach it, nor its the scene.
#[test]
fn a_clip_is_a_copy_of_its_own() {
    let _gl = gl::TEST_LOCK.lock();
    let mut seen = Seen::new(None);
    let clips = timeline(None, json!([{"id": 1, "start": 0, "length": 9, "scene": "video/03-glow", "preset": 1}]));
    let with_level = |level: f64| {
        let preset = json!([{"do": "setPreset", "scene": "video/03-glow", "slot": 1, "preset": {"values": {"level": level}}}]);
        clips.clone().edited(serde_json::from_value(preset).unwrap()).unwrap()
    };
    seen.set(&with_level(1.0), Transport::Stopped(1.0));
    seen.until("its preset", [255, 255]);
    seen.show.controls.command(&"video/03-glow".into(), SceneCommand::SetValue { name: "level".into(), value: ParamValue::Float(0.25) });
    for _ in 0..10 {
        assert_eq!(seen.frame(), [255, 255], "set live: not here");
    }
    seen.set(&with_level(0.5), Transport::Stopped(1.0));
    seen.until("the preset stored anew", [128, 255]);
    assert_eq!(seen.show.state.values(&"video/03-glow".into()).get("level"), Some(&ParamValue::Float(0.25)));
}

/// A key's track shows its own clips; a scene that is gone or crashes shows nothing, and the log says so once.
#[test]
fn a_keys_track_and_failures() {
    let _gl = gl::TEST_LOCK.lock();
    capture_log();
    let mut seen = Seen::new(Some(0));
    seen.set(&timeline(None, json!([{"id": 1, "start": 0, "length": 9, "scene": "video/01-red"}])), Transport::Stopped(1.0));
    seen.until("the background's", [0, 0]);
    let timeline = timeline(Some(0), json!([{"id": 1, "start": 0, "length": 9, "scene": "video/01-red"}, {"id": 2, "start": 9, "length": 9, "scene": "video/gone"}]));
    seen.set(&timeline, Transport::Stopped(1.0));
    seen.until("the key's", [255, 255]);
    seen.set(&timeline, Transport::Stopped(10.0));
    seen.until("a scene that is gone", [0, 0]);
    for _ in 0..5 {
        seen.frame();
    }
    assert_eq!(log_lines().matches("video/gone: there is no such scene").count(), 1);
}

/// Playing: the clip after this one is ready when it comes, and its scene's time starts at 0 then.
#[test]
fn the_next_clip_starts_at_its_own_zero() {
    let _gl = gl::TEST_LOCK.lock();
    let mut seen = Seen::new(None);
    let timeline = timeline(None, json!([{"id": 1, "start": 0, "length": 5, "scene": "video/01-red"}, {"id": 2, "start": 5, "length": 9, "scene": "video/04-times"}]));
    seen.set(&timeline, Transport::Stopped(0.0));
    seen.until("the first", [255, 255]);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(times(), [0.0], "the next one waits at its first frame");
    // (the show clock takes in the wait)
    seen.frame();
    seen.set(&timeline, Transport::play(4.8, seen.clock.seconds(), 0.0));
    for _ in 0..30 {
        seen.frame();
    }
    let times = times();
    assert!(times.len() > 5 && times[0] < 0.1 && times.is_sorted(), "{:?}", times);
}

/// Standing, a clip's scene stands too: it renders the moment the timeline is moved to, forwards and backwards, then nothing
/// until it is moved again. Playing, it goes on from there.
#[test]
fn a_scene_stands_and_moves_with_the_timeline() {
    let _gl = gl::TEST_LOCK.lock();
    let mut seen = Seen::new(None);
    let timeline = timeline(None, json!([{"id": 1, "start": 5, "length": 20, "scene": "video/04-times"}]));
    let mut at = |position: f64| {
        seen.set(&timeline, Transport::Stopped(position));
        for _ in 0..25 {
            seen.frame();
        }
        times()
    };
    times();
    let loaded = at(9.0);
    assert!(!loaded.is_empty() && loaded.iter().all(|time| *time == 4.0), "at once where the timeline is: {:?}", loaded);
    assert!(at(9.0).is_empty(), "it stands");
    assert_eq!(at(17.5), [12.5]);
    assert_eq!(at(6.0), [1.0], "back again");
    seen.set(&timeline, Transport::play(6.0, seen.clock.seconds(), 0.0));
    for _ in 0..10 {
        seen.frame();
    }
    let times = times();
    assert!(times.len() > 3 && times[0] >= 1.0 && times[0] < 1.2 && times.is_sorted(), "{:?}", times);
}

/// Under a song a clip follows its beat, not the show's: the same at the same place, playing or not, sought back and forth.
#[test]
fn clips_follow_the_songs_beat() {
    let _gl = gl::TEST_LOCK.lock();
    let mut seen = Seen::new(None);
    let up = json!({"level": {"mode": "beat", "curve": "up", "beats": 4, "from": 0, "to": 1}});
    let clips = timeline(None, json!([{"id": 1, "start": 0, "length": 60, "scene": "video/03-glow", "preset": 1}]));
    let song = json!([{"do": "setPreset", "scene": "video/03-glow", "slot": 1, "preset": {"values": {}, "animations": up}},
        {"do": "putSong", "song": {"id": 1, "file": "a.wav", "start": 10, "length": 20, "grid": {"bpm": 60, "first": 2}}}]);
    let timeline = clips.edited(serde_json::from_value(song).unwrap()).unwrap();
    // the first bar at 12 s, four beats of a second each
    for (at, red) in [(14.0, 128), (13.0, 64), (19.0, 191), (14.0, 128)] {
        seen.set(&timeline, Transport::Stopped(at));
        seen.until(&format!("at {} s", at), [red, 255]);
    }
    seen.set(&timeline, Transport::Stopped(40.0));
    seen.until("no song, and the show has no tempo yet", [0, 255]);
}

/// A dissolve of 2 s on the edit at 10 s: red into a black glow, both seen from 9 s to 11 s, mixed as AUTO mixes; the clip
/// after the edit is there before its start, its scene's time from 0 when it is seen first.
#[test]
fn a_dissolve_mixes_two_clips() {
    let _gl = gl::TEST_LOCK.lock();
    let mut seen = Seen::new(None);
    let timeline = timeline(None, json!([
        {"id": 1, "start": 0, "length": 10, "scene": "video/01-red"},
        {"id": 2, "start": 10, "length": 10, "scene": "video/03-glow", "dissolve": 2, "values": {"level": 0}},
    ]));
    for (at, wanted) in [(8.5, [255, 255]), (9.5, [191, 255]), (10.0, [128, 255]), (10.5, [64, 255]), (11.5, [0, 255]), (9.0, [255, 255])] {
        seen.set(&timeline, Transport::Stopped(at));
        seen.until(&format!("at {} s", at), wanted);
    }
    let timeline = self::timeline(None, json!([
        {"id": 1, "start": 0, "length": 10, "scene": "video/01-red"},
        {"id": 2, "start": 10, "length": 10, "scene": "video/04-times", "dissolve": 2},
    ]));
    seen.set(&timeline, Transport::Stopped(9.5));
    for _ in 0..25 {
        seen.frame();
    }
    let times = times();
    assert!(!times.is_empty() && times.iter().all(|time| *time == 0.5), "half a second after it is seen: {:?}", times);
}
