//! A thread that says which ME or window no longer gets anywhere, and where it stopped; and which scene takes long to
//! load.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use arc_swap::ArcSwap;
use laterna_algo_frametime::Stage;
use laterna_core::api::me_view::MeView;
use laterna_core::show::config::MeName;
use laterna_core::show::ids::SceneId;

use crate::me::MeHandle;

/// No frame for this long: it hangs.
const HANGS: Duration = Duration::from_secs(3);
/// A patch that loads for this long is said to.
const LOADS_LONG: Duration = Duration::from_secs(10);

/// Something that should get somewhere all the time.
pub struct Watched {
    pub name: MeName,
    /// changes whenever it does; its lowest 8 bits: the stage an ME finished last (`crate::timing::Lap`)
    pub mark: Arc<AtomicU64>,
    /// the ME's view, for the patches it loads
    pub view: Option<Arc<ArcSwap<MeView>>>,
}

struct Seen {
    mark: u64,
    at: Instant,
    hangs: bool,
    /// the patches it loads, since when, and said so
    loading: (Vec<SceneId>, Instant, bool),
}

impl Seen {
    fn new(now: Instant) -> Seen {
        Seen { mark: 0, at: now, hangs: false, loading: (vec![], now, false) }
    }

    /// What there is to say now.
    fn look(&mut self, watched: &Watched, mark: u64, loading: Option<Vec<SceneId>>, now: Instant) -> Vec<String> {
        let mut said = vec![];
        if mark != self.mark {
            if self.hangs {
                said.push(format!("{}: goes on (it hung for {:.0} s)", watched.name, (now - self.at).as_secs_f64()));
            }
            (self.mark, self.at, self.hangs) = (mark, now, false);
        } else if !self.hangs && now - self.at >= HANGS {
            self.hangs = true;
            let after = Stage::ALL.get((mark & 0xff) as usize).filter(|_| watched.view.is_some()).map(|stage| format!("; the last thing it finished: {}", stage.name()));
            said.push(format!("{}: HANGS, nothing for {} s{}", watched.name, HANGS.as_secs(), after.unwrap_or_default()));
        }
        if let Some(scenes) = loading.filter(|scenes| *scenes != self.loading.0) {
            self.loading = (scenes, now, false);
        }
        if !self.loading.0.is_empty() && !self.loading.2 && now - self.loading.1 >= LOADS_LONG {
            self.loading.2 = true;
            said.push(format!("{}: {} loading for {} s now", watched.name, self.loading.0.iter().map(SceneId::as_str).collect::<Vec<_>>().join(", "), LOADS_LONG.as_secs()));
        }
        said
    }
}

/// What the switcher has watched: the MEs, the multiview, its own command loop and the main thread, by a thread of its own.
pub(super) struct Watchdog {
    /// Counts the command loop's rounds (`round`); a loop that stops counting hangs.
    desk_rounds: Arc<AtomicU64>,
    /// Counts the main thread's frames (`Switcher::alive`); watched only with windows.
    main_thread_frames: Arc<AtomicU64>,
    /// The thread. `None` before `watch`, while an ME starts again (`stop` … `watch`), and once closing.
    thread: Option<WatchdogThread>,
}

impl Watchdog {
    /// `main_thread_frames`: the counter `Switcher::alive` counts on.
    pub(super) fn new(main_thread_frames: Arc<AtomicU64>) -> Watchdog {
        Watchdog { desk_rounds: Default::default(), main_thread_frames, thread: None }
    }

    /// The command loop starts another round.
    pub(super) fn round(&self) {
        self.desk_rounds.fetch_add(0x100, Ordering::Relaxed);
    }

    /// Watches these MEs, the multiview (its mark), the command loop and (`windows`) the main thread from now on.
    pub(super) fn watch<'a>(&mut self, mes: impl Iterator<Item = &'a MeHandle>, multiview: Option<Arc<AtomicU64>>, windows: bool) {
        self.thread = None;
        let mut watched: Vec<Watched> = mes.map(|me| Watched { name: me.name.clone(), mark: me.frames.mark.clone(), view: Some(me.views.clone()) }).collect();
        watched.push(Watched { name: "commands".into(), mark: self.desk_rounds.clone(), view: None });
        watched.extend(multiview.map(|mark| Watched { name: "multiview".into(), mark, view: None }));
        if windows {
            watched.push(Watched { name: "the windows".into(), mark: self.main_thread_frames.clone(), view: None });
        }
        self.thread = Some(start(watched));
    }

    /// Stops watching (until the next `watch`).
    pub(super) fn stop(&mut self) {
        self.thread = None;
    }
}

/// The watching thread; watches until it is dropped.
pub struct WatchdogThread {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for WatchdogThread {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

/// Looks at `watched` every second and logs what hangs or loads long.
pub fn start(watched: Vec<Watched>) -> WatchdogThread {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let thread = std::thread::Builder::new().name("watchdog".into()).spawn(move || {
        let mut seen: Vec<Seen> = watched.iter().map(|_| Seen::new(Instant::now())).collect();
        while !stopped.load(Ordering::Relaxed) {
            std::thread::park_timeout(Duration::from_secs(1));
            for (watched, seen) in watched.iter().zip(&mut seen) {
                let loading = watched.view.as_ref().map(|view| view.load().loading.clone());
                for line in seen.look(watched, watched.mark.load(Ordering::Relaxed), loading, Instant::now()) {
                    log::warn!("{}", line);
                }
            }
        }
    });
    WatchdogThread { stop, thread: thread.ok() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_once_what_hangs() {
        let w = Watched { name: "LED".into(), mark: Default::default(), view: Some(Default::default()) };
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut s = Seen::new(t0);
        let outputs = 0x100 | Stage::Outputs as u64;
        assert!(s.look(&w, outputs, None, at(1)).is_empty());
        assert!(s.look(&w, outputs, None, at(3)).is_empty());
        assert_eq!(s.look(&w, outputs, None, at(4)), ["LED: HANGS, nothing for 3 s; the last thing it finished: outputs"]);
        assert!(s.look(&w, outputs, None, at(9)).is_empty(), "once");
        assert_eq!(s.look(&w, outputs + 0x100, Some(vec!["a/b".into()]), at(11)), ["LED: goes on (it hung for 10 s)"]);
        assert_eq!(s.look(&w, outputs + 0x200, None, at(21)), ["LED: a/b loading for 10 s now"]);
        assert!(s.look(&w, outputs + 0x300, Some(vec![]), at(22)).is_empty());
    }
}
