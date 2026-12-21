//! The thread that runs a source: loads it, then renders a frame per tick it is asked for (`Renderer::frame`) into the
//! frame ring, until the handle is dropped; then it frees what it made. A source that crashes (a panic in it) takes
//! only itself down: Failed, its last frame stays for the MEs that show it. Not caught: a stack overflow, a crash in
//! the GL driver or a decoder.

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
    let mut time: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time) };
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

/// The thread: load, render until told to quit, keep the last frame of a crash, free.
pub fn run(link: &ThreadLink, spec: &SourceSpec, group: ShareGroup) -> Result<(), String> {
    let (mut renderer, loaded) = load(link, spec, group)?;
    if let Err(e) = render_until_quit(&mut renderer, link, spec, &loaded) {
        keep_last_frame(&mut renderer, link, spec, e);
    }
    renderer.free(link);
    Ok(())
}

/// How loading went: how long it took and what the source noted ("unsupported: …").
struct Loaded {
    took: Duration,
    note: Option<String>,
}

fn load(link: &ThreadLink, spec: &SourceSpec, group: ShareGroup) -> Result<(Renderer, Loaded), String> {
    let started = Instant::now();
    let guard = gl::serial();
    let renderer = Renderer::load(link, spec, group)?;
    if guard.is_some() {
        // serialized GL: the context is current only during a turn
        renderer.ctx.release_current();
    }
    drop(guard);
    let loaded = Loaded { took: started.elapsed(), note: renderer.source.as_ref().and_then(|source| source.note()) };
    link.state.lock().params = renderer.source.as_ref().map(|source| source.params()).unwrap_or_default();
    let note = loaded.note.as_ref().map(|note| format!(", {}", note)).unwrap_or_default();
    log::info!("loaded {} ({:.0} ms){}", spec.name, loaded.took.as_secs_f64() * 1000.0, note);
    Ok((renderer, loaded))
}

/// The first frame at once (also when held), then one per tick, until the handle is dropped. After the first one
/// the source is Ready. Err: the source failed.
fn render_until_quit(renderer: &mut Renderer, link: &ThreadLink, spec: &SourceSpec, loaded: &Loaded) -> Result<(), String> {
    loop {
        if !renderer.first && !renderer.next_tick(link) {
            return Ok(());
        }
        renderer.frame(link)?;
        link.state.lock().done = renderer.tick.n;
        link.wake.notify_all();
        if let Some(source) = renderer.source.as_mut() {
            for line in source.take_log() {
                log::info!("{}: {}", spec.name, line);
            }
        }
        if std::mem::take(&mut renderer.first) {
            let mut state = link.state.lock();
            state.load_took = loaded.took;
            state.load_note = loaded.note.clone();
            state.status = Status::Ready;
        }
    }
}

/// A source that failed: what it holds is freed now, but the MEs may still show its last frame, so its ring stays
/// until the handle is dropped.
fn keep_last_frame(renderer: &mut Renderer, link: &ThreadLink, spec: &SourceSpec, error: String) {
    link.state.lock().status = Status::Failed(error.clone());
    if !renderer.first {
        log::warn!("{}: {} (its last frame stays; cue it again for a new copy)", spec.name, error);
    }
    renderer.drop_source();
    let mut state = link.state.lock();
    while !state.quit {
        link.wake.wait(&mut state);
    }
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
