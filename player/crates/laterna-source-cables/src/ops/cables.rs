//! Ops.Cables.* (and their old names Ops.Patch.*): patch functions, callbacks, loading status, UI mode, asset paths.

use crate::engine::{Builder, Dir, Engine, Kind, Op, OpId, PortId, Value, var_key};
use crate::ops::Registry;
use crate::ops::array::util::StrArray;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use std::rc::Rc;

// Ops.Cables.LoadingStatus_v2 ----------------------------------------------------------------------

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

/// Ops.Cables.UIMode: not in the editor, no overlay, no remote viewer, not standalone
pub fn ui_mode(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[ON("UI", 0.0), ON("Overlay Mode", 0.0), ON("Remote Viewer", 0.0), ON("Is Standalone", 0.0), ON("Canvas Mode", 0.0), ON("Patch Field Visible", 0.0)], true, |c, ev| {
        if ev == Ev::Init {
            c.set_bool(0, false);
            c.set_bool(1, false);
            c.set_bool(2, false);
            c.set_bool(3, false);
            c.setv(4, Value::None);
        }
    })
}

/// Ops.Cables.AssetPathURL: getFilePath(getAssetPath() + filename) of an exported patch ("assets/")
pub fn asset_path_url(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("Filename", ""), OS("Path")], true, |c, ev| {
        if matches!(ev, Ev::Init | Ev::Change(0)) {
            let f = c.s(0);
            let p = if f.is_empty() { String::new() } else { format!("assets/{f}").replacen("//", "/", 1) };
            c.setv(1, Value::Str(p.into()));
        }
    })
}

// Ops.Cables.Function (Ops.Patch.Function) / Ops.Cables.CallBack_v2 (Ops.Patch.CallBack_v2) -------

struct Function {
    op: OpId,
    name: PortId,
    button: PortId,
    next: PortId,
}

pub fn function(b: &mut Builder) -> Box<dyn Op> {
    // a TYPE_VALUE port with string display; Port default 0.0
    let name = b.e.add_port(b.op, "Function Name", Dir::In, Kind::Value, Value::Num(0.0));
    Box::new(Function { op: b.op, name, button: b.in_trigger("trigger"), next: b.out_trigger("Next") })
}

impl Op for Function {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name {
            // op.patch.config[name] = triggered (old names stay registered)
            let name = var_key(e.get(self.name));
            e.set_function(&name, self.op);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.button {
            e.trigger(self.next);
        }
    }
    fn called(&mut self, e: &mut Engine, _args: &Value) {
        e.trigger(self.next);
    }
}

struct CallBackV2 {
    exe: PortId,
    name: PortId,
    params: [PortId; 3],
    values: [Value; 3],
}

pub fn callback_v2(b: &mut Builder) -> Box<dyn Op> {
    Box::new(CallBackV2 {
        exe: b.in_trigger("exe"),
        name: b.in_string("Callback Name", "myFunction"),
        params: [b.in_string("Parameter 1", ""), b.in_string("Parameter 2", ""), b.in_string("Parameter 3", "")],
        values: [Value::Num(0.0), Value::Num(0.0), Value::Num(0.0)],
    })
}

impl Op for CallBackV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if let Some(i) = self.params.iter().position(|&q| q == p) {
            self.values[i] = e.get(p).clone();
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exe {
            // patch.config[name](values); without such a function cables only logs. Functions the
            // embedding page puts into patch.config do not exist in the player.
            let name = var_key(e.get(self.name));
            let args = Value::Obj(Rc::new(self.values.to_vec()));
            e.call_function(&name, &args);
        }
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Cables.AssetPathURL", asset_path_url);
    r.insert("Ops.Cables.CallBack_v2", callback_v2);
    r.insert("Ops.Cables.Function", function);
    r.insert("Ops.Cables.LoadingStatus_v2", loading_status_v2);
    r.insert("Ops.Cables.UIMode", ui_mode);
    r.insert("Ops.Patch.CallBack_v2", callback_v2);
    r.insert("Ops.Patch.Function", function);
}
