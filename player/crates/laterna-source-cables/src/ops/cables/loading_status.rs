//! Ops.Cables.LoadingStatus_v2

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::array::util::StrArray;

/// The player loads assets before the first frame, so the only loading job left when the op first runs
/// is its own "loadingStatusInit" (started in its constructor, finished after its first exe).
struct LoadingStatus {
    exe: PortId,
    play_timeline: PortId,
    next: PortId,
    finished_initial: PortId,
    loading: PortId,
    progress: PortId,
    jobs: PortId,
    loading_finished: PortId,
    init_pending: bool,
    first_time: bool,
    finished_once: bool,
}

pub fn loading_status_v2(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("exe");
    let play_timeline = b.in_bool("Play Timeline", true);
    b.in_bool("Console Logging", false);
    let next = b.out_trigger("Next");
    let finished_initial = b.out_number("Finished Initial Loading");
    let loading = b.out_number("Loading");
    let progress = b.out_number("Progress");
    let jobs = b.out_array("Jobs");
    let loading_finished = b.out_trigger("Trigger Loading Finished ");
    Box::new(LoadingStatus { exe, play_timeline, next, finished_initial, loading, progress, jobs, loading_finished, init_pending: true, first_time: true, finished_once: false })
}

impl LoadingStatus {
    fn update_status(&mut self, e: &mut Engine, progress: f64) {
        if !e.is_linked(self.exe) {
            return;
        }
        e.set_num(self.progress, progress);
        let not_finished = self.init_pending;
        let list: Vec<String> = if not_finished { vec!["loadingStatusInit".into()] } else { vec![] };
        e.set(self.jobs, Value::Obj(Rc::new(StrArray(list))));
        if not_finished {
            if self.first_time {
                e.timer.set_time(0.0);
                if e.bool(self.play_timeline) {
                    e.timer.play();
                } else {
                    e.timer.pause();
                }
            }
            self.first_time = false;
        } else {
            self.finished_once = true;
        }
        e.set_num(self.finished_initial, self.finished_once as i32 as f64);
        let was_loading = e.num(self.loading) != 0.0;
        if was_loading && !not_finished {
            e.trigger(self.loading_finished);
        }
        e.set_num(self.loading, not_finished as i32 as f64);
    }
}

impl Op for LoadingStatus {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // getProgress(): the share of finished jobs at the last checkStatus (before this op's own job
        // finished: the other jobs, all done)
        self.update_status(e, 0.0);
        e.trigger(self.next);
        if self.init_pending {
            self.init_pending = false;
            // loading.finished(id) -> checkStatus -> "finishedTask"
            self.update_status(e, 1.0);
        }
    }
}
