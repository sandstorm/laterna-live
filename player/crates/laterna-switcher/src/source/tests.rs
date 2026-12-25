//! The source thread's tests: missed frames, a crash, a stuck frame, the show clock's time, scaling, caps, values.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use laterna_base_gl::{self as gl, OffscreenGlContext};
use laterna_show_types::colour::Harmony;
use laterna_show_types::controls::{Animation, Ends, Signal};
use laterna_show_types::time::ShowSeconds;
use laterna_core::show::state::{AudioGain, FrameRateCap, RenderScale};
use laterna_core::testing::{capture_log, log_lines};
use laterna_core::ports::{SourceKind, SourceLoader};
use laterna_source::{ParamValue, Source};
use parking_lot::{Condvar, Mutex};

use crate::clock::{FrameRate, Tick};
use crate::playing::beat::Beat;
use crate::testing::*;
use crate::frames::FrameRing;
use super::link::{AUDIO, STUCK, SourceState, Status, ThreadLink};
use super::orphans::{join_orphans, join_within};
use super::source_thread::{SourceSpec, SourceThread};

/// A frame counts as missed when the next one is due before the thread began it.
#[test]
fn counts_missed_frames() {
    let shared = Arc::new(ThreadLink { state: Mutex::new(SourceState::new(false)), wake: Condvar::new(), frames: FrameRing::default() });
    let s = SourceThread { name: "x".into(), scale: RenderScale::default(), shared: shared.clone(), thread: None, own: Default::default(), taken: Default::default() };
    let tick = |n, cap| s.tick(Tick::frame(n, crate::clock::FrameRate::per_second(50)), FrameRateCap { fps: cap, ..Default::default() });
    let began = || shared.state.lock().fresh = false;
    tick(1, 0.0);
    tick(2, 0.0);
    assert_eq!(s.missed(), 0, "still loading");
    shared.state.lock().status = Status::Ready;
    began();
    tick(3, 0.0);
    tick(3, 0.0);
    assert_eq!(s.missed(), 0, "a second ME asks for the same frame");
    tick(4, 0.0);
    assert_eq!(s.missed(), 1);
    began();
    tick(5, 0.0);
    tick(6, 10.0);
    assert_eq!(s.missed(), 1, "capped: it does not render every frame");
}

/// A scene that crashes while it runs: the source says so, its last frame stays readable (the MEs show it on),
/// and its thread ends once it is dropped.
#[test]
fn a_crash_keeps_the_last_frame() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    capture_log();
    let s = spawn("boom", CRASH, (16, 16), RenderScale::default(), false, &gl);
    let t = Instant::now();
    let mut tick = 0;
    while !s.failed() && t.elapsed() < Duration::from_secs(10) {
        tick += 1;
        s.tick(Tick::frame(tick, crate::clock::FrameRate::per_second(50)), FrameRateCap::default());
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(s.error().as_deref(), Some("crashed: third frame"));
    std::thread::sleep(Duration::from_millis(100));
    assert!(log_lines().contains("boom: crashed: third frame"));
    // two MEs read on, again and again
    for k in 0..6 {
        assert_eq!(read_pixel(&gl, &s, k % 2, (8, 8)), [255, 0, 0, 255]);
    }
    drop(s);
    join_orphans();
}

/// Who waits gets the frame it just asked for, not the one before.
#[test]
fn the_frame_asked_for_is_there_after_the_wait() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let s = spawn("glow", GLOW, (16, 16), RenderScale::default(), false, &gl);
    wait_ready(&s);
    for n in 1..20 {
        let level = (n % 2) as f64;
        s.set_param(&"level".into(), ParamValue::Float(level));
        s.tick(Tick::frame(n, FrameRate::per_second(50)), FrameRateCap::default());
        assert!(s.wait_for_frame(Instant::now() + Duration::from_secs(5)));
        assert_eq!(read_pixel(&gl, &s, 0, (8, 8))[0], (level * 255.0) as u8, "frame {n}");
    }
    drop(s);
    join_orphans();
}

/// A scene whose frame does not end: the source says so, its last frame stays, dropping it does not hold up the
/// end; and it is fine again once the frame ends.
#[test]
fn a_stuck_frame_is_noticed() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    STUCK_GO.store(false, std::sync::atomic::Ordering::Relaxed);
    let s = spawn("stuck", STUCK_AT_3, (16, 16), RenderScale::default(), false, &gl);
    let mut n = 0;
    let mut until = |s: &SourceThread, done: &dyn Fn(&SourceThread) -> bool| {
        let t = Instant::now();
        while !done(s) && t.elapsed() < Duration::from_secs(10) {
            n += 1;
            s.tick(Tick::frame(n, crate::clock::FrameRate::per_second(50)), FrameRateCap::default());
            std::thread::sleep(Duration::from_millis(10));
        }
        t.elapsed()
    };
    let took = until(&s, &|s| s.stuck());
    assert!(s.stuck() && !s.healthy() && !s.failed() && took >= STUCK, "{:?}", took);
    assert!(s.acquire(&gl.gl, 0).is_some(), "its last frame");
    s.release(&gl.gl, 0);
    STUCK_GO.store(true, std::sync::atomic::Ordering::Relaxed);
    until(&s, &|s| s.healthy());
    assert!(s.healthy());
    drop(s);
    join_orphans();

    // one that is still stuck at the end
    STUCK_GO.store(false, std::sync::atomic::Ordering::Relaxed);
    let s = spawn("stuck", STUCK_AT_3, (16, 16), RenderScale::default(), false, &gl);
    until(&s, &|s| s.stuck());
    drop(s);
    let t = Instant::now();
    join_within(Duration::from_millis(200));
    assert!(t.elapsed() < Duration::from_secs(2));
    // let it go before the test's context does
    STUCK_GO.store(true, std::sync::atomic::Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(500));
}

/// A held source taken late runs on the show clock from its start: its frames get whole frame periods, whenever
/// its thread renders them, and the ticks from before the take do not count.
#[test]
fn its_time_is_the_show_clocks() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let s = spawn("times", TIMES, (16, 16), RenderScale::default(), true, &gl);
    let t0 = Instant::now();
    while s.status() == Status::Loading && t0.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(5));
    }
    s.tick(Tick::frame(1000, crate::clock::FrameRate::per_second(50)), FrameRateCap::default());
    std::thread::sleep(Duration::from_millis(30));
    s.start();
    std::thread::sleep(Duration::from_millis(30));
    for (k, ms) in [12, 31, 18, 25, 14].into_iter().enumerate() {
        // two MEs ask for the same frame
        s.tick(Tick::frame(1004 + k as u64, crate::clock::FrameRate::per_second(50)), FrameRateCap::default());
        s.tick(Tick::frame(1004 + k as u64, crate::clock::FrameRate::per_second(50)), FrameRateCap::default());
        std::thread::sleep(Duration::from_millis(ms));
    }
    drop(s);
    join_orphans();
    let times: Vec<i64> = times().iter().map(|t| (t * 1e6).round() as i64).collect();
    assert_eq!(times, [0, 20_000, 40_000, 60_000, 80_000, 100_000]);
}

/// At a quarter of the size (with dither): it renders at 8x4 and its output is the full 32x16, filled.
#[test]
fn a_scaled_source_fills_its_output() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(32, 16).unwrap();
    let scale = RenderScale { div: 4, dither: true };
    assert_eq!(scale.of(32, 16), (8, 4));
    let s = spawn("red", RED, (32, 16), scale, false, &gl);
    wait_ready(&s);
    // red reaches every corner of the full size (opaque, not left black)
    for (x, y) in [(0, 0), (31, 0), (0, 15), (31, 15)] {
        assert_eq!(read_pixel(&gl, &s, 0, (x, y))[3], 255, "alpha at {},{}", x, y);
    }
}

/// Capped at 2 a second with a crossfade, ticked 30 times a second: about 2 renders a second, a frame on every
/// tick all the same.
#[test]
fn a_capped_source_renders_less() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let s = spawn("red", RED, (32, 18), RenderScale::default(), false, &gl);
    let cap = FrameRateCap { fps: 2.0, blend: true };
    let t = Instant::now();
    let mut tick = 0;
    while s.cost().is_none_or(|_| t.elapsed() < Duration::from_millis(2300)) && t.elapsed() < Duration::from_secs(10) {
        tick += 1;
        s.tick(Tick::frame(tick, crate::clock::FrameRate::per_second(30)), cap);
        std::thread::sleep(Duration::from_millis(33));
    }
    let c = s.cost().expect("a cost after a second");
    assert!(c.fps > 0.5 && c.fps < 4.0, "renders about twice a second: {:?}", c);
    assert!(s.acquire(&gl.gl, 0).is_some(), "frames for the ME");
    s.release(&gl.gl, 0);
    drop(s);
    join_orphans();
}

/// A value set before the scene loaded reaches its first frame; its controls are known once it loaded.
#[test]
fn values_reach_the_source() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let s = spawn("glow", GLOW, (16, 16), RenderScale::default(), false, &gl);
    s.set_param(&"level".into(), laterna_source::ParamValue::Float(1.0));
    wait_ready(&s);
    assert_eq!(s.params().iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["level", "tint", "on"]);
    assert_eq!(read_pixel(&gl, &s, 0, (8, 8)), [255, 0, 0, 255]);
    drop(s);
    join_orphans();
}

/// The scene hears the sound at its "audio" fader times its look's gain, each kept when the other changes.
#[test]
fn it_hears_at_its_fader_times_its_gain() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let s = spawn("hears", HEARS, (16, 16), RenderScale::default(), false, &gl);
    s.set_audio_gain(AudioGain(0.5));
    wait_ready(&s);
    let heard = |n| {
        s.tick(Tick::frame(n, FrameRate::per_second(50)), FrameRateCap::default());
        assert!(s.wait_for_frame(Instant::now() + Duration::from_secs(5)));
        read_pixel(&gl, &s, 0, (8, 8))[0]
    };
    assert_eq!(heard(1), 128, "the gain alone");
    s.set_param(&AUDIO.into(), ParamValue::Float(0.5));
    assert_eq!(heard(2), 64, "fader and gain");
    s.set_audio_gain(AudioGain(2.0));
    assert_eq!(heard(3), 255, "a new gain, the fader as it was");
    drop(s);
    join_orphans();
}

/// Connected colours follow the main one, also while that follows the beat; each on its own again, they are as they were set.
#[test]
fn connected_colours_follow_the_main_one() {
    let _gl = laterna_base_gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(8, 8).unwrap();
    let s = spawn("pair", PAIR, (8, 8), Default::default(), false, &gl);
    wait_ready(&s);
    let mut n = 0;
    let mut second = || {
        for _ in 0..3 {
            n += 1;
            s.tick(Tick::frame(n, FrameRate::per_second(50)), Default::default());
            std::thread::sleep(Duration::from_millis(40));
        }
        let [r, g, b, _] = read_pixel(&gl, &s, 0, (4, 4));
        [r, g, b].map(|part| part > 64)
    };
    assert_eq!(second(), [false, true, false], "green, as set");
    s.set_harmony(Some(Harmony::Monochrome));
    assert_eq!(second(), [true, false, false], "in the hue of the main colour");
    s.set_param(&"colA".into(), ParamValue::Color([0.0, 0.0, 1.0, 1.0]));
    assert_eq!(second(), [false, false, true]);
    let still = Ends::Colors([1.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 1.0]);
    let beat = Arc::new(Beat::new(Default::default()));
    s.set_animations(&beat, Arc::new(vec![("colA".into(), Animation { signal: Signal::Level(0), ends: still, soft: false })]));
    assert_eq!(second(), [true, false, false], "the main colour moves");
    s.set_harmony(None);
    assert_eq!(second(), [false, true, false], "as set again");
}

/// The first frame of a scene loaded in the middle of a song follows the song already: it goes on air as it is.
#[test]
fn the_first_frame_follows_the_music() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let begins = ShowSeconds(0.05);
    let (music, _live) = playing(begins);
    while music.clock.seconds() <= begins {
        std::thread::sleep(Duration::from_millis(20));
        music.clock.advance(FrameRate::per_second(50));
    }
    let beat = Arc::new(Beat::with_music(Default::default(), music));
    let s = spawn("glow", GLOW, (16, 16), RenderScale::default(), true, &gl);
    s.set_animations(&beat, Arc::new(vec![("level".into(), Animation { signal: Signal::Level(3), ends: Ends::Numbers(0.0, 1.0), soft: false })]));
    wait_ready(&s);
    let heard = (beat.now().levels[3] * 255.0).round() as u8;
    assert!(heard > 0, "the song is heard");
    assert!(read_pixel(&gl, &s, 0, (8, 8))[0].abs_diff(heard) <= 1);
    drop(s);
    join_orphans();
}

/// A scene file is loaded once more before its first use, apart from the MEs' contexts, with its values; not again for another
/// copy of it, but when it was saved.
#[test]
fn a_scene_is_rehearsed_once() {
    struct Counts {
        saved: Mutex<SystemTime>,
        loads: AtomicUsize,
    }
    impl SourceLoader for Counts {
        fn find(&self, _dir: &Path) -> Option<PathBuf> {
            None
        }
        fn kind(&self, file: &Path) -> SourceKind {
            TestLoader.kind(file)
        }
        fn stamp(&self, _file: &Path) -> Option<SystemTime> {
            Some(*self.saved.lock())
        }
        fn load(&self, context: &OffscreenGlContext, file: &Path) -> Result<Box<dyn Source>, String> {
            self.loads.fetch_add(1, Ordering::Relaxed);
            TestLoader.load(context, file)
        }
    }
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let loader = Arc::new(Counts { saved: Mutex::new(SystemTime::UNIX_EPOCH), loads: AtomicUsize::new(0) });
    let loads = || {
        let spec = SourceSpec { name: "red".into(), file: Path::new("rehearsed").join(RED), loader: loader.clone(), size: (16, 16), scale: RenderScale::default(), held: false };
        let s = SourceThread::spawn(spec, gl.share_group()).unwrap();
        wait_ready(&s);
        assert_eq!(read_pixel(&gl, &s, 0, (8, 8)), [255, 0, 0, 255], "its own first frame");
        drop(s);
        join_orphans();
        loader.loads.swap(0, Ordering::Relaxed)
    };
    assert_eq!((loads(), loads()), (2, 1));
    *loader.saved.lock() += Duration::from_secs(1);
    assert_eq!(loads(), 2, "saved");
}
