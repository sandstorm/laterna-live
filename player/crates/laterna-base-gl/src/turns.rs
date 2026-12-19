//! Turns: GL from several threads one at a time, for drivers that break when contexts of one share group are used
//! at once. A turn is a ticket lock (`serial`) with the thread's context current (`OffscreenGlContext::turn`).

use std::cell::Cell;
use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};

use crate::egl::{Egl, EglCurrent, EGL_CURRENT};
use crate::OffscreenGlContext;

/// GL from several threads: some drivers break when contexts of one share group are used at the
/// same time, or even just interleaved without eglMakeCurrent in between (ANGLE on its OpenGL backend: clears
/// land, draws do not). There each thread takes a turn (`OffscreenGlContext::turn`): the lock, its context made current,
/// and released again at the end of the turn.
pub static SERIALIZE: AtomicBool = AtomicBool::new(false);

/// Tests that use GL take this lock: ANGLE breaks when contexts on test threads interleave (also the tests of
/// crates built on this one).
pub static TEST_LOCK: Mutex<()> = Mutex::new(());
/// A ticket lock (first come, first served): a thread that is behind takes its next turn right after its
/// last one, and an unfair mutex would let it win every time (the others would starve).
static GL_TICKETS: Mutex<(u64, u64)> = Mutex::new((0, 0));
static GL_TURN: Condvar = Condvar::new();

thread_local! {
    /// since when this thread has the turn
    static TURN_SINCE: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// The ticket lock held: the turn ends when it drops.
pub struct SerialGuard(());

impl Drop for SerialGuard {
    fn drop(&mut self) {
        end_turn();
    }
}

/// Waits for this thread's ticket.
fn begin_turn() {
    let mut tickets = GL_TICKETS.lock();
    let mine = tickets.0;
    tickets.0 += 1;
    while tickets.1 != mine {
        GL_TURN.wait(&mut tickets);
    }
    TURN_SINCE.set(Some(Instant::now()));
}

fn end_turn() {
    TURN_SINCE.set(None);
    let mut tickets = GL_TICKETS.lock();
    tickets.1 += 1;
    GL_TURN.notify_all();
}

/// Runs `f`, which uses no GL (it reads a file, decodes, waits for another thread), without this thread's GL turn, so
/// that the others render on; the context is current again afterwards. Just `f` when GL is not serialized.
pub fn without_turn<T>(f: impl FnOnce() -> T) -> T {
    if TURN_SINCE.get().is_none() {
        return f();
    }
    /// takes the turn again, also when `f` panics (the turn's guard ends it then)
    struct Back(Option<(EglCurrent, [*mut c_void; 4])>);
    impl Drop for Back {
        fn drop(&mut self) {
            begin_turn();
            if let Some((egl, [dpy, draw, read, ctx])) = self.0 {
                unsafe { (egl.make_current)(dpy, draw, read, ctx) };
            }
        }
    }
    let current = EGL_CURRENT.get().and_then(|egl| unsafe {
        const DRAW: c_int = 0x3059;
        const READ: c_int = 0x305A;
        let current = [(egl.display)(), (egl.surface)(DRAW), (egl.surface)(READ), (egl.context)()];
        if current[3].is_null() {
            return None;
        }
        (egl.make_current)(current[0], std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        Some((*egl, current))
    });
    end_turn();
    let _back = Back(current);
    f()
}

/// In long GL work (loading many textures, compiling shaders): lets the threads that wait for a turn go first once this
/// one has had it for a while.
pub fn let_others() {
    const SLICE: Duration = Duration::from_millis(3);
    if TURN_SINCE.get().is_some_and(|t| t.elapsed() > SLICE) {
        without_turn(|| ());
    }
}

/// The GL lock, when GL must be serialized (`SERIALIZE`).
pub fn serial() -> Option<SerialGuard> {
    if !SERIALIZE.load(Ordering::Relaxed) {
        return None;
    }
    begin_turn();
    Some(SerialGuard(()))
}

/// See `OffscreenGlContext::turn`.
pub struct GlTurn {
    egl: Egl,
    _lock: SerialGuard,
}

impl Drop for GlTurn {
    fn drop(&mut self) {
        // releasing the context flushes it; the next turn makes it current again (ANGLE re-syncs its state)
        self.egl.release_current();
    }
}

impl OffscreenGlContext {
    /// A turn on the GPU when GL is serialized (`SERIALIZE`): until the returned value drops, this context is
    /// current and no other thread uses GL. None (and nothing done) otherwise.
    pub fn turn(&self) -> Option<GlTurn> {
        let lock = serial()?;
        self.make_current_surfaceless();
        Some(GlTurn { egl: self.egl, _lock: lock })
    }
}
