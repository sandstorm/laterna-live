use laterna_core::FrameRate;

use super::link::Link;
use super::mac_modes::mode_count;
use super::*;

const HD: (u64, u64) = (1920, 1080);

fn r(fps: f64) -> FrameRate {
    FrameRate::from_fps(fps).unwrap()
}

/// The macOS calls themselves, reading only (the main display is never switched).
#[test]
fn asks_macos() {
    let id = core_graphics::display::CGDisplay::main().id;
    println!("main display: {:?}, {:?}", current(id).map(|m| m.to_string()), check(id, HD, r(50.0)));
    assert!(switch(id, HD, r(50.0)).unwrap().is_none());
    let n = mode_count(id);
    println!("{} modes", n);
    assert!((0..20).all(|_| mode_count(id) == n));
    stay_awake();
    // (no display in a sandbox: no link)
    if let Some(mut l) = Link::new(id) {
        let t = std::time::Instant::now();
        let came = (0..5).filter(|_| l.wait(1).is_some()).count();
        println!("{} refreshes in {:?}", came, t.elapsed());
    }
}
