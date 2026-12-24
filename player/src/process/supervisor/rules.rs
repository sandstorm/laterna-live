//! When the show is started again: how it ended (quit, stopped, crashed), and how often it may crash.

use std::collections::VecDeque;
use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;
use std::time::{Duration, Instant};

/// Starts again after at most this many crashes ...
const STARTS_AGAIN: usize = 3;
/// ... in this time; one more ends it.
const WITHIN: Duration = Duration::from_secs(60);

/// What Rust's runtime exits with after a panic that ended the process.
const PANIC_EXIT: i32 = 101;

/// How the show ended.
#[derive(Debug, PartialEq)]
pub enum Ending {
    /// as it was asked (quit, Ctrl+C, an error it said): the supervisor ends with this exit code
    Done(i32),
    /// by a crash: what ended it
    Crashed(String),
}

/// How a show that ended with `status` ended; `stop_asked`: the supervisor was asked to stop (it passed that on).
pub fn ending(status: ExitStatus, stop_asked: bool) -> Ending {
    if let Some(code) = status.code() {
        return match code {
            PANIC_EXIT if !stop_asked => Ending::Crashed("a panic".into()),
            code => Ending::Done(code),
        };
    }
    let signal = status.signal().unwrap_or(0);
    match signal {
        _ if stop_asked => Ending::Done(128 + signal),
        libc::SIGINT | libc::SIGTERM | libc::SIGHUP => Ending::Done(128 + signal),
        signal => Ending::Crashed(signal_name(signal)),
    }
}

fn signal_name(signal: i32) -> String {
    crate::process::crash_report::signal_name(signal).map_or_else(|| format!("signal {}", signal), str::to_string)
}

/// The crashes of the last minute.
#[derive(Default)]
pub struct Crashes {
    at: VecDeque<Instant>,
}

impl Crashes {
    /// One more crash `now`: whether the show starts again.
    pub fn one_more(&mut self, now: Instant) -> bool {
        self.at.retain(|at| now.duration_since(*at) < WITHIN);
        self.at.push_back(now);
        self.at.len() <= STARTS_AGAIN
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exited(code: i32) -> ExitStatus {
        ExitStatus::from_raw(code << 8)
    }

    fn killed(signal: i32) -> ExitStatus {
        ExitStatus::from_raw(signal)
    }

    #[test]
    fn what_counts_as_a_crash() {
        assert_eq!(ending(exited(0), false), Ending::Done(0), "quit");
        assert_eq!(ending(exited(1), false), Ending::Done(1), "an error it said: the same again would say it again");
        assert_eq!(ending(exited(101), false), Ending::Crashed("a panic".into()));
        assert_eq!(ending(killed(libc::SIGSEGV), false), Ending::Crashed("SIGSEGV".into()));
        assert_eq!(ending(killed(libc::SIGABRT), false), Ending::Crashed("SIGABRT".into()));
        assert_eq!(ending(killed(libc::SIGKILL), false), Ending::Crashed("SIGKILL".into()), "out of memory, or a force quit of a hanging one");
        assert_eq!(ending(killed(libc::SIGTERM), false), Ending::Done(128 + libc::SIGTERM), "kill: on purpose");
        assert_eq!(ending(killed(libc::SIGINT), false), Ending::Done(128 + libc::SIGINT));
        assert_eq!(ending(killed(libc::SIGSEGV), true), Ending::Done(128 + libc::SIGSEGV), "crashed while stopping: stopped");
        assert_eq!(ending(exited(101), true), Ending::Done(101));
    }

    #[test]
    fn three_crashes_a_minute() {
        let start = Instant::now();
        let mut crashes = Crashes::default();
        let at = |s: u64| start + Duration::from_secs(s);
        assert!(crashes.one_more(at(0)) && crashes.one_more(at(10)) && crashes.one_more(at(20)));
        assert!(!crashes.one_more(at(30)), "the fourth in a minute");
        let mut crashes = Crashes::default();
        assert!(crashes.one_more(at(0)) && crashes.one_more(at(10)) && crashes.one_more(at(20)));
        assert!(crashes.one_more(at(61)), "the first is more than a minute ago");
    }
}
