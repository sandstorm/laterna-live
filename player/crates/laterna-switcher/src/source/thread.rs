//! The thread that runs a source: loads it, then renders a frame per tick it is asked for (`Renderer::frame`) into the
//! frame ring, until the handle is dropped; then it frees what it made.

use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, ShareGroup};

use super::link::{Status, ThreadLink};
use super::renderer::Renderer;
use super::source_thread::SourceSpec;

/// The stack of a source's thread: a cables patch's triggers recurse one level per op of a chain, so a long one needs
/// more than a thread's default 2 MB (the main thread has 8). Only what is used takes memory.
pub const STACK: usize = 16 << 20;

/// What this thread has computed so far (waiting does not count).
pub(super) fn thread_cpu() -> Duration {
    let mut t: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
}

/// The thread: load, render until told to quit, keep the last frame of a crash, free.
pub fn run(sh: &ThreadLink, spec: &SourceSpec, group: ShareGroup) -> Result<(), String> {
    let t0 = Instant::now();
    let guard = gl::serial();
    let mut r = Renderer::load(sh, spec, group)?;
    if guard.is_some() {
        // serialized GL: the context is current only during a turn
        r.ctx.release_current();
    }
    drop(guard);
    let load_took = t0.elapsed();
    let note = r.source.as_ref().and_then(|c| c.note());
    sh.state.lock().params = r.source.as_ref().map(|c| c.params()).unwrap_or_default();
    log::info!("loaded {} ({:.0} ms){}", spec.name, load_took.as_secs_f64() * 1000.0, note.as_ref().map(|n| format!(", {}", n)).unwrap_or_default());
    let mut failed = None;
    loop {
        // the first frame at once (also when held), then one per tick
        if !r.first && !r.next_tick(sh) {
            break;
        }
        match r.frame(sh) {
            Ok(()) => {}
            Err(e) => {
                failed = Some(e);
                break;
            }
        }
        if let Some(c) = r.source.as_mut() {
            for l in c.take_log() {
                log::info!("{}: {}", spec.name, l);
            }
        }
        if std::mem::take(&mut r.first) {
            let mut s = sh.state.lock();
            s.load_took = load_took;
            s.load_note = note.clone();
            s.status = Status::Ready;
        }
    }
    if let Some(e) = failed {
        // the MEs may still show its last frame, so its ring stays until the last one lets go of it; what the
        // source itself holds is freed now
        sh.state.lock().status = Status::Failed(e.clone());
        if !r.first {
            log::warn!("{}: {} (its last frame stays; cue it again for a new copy)", spec.name, e);
        }
        r.drop_source();
        let mut s = sh.state.lock();
        while !s.quit {
            sh.wake.wait(&mut s);
        }
    }
    r.free(sh);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_is_not_computing() {
        let t = thread_cpu();
        std::thread::sleep(Duration::from_millis(50));
        assert!(thread_cpu() - t < Duration::from_millis(20));
        let (from, t) = (thread_cpu(), Instant::now());
        while thread_cpu() - from < Duration::from_millis(5) {
            assert!(t.elapsed() < Duration::from_secs(10));
        }
    }
}
