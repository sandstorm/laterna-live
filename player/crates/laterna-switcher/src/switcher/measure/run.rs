//! The run: each patch on program and preview (the same running copy, so nothing else renders), the first second and
//! a half on air not counted (shaders compile, files load), then a sample a second. The last program / preview / SEL
//! are neither used nor changed, operator actions are ignored meanwhile. A patch that dropped frames is measured again
//! at the end: if it runs then, something else was in its way (the start, another program).

use std::time::{Duration, Instant};

use laterna_algo_frametime::Cost;
use laterna_core::api::command::MeCommand;
use laterna_core::show::ids::SceneId;
use laterna_core::api::me_view::MeView;
use laterna_core::api::snapshot::Snapshot;
use laterna_core::show::catalog::Scene;

use super::table::{self, Row, Sample};

const SETTLE: Duration = Duration::from_millis(1500);
const LOAD_LIMIT: Duration = Duration::from_secs(30);

pub struct Settings {
    /// seconds each patch is measured
    pub each: u64,
    /// only patches whose id contains one of these
    pub only: Vec<String>,
}

enum Phase {
    /// asked for at; whether it was put on preview too
    Loading(Instant, bool),
    /// on air since
    Settling(Instant),
    /// since; the seconds and drops the ME had counted at the last sample
    Measuring(Instant, u64, u64, Vec<Sample>),
}

pub struct Measure {
    /// the ME it runs on
    pub me: usize,
    settings: Settings,
    ids: Vec<String>,
    /// so many patches; the ids after them are measured again
    patches: usize,
    at: usize,
    phase: Option<Phase>,
    rows: Vec<Row>,
}

/// What the command loop does next for the run.
pub enum Next {
    Wait,
    Command(MeCommand),
    Say(String),
    Done,
}

impl Measure {
    pub fn new(me: usize, settings: Settings, scenes: &[Scene]) -> Result<Measure, String> {
        let wanted = |id: &String| settings.only.is_empty() || settings.only.iter().any(|part| id.contains(part.as_str()));
        let ids: Vec<String> = scenes.iter().map(|scene| scene.id.clone()).filter(wanted).collect();
        if ids.is_empty() {
            return Err(format!("measure: no patch matches {}", settings.only.join(", ")));
        }
        Ok(Measure { me, settings, patches: ids.len(), ids, at: 0, phase: None, rows: vec![] })
    }

    /// Called every round of the command loop with the show as last published.
    pub fn step(&mut self, snapshot: &Snapshot) -> Next {
        let Some(id) = self.ids.get(self.at).cloned() else { return Next::Done };
        let Some(view) = snapshot.mes.get(self.me).map(|m| &m.view) else { return Next::Wait };
        if let Some(e) = &view.error {
            self.ids.truncate(self.at + 1);
            return self.finish(Err(format!("the ME stopped: {}", e)), String::new());
        }
        let now = Instant::now();
        match &mut self.phase {
            None => {
                self.phase = Some(Phase::Loading(now, false));
                Next::Command(MeCommand::Program { scene: SceneId(id) })
            }
            Some(Phase::Loading(since, cued)) => {
                let (since, cued) = (*since, *cued);
                let note = snapshot.scene(&id).and_then(|(_, info)| info.note.clone());
                self.loading(id, view, since, cued, note)
            }
            Some(Phase::Settling(since)) => {
                if now - *since >= SETTLE {
                    self.phase = Some(Phase::Measuring(now, view.drops.seconds_seen(), view.drops.total(), vec![]));
                }
                Next::Wait
            }
            Some(Phase::Measuring(since, seconds, drops, samples)) => {
                if view.drops.seconds_seen() != *seconds {
                    let cost = snapshot.scene(&id).and_then(|(_, info)| info.cost);
                    samples.extend(sample(view, cost, snapshot.per_frame.cap(&id).fps, *drops));
                    (*seconds, *drops) = (view.drops.seconds_seen(), view.drops.total());
                }
                let timed_out = now - *since > Duration::from_secs(self.settings.each * 3 + 3);
                if samples.len() as u64 >= self.settings.each || timed_out {
                    let samples = std::mem::take(samples);
                    return self.finish_measured(samples, view);
                }
                Next::Wait
            }
        }
    }

    /// Waits for the patch on program, then puts it on preview too; it settles once both show it and nothing loads.
    /// `note`: what the show says about the patch, the reason when it does not go on air.
    fn loading(&mut self, id: String, view: &MeView, since: Instant, cued: bool, note: Option<String>) -> Next {
        let now = Instant::now();
        // (measured again right after itself: it is still on, and settles again)
        let on_air = view.program.as_ref().is_some_and(|program| program.scene.0 == id);
        if on_air && !cued {
            self.phase = Some(Phase::Loading(since, true));
            return Next::Command(MeCommand::Cue { scene: SceneId(id) });
        }
        let on_preview = view.preview.as_ref().is_some_and(|preview| preview.scene.0 == id);
        let gave_up = now - since > LOAD_LIMIT || (!on_air && now - since > Duration::from_secs(1) && view.loading.is_empty());
        if on_air && view.loading.is_empty() && on_preview {
            self.phase = Some(Phase::Settling(now));
        } else if gave_up {
            return self.finish(Err(note.unwrap_or("did not go on air".into())), String::new());
        }
        Next::Wait
    }

    /// The patch's samples are in: a row, with the ME's cause of drops if it dropped any.
    fn finish_measured(&mut self, samples: Vec<Sample>, view: &MeView) -> Next {
        let cause = if samples.iter().any(|s| s.dropped > 0) { view.drops.cause().to_string() } else { String::new() };
        let result = if samples.is_empty() { Err("rendered no frames".into()) } else { Ok(samples) };
        self.finish(result, cause)
    }

    /// The patch's row; one that dropped frames is measured again at the end, the second time replaces the first.
    fn finish(&mut self, result: Result<Vec<Sample>, String>, cause: String) -> Next {
        let mut row = Row { id: self.ids[self.at].clone(), result, cause, first: None };
        let text = format!("measured {}/{}: {}", self.at + 1, self.ids.len(), row.line(0).trim_end());
        if self.at < self.patches {
            if row.dropped() > 0.0 {
                self.ids.push(row.id.clone());
            }
            self.rows.push(row);
        } else if let Some(first) = self.rows.iter_mut().find(|r| r.id == row.id) {
            row.first = Some(first.dropped());
            *first = row;
        }
        self.at += 1;
        self.phase = None;
        Next::Say(text)
    }

    /// The table. `about`: the conditions, for its first line.
    pub fn report(&self, about: &str) -> String {
        table::report(&self.rows, about, self.patches, self.settings.each)
    }
}

/// A second's sample, once the ME has timings and the scene runs now (`cost`: its cost, and whether it runs);
/// `drops_before`: the ME's drops at the last sample.
fn sample(view: &MeView, cost: Option<(Cost, bool)>, cap_fps: f32, drops_before: u64) -> Option<Sample> {
    let (timing, Some((cost, true))) = (view.timing.as_ref()?, cost) else { return None };
    // the GPU's share of a second: the scene's renders and the ME's stages
    let mixer = timing.gpu.iter().flatten().sum::<Duration>().as_secs_f32() * timing.fps;
    let gpu = cost.gpu.unwrap_or_default().as_secs_f32() * cost.fps + mixer;
    let load = view.load(&cost, cap_fps, gpu)?;
    Some(Sample { fps: cost.fps, dropped: view.drops.total() - drops_before, cost, load })
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_algo_frametime::Load;

    #[test]
    fn the_worst_comes_first() {
        let s = |dropped, ms: f32, cpu: f32| Sample { fps: 50.0, dropped, cost: Cost { mean: Duration::from_secs_f32(ms / 1000.0), cpu: Duration::from_secs_f32(cpu / 1000.0), ..Default::default() }, load: Load { patch: ms / 20.0, mixer: 0.1, gpu: None } };
        let row = |id: &str, result| Row { id: id.into(), result, cause: String::new(), first: None };
        let mut m = Measure {
            me: 0,
            settings: Settings { each: 2, only: vec![] },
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
    }
}
