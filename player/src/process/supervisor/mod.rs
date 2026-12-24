//! The show runs in a process of its own, started by the one the operator started, the supervisor: when the show
//! crashes (a signal such as SIGSEGV, a panic that ends it), the supervisor starts it again at once, with the show that
//! ran and what was on air (state.json; a change of the last 2 to 10 s may not be in it yet), and the page says so once.
//! At most 3 times a minute: a show that crashes again and again stays ended and says so.
//!
//! A show that quits, says an error or is stopped (Ctrl+C, `kill`) ends the supervisor with its exit code. A start again
//! on purpose (restart.rs: another show, a new setup) replaces the show's program in the same process: the supervisor
//! does not notice it. Windows, menu and DeckLink cards are the show's; the supervisor only waits.
//!
//! LATERNA_NO_SUPERVISOR=1: the show runs in the process started (a debugger).

mod handover;
mod rules;
mod signals;

use std::io;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

pub use handover::{crash_file, show_runs, supervised};
use handover::Handover;
use rules::{Crashes, Ending};

use crate::cli::Cli;

/// A crashed show's process is gone at once; its cards and port are free a moment later.
const BEFORE_AGAIN: Duration = Duration::from_millis(300);

/// Whether this process supervises the show: one from the command line (not `measure`, `devices`, or a test run with
/// --seconds), not already supervised.
pub fn wanted(cli: &Cli) -> bool {
    cli.command.is_none() && cli.show.is_some() && cli.switcher.seconds.is_none() && !supervised() && std::env::var_os("LATERNA_NO_SUPERVISOR").is_none()
}

/// Runs the show as a process of its own until it ends without a crash: the exit code. None: there is no supervisor
/// (the show runs in this process).
pub fn run() -> Option<i32> {
    let handover = match Handover::new() {
        Ok(handover) => handover,
        Err(e) => {
            eprintln!("laterna: no supervisor ({}): a crash ends the show", e);
            return None;
        }
    };
    let exe = std::env::current_exe().ok()?;
    signals::pass_on();
    let start = |crash: Option<&Crash>| {
        let mut command = Command::new(&exe);
        command.args(std::env::args_os().skip(1));
        let (name, folder) = handover.env();
        command.env(name, folder);
        if let Some(crash) = crash {
            for (name, value) in crate::process::restart::after_crash(handover.show(), crash.note(), Some(crash.report.clone())) {
                match value {
                    Some(value) => command.env(name, value),
                    None => command.env_remove(name),
                };
            }
        }
        command.spawn()
    };
    Some(supervise(start, || handover.take_crash()))
}

/// A crash, as the next start hears of it.
struct Crash {
    /// the time of day, hh:mm
    at: String,
    /// what the crashed show wrote (what, which thread, its stack), else what ended it
    report: String,
}

impl Crash {
    /// For the page.
    fn note(&self) -> String {
        format!("Restarted after a crash at {}.", self.at)
    }
}

/// Starts the show (`start`, told the crash before) until it ends without a crash; `take_crash`: what it wrote then.
fn supervise(mut start: impl FnMut(Option<&Crash>) -> io::Result<Child>, take_crash: impl Fn() -> Option<String>) -> i32 {
    let mut crashes = Crashes::default();
    let mut crash = None;
    loop {
        let mut child = match start(crash.as_ref()) {
            Ok(child) => child,
            Err(e) => {
                eprintln!("laterna: the show does not start: {}", e);
                return 1;
            }
        };
        signals::show_is(child.id());
        if signals::stop_asked() {
            unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
        }
        let status = child.wait();
        signals::show_is(0);
        let how = match status.map(|status| rules::ending(status, signals::stop_asked())) {
            Ok(Ending::Done(code)) => return code,
            Ok(Ending::Crashed(how)) => how,
            Err(e) => {
                eprintln!("laterna: lost the show: {}", e);
                return 1;
            }
        };
        let report = take_crash().unwrap_or(how);
        let what = report.lines().next().unwrap_or_default().to_string();
        if !crashes.one_more(Instant::now()) {
            eprintln!("laterna: the show crashed ({}), the 4th time in a minute: not started again", what);
            return 1;
        }
        eprintln!("laterna: the show crashed ({}): starting it again", what);
        crash = Some(Crash { at: time_of_day(), report });
        std::thread::sleep(BEFORE_AGAIN);
    }
}

/// Now, hh:mm local time.
fn time_of_day() -> String {
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&now, &mut tm) }.is_null() {
        return "?".into();
    }
    format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    fn shell(script: &str) -> io::Result<Child> {
        Command::new("/bin/sh").args(["-c", script]).spawn()
    }

    /// A show that crashes at once is started 4 times (3 times again), then the supervisor gives up; each start after
    /// a crash hears of the one before.
    #[test]
    fn a_show_that_crashes_again_and_again() {
        let heard = RefCell::new(vec![]);
        let code = supervise(
            |crash| {
                heard.borrow_mut().push(crash.map(|c| (c.note(), c.report.clone())));
                shell("kill -SEGV $$")
            },
            || Some("SIGSEGV in thread 'decklink'\n  0 laterna".into()),
        );
        assert_eq!(code, 1);
        let heard = heard.into_inner();
        assert_eq!(heard.len(), 4);
        assert_eq!(heard[0], None, "the first start");
        let (note, report) = heard[1].clone().unwrap();
        assert!(note.starts_with("Restarted after a crash at ") && note.ends_with('.'), "{}", note);
        assert!(report.starts_with("SIGSEGV in thread 'decklink'"));
    }

    /// Crashed once, then quit: the supervisor ends as the show did.
    #[test]
    fn crashed_once_then_quit() {
        let starts = RefCell::new(0);
        let code = supervise(
            |_| {
                *starts.borrow_mut() += 1;
                shell(if *starts.borrow() == 1 { "exit 101" } else { "exit 3" })
            },
            || None,
        );
        assert_eq!((code, starts.into_inner()), (3, 2), "a panic, then an error it said");
    }
}
