//! A crash says where it happened: when a signal ends the process (SIGSEGV, SIGBUS, SIGILL, SIGFPE, SIGABRT), what it
//! was, the thread and its stack go to stderr, this run's log file and the supervisor (supervisor/); then the signal
//! ends the process as it would have. A panic on the main thread (it ends the process) the same, with its stack; one
//! on another thread goes into the log.
//!
//! ```text
//! SIGSEGV in thread 'decklink 1' at address 0x0
//!    0 laterna +0x1b2c4 laterna::crash_report::stack +0x30
//!    1 libsystem_platform.dylib +0x3584 _sigtramp +0x38
//!    2 laterna +0x4c5d8 laterna_io_decklink::output::Output::schedule +0x1c4
//! ```
//!
//! (`atos -o laterna -l 0x100000000 0x1000004c5d8` or `addr2line -e laterna 0x4c5d8` for a line). In the signal
//! handler only what is safe there: no allocation, no lock of ours. `dladdr` may wait for the loader's lock: if it
//! hangs, an alarm ends the process all the same.

mod out;

use std::ffi::{c_int, c_void, CStr};
use std::fmt::Write;

use out::Out;
pub use out::also_to_log;

const SIGNALS: [c_int; 5] = [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGFPE, libc::SIGABRT];
/// The frames written of a stack.
const FRAMES: usize = 64;
/// A crash handler that takes longer hangs.
const HANGS_S: u32 = 5;

extern "C" {
    /// (macOS: libSystem; Linux: glibc)
    fn backtrace(buffer: *mut *mut c_void, size: c_int) -> c_int;
}

/// From now on a crash says where it happened.
pub fn install() {
    if let Some(fd) = crate::process::supervisor::crash_file() {
        out::also_to_supervisor(fd);
    }
    // (glibc loads its unwinder at the first call: now, not in a crash)
    let mut frames = [std::ptr::null_mut(); 1];
    unsafe { backtrace(frames.as_mut_ptr(), 1) };
    for signal in SIGNALS {
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = on_crash as *const () as usize;
            // (once: then the signal does what it would have)
            action.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK | libc::SA_RESETHAND;
            libc::sigemptyset(&mut action.sa_mask);
            libc::sigaction(signal, &action, std::ptr::null_mut());
        }
    }
    report_panics();
}

pub fn signal_name(signal: c_int) -> Option<&'static str> {
    Some(match signal {
        libc::SIGSEGV => "SIGSEGV",
        libc::SIGBUS => "SIGBUS",
        libc::SIGILL => "SIGILL",
        libc::SIGFPE => "SIGFPE",
        libc::SIGABRT => "SIGABRT",
        libc::SIGTRAP => "SIGTRAP",
        libc::SIGKILL => "SIGKILL",
        libc::SIGPIPE => "SIGPIPE",
        libc::SIGALRM => "SIGALRM",
        _ => return None,
    })
}

extern "C" fn on_crash(signal: c_int, info: *mut libc::siginfo_t, _: *mut c_void) {
    unsafe { libc::alarm(HANGS_S) };
    let mut out = Out::new();
    let _ = write!(out, "{} in thread '", signal_name(signal).unwrap_or("a signal"));
    thread_name(&mut out);
    out.bytes(b"'");
    if (signal == libc::SIGSEGV || signal == libc::SIGBUS) && !info.is_null() {
        let _ = write!(out, " at address {:p}", unsafe { (*info).si_addr() });
    }
    out.end_line();
    stack(&mut out);
    // (blocked until the handler returns; then the default ends the process)
    unsafe { libc::raise(signal) };
}

/// The crashing thread's name.
fn thread_name(out: &mut Out) {
    if is_main_thread() {
        return out.bytes(b"main");
    }
    let mut name = [0 as libc::c_char; 64];
    let named = unsafe { libc::pthread_getname_np(libc::pthread_self(), name.as_mut_ptr(), name.len()) } == 0;
    let len = name.iter().position(|&c| c == 0).unwrap_or(0);
    if named && len > 0 {
        out.bytes(unsafe { std::slice::from_raw_parts(name.as_ptr().cast(), len) });
    } else {
        out.bytes(b"unnamed");
    }
}

#[cfg(target_os = "macos")]
fn is_main_thread() -> bool {
    unsafe { libc::pthread_main_np() != 0 }
}

#[cfg(not(target_os = "macos"))]
fn is_main_thread() -> bool {
    unsafe { libc::syscall(libc::SYS_gettid) == libc::getpid() as libc::c_long }
}

/// The stack where it crashed, a line a frame: its module with the offset in it, its function (if the module names it).
fn stack(out: &mut Out) {
    let mut frames = [std::ptr::null_mut::<c_void>(); FRAMES];
    let n = unsafe { backtrace(frames.as_mut_ptr(), FRAMES as c_int) }.max(0) as usize;
    for (k, &at) in frames[..n].iter().enumerate() {
        let _ = write!(out, "  {:2} ", k);
        let mut info: libc::Dl_info = unsafe { std::mem::zeroed() };
        if unsafe { libc::dladdr(at, &mut info) } == 0 || info.dli_fname.is_null() {
            let _ = write!(out, "{:p}", at);
            out.end_line();
            continue;
        }
        let module = unsafe { CStr::from_ptr(info.dli_fname) }.to_bytes();
        out.bytes(module.rsplit(|&b| b == b'/').next().unwrap_or(module));
        let _ = write!(out, " +{:#x}", at as usize - info.dli_fbase as usize);
        if let Some(name) = (!info.dli_sname.is_null()).then(|| unsafe { CStr::from_ptr(info.dli_sname) }.to_str().ok()).flatten() {
            out.bytes(b" ");
            let _ = write!(out, "{:#}", rustc_demangle::demangle(name));
            let _ = write!(out, " +{:#x}", at as usize - info.dli_saddr as usize);
        }
        out.end_line();
    }
}

/// A panic on the main thread ends the process: written as a crash, with its stack. One on another thread: into the
/// log, and as before.
fn report_panics() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("unnamed");
        let message = info.payload().downcast_ref::<&str>().copied().or_else(|| info.payload().downcast_ref::<String>().map(String::as_str)).unwrap_or("?");
        let place = info.location().map_or(String::new(), |l| format!(" at {}:{}", l.file(), l.line()));
        if name != "main" {
            log::error!("panic in thread '{}'{}: {}", name, place, message);
            return before(info);
        }
        let mut out = Out::new();
        let _ = write!(out, "panic in thread 'main'{}: {}", place, message);
        out.end_line();
        let _ = write!(out, "{}", std::backtrace::Backtrace::force_capture());
        out.end_line();
    }));
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    /// The test run of this file's tests that crashes on purpose: in a process of its own (`a_crash_says_where`).
    const CRASH_HERE: &str = "LATERNA_TEST_CRASH_HERE";

    #[test]
    fn crashes_on_purpose() {
        if std::env::var_os(CRASH_HERE).is_none() {
            return;
        }
        super::install();
        std::thread::Builder::new()
            .name("crasher".into())
            .spawn(|| unsafe { std::ptr::read_volatile(std::ptr::null::<u64>()) })
            .unwrap()
            .join()
            .unwrap();
    }

    /// A thread that crashes: its name, what it was and its stack on stderr; the process ends by the signal.
    #[test]
    fn a_crash_says_where() {
        let me = std::env::current_exe().unwrap();
        let run = Command::new(me).args(["--exact", "process::crash_report::tests::crashes_on_purpose", "--nocapture", "--test-threads", "1"]).env(CRASH_HERE, "1").output().unwrap();
        let stderr = String::from_utf8_lossy(&run.stderr);
        use std::os::unix::process::ExitStatusExt;
        assert!(matches!(run.status.signal(), Some(libc::SIGSEGV) | Some(libc::SIGBUS)), "{:?}\n{}", run.status, stderr);
        assert!(stderr.contains("in thread 'crasher' at address 0x0"), "{}", stderr);
        assert!(stderr.contains("crashes_on_purpose"), "the crashing function in the stack:\n{}", stderr);
    }
}
