//! The ME's tests: its frame loop with test sources, keys, power up, sources shared between MEs.

use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, OffscreenGlContext};
use laterna_show_timeline::TrackTarget;
use laterna_show_mixing::{DskCommand, MeCommand, MeOnAir, OnAir};
use laterna_show_types::ids::{DskId, SceneId};
use laterna_core::ports::OutputFactory;
use laterna_core::show::config::{MeConfig, MeSpec};
use laterna_core::show::routing::me_edit::{DskCount, PictureSide};
use laterna_core::testing::{capture_log, log_lines};

use crate::clock::Clock;
use crate::source::registry::SourceRequest;
use super::handle::{start, Cmd, MeHandle, MeSettings};
use super::dsks::Dsk;

/// Outputs that keep their frames in memory.
pub(crate) fn recording() -> Arc<dyn OutputFactory> {
    Arc::new(crate::testing::recording_outputs)
}

pub(crate) use crate::testing::test_show;

/// A key whose scene has an out animation (`outSeconds`, set from outside here, as the patch would): going off
/// sets `onAir` to 0 and keeps the key up for that long.
#[test]
fn key_plays_its_out_animation() {
    let _gl = gl::TEST_LOCK.lock();
    let show = test_show();
    let e = show.catalog.scenes().iter().find(|e| e.name.contains("-lt-")).cloned().unwrap();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let src = show.sources.source(SourceRequest { target: TrackTarget { me: "A".into(), dsk: None }, scene: &e, size: (32, 18), scale: Default::default(), fresh: true, held: false, own: false }, gl.share_group()).unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    while src.status() != crate::source::Status::Ready && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(src.out_seconds(), None, "no out animation: a fade");
    src.set_var(&"outSeconds".into(), 0.2);
    let mut t = 0;
    while src.out_seconds().is_none() && t < 200 {
        src.tick(crate::clock::Tick::frame(t + 1, crate::clock::FrameRate::per_second(50)), Default::default());
        std::thread::sleep(Duration::from_millis(20));
        t += 1;
    }
    assert_eq!(src.out_seconds(), Some(0.2));
    let mut d = Dsk::default();
    d.set_source(src.clone());
    d.state.cut();
    d.auto(0.5);
    assert!(!d.state.on() && !d.state.fading() && d.state.playing_out());
    d.step();
    assert_eq!(d.state.level(), 1.0, "up while the scene animates out");
    std::thread::sleep(Duration::from_millis(250));
    d.step();
    assert_eq!(d.state.level(), 0.0);
    assert!(d.src.is_none(), "off air and disarmed: unloaded");
}

/// A show started again has its last program and preview, also the same scene on both.
#[test]
fn starts_as_it_was() {
    let _gl = gl::TEST_LOCK.lock();
    let show = test_show();
    let ids: Vec<SceneId> = show.catalog.scenes().iter().map(|e| e.id.clone()).collect();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    for (pgm, pvw) in [(0, 1), (1, 1)] {
        let want = OnAir { program: Some(ids[pgm].clone()), preview: Some(ids[pvw].clone()) };
        show.state.keep_me(&"A".into(), MeOnAir::default().with_on_air(want.clone()));
        let settings = MeSettings { transition_rate: Default::default(), frame_rate: crate::clock::FrameRate::per_second(30), vsync: false, show: show.for_me(&"A".into()), clock: Default::default(), clock_role: crate::clock::ClockRole::Leader, reader: 0, presented_windows: Default::default() };
        let spec = MeSpec { name: "A".into(), config: MeConfig { width: PictureSide::new(32), height: PictureSide::new(18), ..Default::default() }, routes: vec![] };
        let a = start(spec, gl.share_group(), settings, recording()).unwrap();
        let until = Instant::now() + Duration::from_secs(20);
        while a.view().on_air() != Some(want.clone()) {
            assert!(Instant::now() < until, "{:?} is not {:?}", a.view().on_air(), want);
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Two MEs take the same key: one source renders it for both. It restarts on take (a key), so each ME
/// also has a fresh copy waiting at its first frame, which goes on air with the key.
#[test]
fn mes_share_a_source() {
    let _gl = gl::TEST_LOCK.lock();
    let show = test_show();
    let key = show.catalog.scenes().iter().position(|e| e.name.contains("-lt-")).unwrap();
    let id = show.catalog.scenes()[key].id.clone();
    let scene = |i: usize| show.catalog.scenes()[i].id.clone();
    assert!(show.state.per_frame().auto_restart(&show.catalog.scenes()[key], &show.catalog.groups()).0);
    let clock = Arc::new(Clock::default());
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    capture_log();
    let config = MeConfig { width: PictureSide::new(32), height: PictureSide::new(18), dsks: DskCount::new(3), ..Default::default() };
    let settings = |reader: usize| MeSettings { transition_rate: laterna_show_mixing::TransitionRate::from_secs(0.1), frame_rate: crate::clock::FrameRate::per_second(30), vsync: false, show: show.for_me(&"A".into()), clock: clock.clone(), clock_role: if reader == 0 { crate::clock::ClockRole::Leader } else { crate::clock::ClockRole::Follower }, reader, presented_windows: Default::default() };
    let spec = |name: &str| MeSpec { name: name.into(), config: config.clone(), routes: vec![] };
    let a = start(spec("A"), gl.share_group(), settings(0), recording()).unwrap();
    let b = start(spec("B"), gl.share_group(), settings(1), recording()).unwrap();
    for h in [&a, &b] {
        h.send(Cmd::Me(MeCommand::Dsk { dsk: DskId(2), command: DskCommand::Source { scene: scene(key) } }));
    }
    std::thread::sleep(Duration::from_millis(600));
    let view = |h: &MeHandle| h.view().dsks.clone();
    assert_eq!(view(&a).len(), 3, "three DSKs");
    assert_eq!(view(&a)[2].source.as_ref().map(|s| s.as_str()), Some(id.as_str()));
    assert_eq!(view(&b)[2].source.as_ref().map(|s| s.as_str()), Some(id.as_str()));
    assert_eq!(show.sources.live_sources(&show.catalog.find(&id).unwrap().file), 1, "one source for both MEs (the fresh copies are their own)");
    for h in [&a, &b] {
        h.send(Cmd::Me(MeCommand::Dsk { dsk: DskId(2), command: DskCommand::Cut { on_air: true } }));
    }
    std::thread::sleep(Duration::from_millis(400));
    assert!(view(&a)[2].on_air && view(&b)[2].on_air);
    assert!(!view(&a)[2].tie);
    // armed from the grid: the source again, armed; then disarmed
    a.send(Cmd::Me(MeCommand::Dsk { dsk: DskId(1), command: DskCommand::Arm { scene: scene(key), armed: true } }));
    std::thread::sleep(Duration::from_millis(100));
    assert!(view(&a)[1].tie);
    a.send(Cmd::Me(MeCommand::Dsk { dsk: DskId(1), command: DskCommand::Arm { scene: scene(key), armed: false } }));
    std::thread::sleep(Duration::from_millis(100));
    assert!(!view(&a)[1].tie);
    // armed again once its fresh copy waits: it starts over in preview (a video that played once plays again)
    std::thread::sleep(Duration::from_millis(1200));
    a.send(Cmd::Me(MeCommand::Dsk { dsk: DskId(1), command: DskCommand::Arm { scene: scene(key), armed: true } }));
    std::thread::sleep(Duration::from_millis(100));
    assert!(view(&a)[1].tie && log_lines().contains("KEY 2: ") && log_lines().contains("starts over in preview"), "{}", log_lines());
    a.send(Cmd::Me(MeCommand::Dsk { dsk: DskId(1), command: DskCommand::Arm { scene: scene(key), armed: false } }));
    std::thread::sleep(Duration::from_millis(100));
    // restart on take on preview: cued, it runs there; its fresh copy loads meanwhile and goes on air at the CUT
    a.send(Cmd::Me(MeCommand::Cue { scene: scene(key) }));
    std::thread::sleep(Duration::from_millis(1200));
    a.send(Cmd::Me(MeCommand::Cut));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(a.view().program.as_ref().map(|p| p.scene.as_str()), Some(id.as_str()));
    let log_text = log_lines();
    assert!(!log_text.contains("not loaded yet"), "{}", log_text);
    let t0 = clock.now();
    std::thread::sleep(Duration::from_millis(300));
    assert!(clock.now() > t0, "A drives the show clock");
    // a PGM button changes only the program: the scene on preview goes on air and stays on preview
    let bg = show.catalog.scenes().iter().position(|e| !e.name.contains("-lt-")).unwrap();
    let bg_id = show.catalog.scenes()[bg].id.clone();
    let rows = |h: &MeHandle| {
        let v = h.view();
        (v.program.as_ref().map(|p| p.scene.clone()), v.preview.as_ref().map(|p| p.scene.clone()))
    };
    a.send(Cmd::Me(MeCommand::Cue { scene: scene(bg) }));
    std::thread::sleep(Duration::from_millis(800));
    a.send(Cmd::Me(MeCommand::Program { scene: scene(bg) }));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(rows(&a), (Some(bg_id.clone()), Some(bg_id.clone())));
    a.send(Cmd::Me(MeCommand::Program { scene: scene(key) }));
    std::thread::sleep(Duration::from_millis(1200));
    assert_eq!(rows(&a), (Some(id.clone()), Some(bg_id.clone())), "preview untouched");
    // by id: what a rescan changes does not matter
    let third = show.catalog.scenes().iter().find(|e| e.id != id && e.id != bg_id).unwrap().id.clone();
    a.send(Cmd::Me(MeCommand::Cue { scene: third.clone() }));
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(rows(&a).1, Some(third.clone()));
    a.send(Cmd::Me(MeCommand::Cue { scene: "no/such".into() }));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(rows(&a).1, Some(third.clone()), "an unknown id does nothing");
    assert!(log_lines().contains("no/such: no such scene"));
    // the scene on air can be cued too (as on an ATEM): on both rows
    a.send(Cmd::Me(MeCommand::Cue { scene: scene(key) }));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(rows(&a), (Some(id.clone()), Some(id.clone())), "on air and on preview");
    drop((a, b));
}

/// The transition bar mixes preview over program as far as it is moved; at its other end the two swap and it rests there, and
/// moving it back is the next transition.
#[test]
fn the_transition_bar() {
    use laterna_show_mixing::BarPosition;
    let _gl = gl::TEST_LOCK.lock();
    let show = test_show();
    let scenes: Vec<SceneId> = show.catalog.scenes().iter().filter(|e| !e.name.contains("-lt-")).take(2).map(|e| e.id.clone()).collect();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let settings = MeSettings { transition_rate: Default::default(), frame_rate: crate::clock::FrameRate::per_second(30), vsync: false, show: show.for_me(&"A".into()), clock: Default::default(), clock_role: crate::clock::ClockRole::Leader, reader: 0, presented_windows: Default::default() };
    let spec = MeSpec { name: "A".into(), config: MeConfig { width: PictureSide::new(32), height: PictureSide::new(18), ..Default::default() }, routes: vec![] };
    let a = start(spec, gl.share_group(), settings, recording()).unwrap();
    let bar = |position: f64| a.send(Cmd::Me(MeCommand::TransitionBar { position: BarPosition::new(position) }));
    let wait_until = |what: &str, done: &dyn Fn(&laterna_core::api::me_view::MeView) -> bool| {
        let until = Instant::now() + Duration::from_secs(10);
        while !done(&a.view()) {
            assert!(Instant::now() < until, "{what}: {:?}", a.view().transition_position);
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    a.send(Cmd::Me(MeCommand::Cue { scene: scenes[0].clone() }));
    wait_until("cued", &|v| v.preview.as_ref().is_some_and(|p| p.scene == scenes[0]));
    bar(0.4);
    wait_until("mixed", &|v| v.transition_position == Some(0.4));
    bar(1.0);
    wait_until("taken", &|v| v.program.as_ref().is_some_and(|p| p.scene == scenes[0]) && v.transition_position.is_none());
    assert_eq!(a.view().bar_rest, BarPosition::END, "it rests at the top now");
    a.send(Cmd::Me(MeCommand::Cue { scene: scenes[1].clone() }));
    wait_until("cued again", &|v| v.preview.as_ref().is_some_and(|p| p.scene == scenes[1]));
    bar(0.75);
    wait_until("mixed from the top", &|v| v.transition_position.is_some_and(|mix| (mix - 0.25).abs() < 1e-9));
    bar(1.0);
    wait_until("back up: nothing changed", &|v| v.transition_position.is_none());
    assert!(a.view().program.as_ref().is_some_and(|p| p.scene == scenes[0]));
}
