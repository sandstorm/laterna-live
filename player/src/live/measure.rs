//! `live --measure [seconds]`: every patch of the show goes on air for a moment, one after the other, and is measured
//! under the show's real conditions (its ME, outputs and window); then a table, the worst first. The last program /
//! preview / SEL are neither used nor changed, and operator actions are ignored meanwhile (Q twice ends it early).
//!
//! The same patch goes on preview too (the same running copy), so nothing else renders. The first second and a half on
//! air does not count (shaders compile, files load). A patch that dropped frames is measured again at the end: if it
//! runs then, something else was in its way (the start, another program).

use std::fmt::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use laterna_core::catalog::Scene;
use laterna_core::command::{MeCommand, SceneId};
use laterna_core::snapshot::Snapshot;
use laterna_algo_frametime::{Cost, Load};

const SETTLE: Duration = Duration::from_millis(1500);
const LOAD_LIMIT: Duration = Duration::from_secs(30);

pub struct Settings {
    /// seconds each patch is measured
    pub each: u64,
    /// only patches whose id contains one of these
    pub only: Vec<String>,
    /// the table goes here too
    pub out: Option<PathBuf>,
}

/// A second of a patch on air.
struct Sample {
    fps: f32,
    dropped: u64,
    cost: Cost,
    load: Load,
}

struct Row {
    id: String,
    /// the seconds measured, or why not
    result: Result<Vec<Sample>, String>,
    cause: String,
    /// measured again: the frames dropped a second the first time
    first: Option<f32>,
}

enum Phase {
    /// asked for at
    Loading(Instant, bool),
    /// on air since
    Settling(Instant),
    /// since; the seconds and drops the ME had counted at the last sample
    Measuring(Instant, u64, u64, Vec<Sample>),
}

pub struct Measure {
    pub me: usize,
    settings: Settings,
    ids: Vec<String>,
    /// so many patches; the ids after them are measured again
    patches: usize,
    at: usize,
    phase: Option<Phase>,
    rows: Vec<Row>,
}

pub enum Next {
    Wait,
    Command(MeCommand),
    Say(String),
    Done,
}

impl Measure {
    pub fn new(me: usize, settings: Settings, scenes: &[Scene]) -> Result<Measure, String> {
        let ids: Vec<String> = scenes.iter().map(|e| e.id.clone()).filter(|id| settings.only.is_empty() || settings.only.iter().any(|o| id.contains(o.as_str()))).collect();
        if ids.is_empty() {
            return Err(format!("measure: no patch matches {}", settings.only.join(", ")));
        }
        Ok(Measure { me, settings, patches: ids.len(), ids, at: 0, phase: None, rows: vec![] })
    }

    fn finish(&mut self, result: Result<Vec<Sample>, String>, cause: String) -> Next {
        let mut row = Row { id: self.ids[self.at].clone(), result, cause, first: None };
        let text = format!("measured {}/{}: {}", self.at + 1, self.ids.len(), row.line(0).trim_end());
        if self.at < self.patches {
            if row.dropped() > 0.0 {
                self.ids.push(row.id.clone());
            }
            self.rows.push(row);
        } else if let Some(r) = self.rows.iter_mut().find(|r| r.id == row.id) {
            row.first = Some(r.dropped());
            *r = row;
        }
        self.at += 1;
        self.phase = None;
        Next::Say(text)
    }

    /// Called every UI frame with the show as last published.
    pub fn step(&mut self, s: &Snapshot) -> Next {
        let Some(id) = self.ids.get(self.at).cloned() else { return Next::Done };
        let Some(v) = s.mes.get(self.me).map(|m| &m.view) else { return Next::Wait };
        let info = s.scene(&id).map(|(_, i)| i);
        if let Some(e) = &v.error {
            self.ids.truncate(self.at + 1);
            return self.finish(Err(format!("the ME stopped: {}", e)), String::new());
        }
        let now = Instant::now();
        let here = |p: Option<&String>| p == Some(&id);
        match &mut self.phase {
            None => {
                self.phase = Some(Phase::Loading(now, false));
                Next::Command(MeCommand::Program(SceneId(id)))
            }
            Some(Phase::Loading(since, cued)) => {
                // (measured again right after itself: it is still on, and settles again)
                let on_air = here(v.pgm.as_ref().map(|p| &p.0));
                if on_air && !*cued {
                    *cued = true;
                    return Next::Command(MeCommand::Cue(SceneId(id)));
                }
                if on_air && v.loading.is_empty() && here(v.pvw.as_ref().map(|p| &p.0)) {
                    self.phase = Some(Phase::Settling(now));
                } else if now - *since > LOAD_LIMIT || (!on_air && now - *since > Duration::from_secs(1) && v.loading.is_empty()) {
                    let why = info.and_then(|i| i.note.clone()).unwrap_or("did not go on air".into());
                    return self.finish(Err(why), String::new());
                }
                Next::Wait
            }
            Some(Phase::Settling(since)) => {
                if now - *since >= SETTLE {
                    self.phase = Some(Phase::Measuring(now, v.drops.seconds_seen, v.drops.total, vec![]));
                }
                Next::Wait
            }
            Some(Phase::Measuring(since, seconds, drops, samples)) => {
                if v.drops.seconds_seen != *seconds {
                    if let (Some(w), Some((cost, true))) = (&v.timing, info.and_then(|i| i.cost)) {
                        let mixer = w.gpu.iter().flatten().sum::<f32>() * w.fps;
                        let gpu = (cost.gpu_ms.unwrap_or(0.0) * cost.fps + mixer) / 1000.0;
                        if let Some(load) = v.load(&cost, s.per_frame.cap(&id).fps, gpu) {
                            samples.push(Sample { fps: cost.fps, dropped: v.drops.total - *drops, cost, load });
                        }
                    }
                    (*seconds, *drops) = (v.drops.seconds_seen, v.drops.total);
                }
                if samples.len() as u64 >= self.settings.each || now - *since > Duration::from_secs(self.settings.each * 3 + 3) {
                    let s = std::mem::take(samples);
                    let cause = if s.iter().any(|s| s.dropped > 0) { v.drops.cause.clone() } else { String::new() };
                    let r = if s.is_empty() { Err("rendered no frames".into()) } else { Ok(s) };
                    return self.finish(r, cause);
                }
                Next::Wait
            }
        }
    }

    /// The table; also written to the file asked for. `about`: the conditions, for its first line.
    pub fn report(&mut self, about: &str) -> String {
        self.rows.sort_by(|a, b| b.badness().total_cmp(&a.badness()));
        let wide = self.rows.iter().map(|r| r.id.chars().count()).max().unwrap_or(0).max(5);
        let mut t = format!("{}\n{} of {} patches measured, {} s each, the worst first\nsmooth: no frame dropped (a dropped frame: the picture before it stays on for one more)\n\n", about, self.rows.len(), self.patches, self.settings.each);
        let _ = writeln!(t, "{:wide$}  smooth  dropped/s  frames/s  headroom  limit    ms/frame   max  computing  waiting   GPU  mixer GPU", "patch");
        for r in &self.rows {
            t.push_str(&r.line(wide));
            if let Some(n) = r.first {
                let _ = writeln!(t, "{:wide$}    measured twice; {:.1} dropped/s the first time{}", "", n, if r.dropped() > 0.0 { "" } else { ": something else was in its way" });
            }
            if !r.cause.is_empty() {
                let _ = writeln!(t, "{:wide$}    {}", "", r.cause.replace(&format!("{} ", r.id), ""));
            }
        }
        if let Some(f) = &self.settings.out {
            let dir = f.parent().filter(|d| !d.as_os_str().is_empty());
            match dir.map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(f, &t)) {
                Ok(()) => {
                    let _ = writeln!(t, "\nwritten to {}", f.display());
                }
                Err(e) => {
                    let _ = writeln!(t, "\n{}: {}", f.display(), e);
                }
            }
        }
        t
    }
}

fn mean(s: &[Sample], f: impl Fn(&Sample) -> f32) -> f32 {
    s.iter().map(f).sum::<f32>() / s.len().max(1) as f32
}

impl Row {
    fn dropped(&self) -> f32 {
        self.result.as_ref().map_or(0.0, |s| mean(s, |s| s.dropped as f32))
    }

    /// Failed first, then by dropped frames, then by how full it is.
    fn badness(&self) -> f32 {
        match &self.result {
            Err(_) => f32::MAX,
            Ok(s) => mean(s, |s| s.dropped as f32) * 1000.0 + mean(s, |s| 1.0 - s.load.headroom().0),
        }
    }

    fn line(&self, wide: usize) -> String {
        let s = match &self.result {
            Err(e) => return format!("{:wide$}  FAILED: {}\n", self.id, e),
            Ok(s) => s,
        };
        let (ms, cpu) = (mean(s, |s| s.cost.mean_ms), mean(s, |s| s.cost.cpu_ms));
        let dropped = mean(s, |s| s.dropped as f32);
        let load = Load { patch: mean(s, |s| s.load.patch), mixer: mean(s, |s| s.load.mixer), gpu: s[0].load.gpu.map(|_| mean(s, |s| s.load.gpu.unwrap_or(0.0))) };
        let (room, limit) = load.headroom();
        let limit = if limit == "patch" && cpu < 0.5 * ms { "waiting" } else { limit };
        let gpu = s[0].cost.gpu_ms.map_or("–".into(), |_| format!("{:.1}", mean(s, |s| s.cost.gpu_ms.unwrap_or(0.0))));
        // the rest of the GPU's time goes to the mixes and the multiview
        let mixer_gpu = s[0].load.gpu.map_or("–".into(), |_| format!("{:.1}", mean(s, |s| (s.load.gpu.unwrap_or(0.0) * 1000.0 / s.cost.fps.max(1.0) - s.cost.gpu_ms.unwrap_or(0.0)).max(0.0))));
        format!(
            "{:wide$}  {:<6}  {:>9.1}  {:>8.1}  {:>6.0} %  {:<9}{:>7.1}  {:>5.1}  {:>9.1}  {:>7.1}  {:>4}  {:>9}\n",
            self.id,
            if dropped > 0.0 { "NO" } else { "yes" },
            dropped,
            mean(s, |s| s.fps),
            room * 100.0,
            limit,
            ms,
            s.iter().map(|s| s.cost.max_ms).fold(0.0, f32::max),
            cpu,
            (ms - cpu).max(0.0),
            gpu,
            mixer_gpu
        )
    }
}

impl super::Shell {
    /// A measuring run's next move; it alone switches.
    pub(super) fn measure_step(&mut self) {
        let Some(m) = self.measure.as_mut() else { return };
        let me = m.me;
        match m.step(&self.owner.handle().snapshot()) {
            Next::Wait => {}
            Next::Command(c) => self.me_command(me, c),
            Next::Say(s) => self.say(s),
            Next::Done => self.quit = true,
        }
    }

    /// The end of a measuring run, also an early one: its table.
    pub(super) fn measure_report(&mut self) {
        let (Some(mut m), Some(r)) = (self.measure.take(), &self.running) else { return };
        let b = &r.mes[m.me];
        let v = b.h.view.lock().unwrap().clone();
        let _turn = r.gl.turn();
        let window = match &b.out {
            Some(o) if o.visible => format!("output window {}", if o.window.fullscreen().is_some() { "fullscreen" } else { "(not fullscreen)" }),
            _ => "no output window".into(),
        };
        let about = format!("{} {}x{}, {:.1} ms a frame ({:.0}/s), {}, {}", b.h.name, b.h.frames.width, b.h.frames.height, v.pace_ms, 1000.0 / v.pace_ms.max(0.001), window, r.gl.gl.string(laterna_base_gl::RENDERER));
        println!("\n{}", m.report(&about));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worst_comes_first() {
        let s = |dropped, ms, cpu| Sample { fps: 50.0, dropped, cost: Cost { mean_ms: ms, cpu_ms: cpu, ..Default::default() }, load: Load { patch: ms / 20.0, mixer: 0.1, gpu: None } };
        let row = |id: &str, result| Row { id: id.into(), result, cause: String::new(), first: None };
        let out = std::env::temp_dir().join(format!("cn-measure-{}/a/t.txt", std::process::id()));
        let mut m = Measure {
            me: 0,
            settings: Settings { each: 2, only: vec![], out: Some(out.clone()) },
            ids: vec![String::new(); 4],
            patches: 4,
            at: 4,
            phase: None,
            rows: vec![row("light", Ok(vec![s(0, 1.0, 1.0)])), row("full", Ok(vec![s(0, 15.0, 14.0)])), row("drops", Ok(vec![s(4, 18.0, 2.0), s(0, 18.0, 2.0)])), row("broken", Err("no file".into()))],
        };
        // one that runs the second time replaces its first result
        m.ids = vec!["start".into()];
        (m.at, m.patches) = (0, 1);
        m.finish(Ok(vec![s(9, 18.0, 2.0)]), "x".into());
        assert_eq!(m.ids, ["start", "start"]);
        m.finish(Ok(vec![s(0, 0.5, 0.5)]), String::new());
        assert_eq!((m.ids.len(), m.rows.len()), (2, 5));
        let t = m.report("STAGE");
        assert!(t.contains("9.0 dropped/s the first time: something else"), "{}", t);
        let order: Vec<&str> = t.lines().skip(5).filter_map(|l| l.split_whitespace().next()).take(4).collect();
        assert_eq!(order, ["broken", "drops", "full", "light"], "{}", t);
        let drops = t.lines().find(|l| l.starts_with("drops")).unwrap();
        assert!(drops.contains("NO") && drops.contains("2.0") && drops.contains("waiting"), "{}", drops);
        assert!(std::fs::read_to_string(&out).unwrap().starts_with("STAGE"));
        let _ = std::fs::remove_dir_all(out.parent().unwrap().parent().unwrap());
    }
}
