//! The frame loop: pace, commands, transitions, the sources' next frames, compose, present, publish; once a second
//! the statistics.

use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use laterna_algo_frametime::{self as timing, Stage};
use laterna_core::api::command::MeCommand;
use laterna_core::api::snapshot::MeView;

use crate::source::{catch, SourceThread};
use super::handle::Cmd;
use super::me::{MAX_CRASHES, Me, Textures};

impl Me {
    /// The frame loop: pace → commands → program → keys → compose → present → publish, until told to quit.
    pub(super) fn run(&mut self, rx: Receiver<Cmd>) {
        loop {
            self.health.begin_frame();
            self.pacing.next_tick();
            self.health.mark(Stage::Clock);
            self.scenes = self.show.catalog.scenes();
            self.per_frame = self.show.state.per_frame();
            let guard = self.gl.turn();
            self.health.mark(Stage::Turn);
            match catch(|| self.commands(&rx)) {
                Ok(true) => break,
                Ok(false) => {}
                Err(e) => self.crash(e),
            }
            let (dt, missed) = self.pacing.since_last(self.outputs.window.as_deref());
            let late = self.frame > 0 && missed > 0 && self.started.elapsed().as_secs_f64() > 1.0;
            self.health.late(late, missed);
            let res = match catch(|| self.frame(dt)) {
                Ok(r) => {
                    self.health.frame_ok();
                    r
                }
                Err(e) => {
                    self.health.frame_crashed();
                    self.crash(e.clone());
                    // no output paced this frame
                    std::thread::sleep(self.pacing.period());
                    if self.health.crashes() < MAX_CRASHES { Ok(()) } else { Err(e) }
                }
            };
            drop(guard);
            if let Err(e) = res {
                log::warn!("{}: stopped: {}", self.name, e);
                self.views.store(Arc::new(MeView { error: Some(e), ..(*self.views.load_full()).clone() }));
                // keep the thread (and its frames) until its handle is dropped
                for c in rx.iter() {
                    if matches!(c, Cmd::Quit) {
                        break;
                    }
                }
                break;
            }
            self.publish_view();
            self.pacing.wait(self.outputs.window.as_deref());
            self.health.mark(Stage::Pace);
            self.end_frame(dt, late);
        }
        self.close();
    }

    /// One frame, in the stages the timing shows: transitions, sources, compose, outputs, window, multiview.
    pub(super) fn frame(&mut self, dt: Duration) -> Result<(), String> {
        let mix = self.advance(dt);
        self.health.mark(Stage::Commands);
        let tex = self.tick_sources(dt)?;
        self.health.mark(Stage::Sources);
        self.health.poll_gpu(&self.gl.gl);
        self.health.gpu_begin(0);
        self.compose_feeds(mix, &tex);
        self.health.mark(Stage::Compose);
        self.health.gpu_end(0);
        self.health.gpu_begin(1);
        self.present_outputs();
        self.health.mark(Stage::Outputs);
        self.health.gpu_end(1);
        self.present_window();
        self.health.mark(Stage::Window);
        self.health.gpu_begin(2);
        self.multiview(&tex);
        self.health.gpu_end(2);
        self.health.mark(Stage::Multiview);
        Ok(())
    }

    /// The commands waiting, the outputs' retries and automix's next move; true: quit.
    pub(super) fn commands(&mut self, rx: &Receiver<Cmd>) -> bool {
        for c in rx.try_iter() {
            match c {
                Cmd::Me(c) => {
                    if let Some(m) = &mut self.automix {
                        match c {
                            MeCommand::Cut | MeCommand::Auto | MeCommand::Program(_) => m.operator_took(),
                            MeCommand::Cue(_) => m.operator_cued(),
                            _ => {}
                        }
                    }
                    self.act(c)
                }
                Cmd::Saved(id) => self.reload_saved(&id),
                Cmd::Edit { scene, param, value, on_air } => self.edit_value(&scene, &param, value, on_air),
                Cmd::Fps(fps) => self.pacing.set_fps(fps),
                Cmd::Window(w) => {
                    if w.is_none() {
                        // the window's surface is no longer this context's
                        self.gl.make_current_surfaceless();
                    }
                    self.outputs.set_window(w);
                    self.pacing.window_changed();
                }
                Cmd::Route(routes, phase, ack) => {
                    let _ = ack.send(self.reroute(&routes, phase));
                }
                Cmd::Identify(asked) => {
                    let mine = asked.into_iter().filter(|a| a.route.me == self.name).collect();
                    if let Err(e) = self.outputs.identify.set(&self.gl.gl, mine, (self.width, self.height), self.pacing.target_fps()) {
                        log::warn!("{}: test image: {}", self.name, e);
                    }
                }
                Cmd::Quit => return true,
            }
        }
        self.retry_step();
        if let Some(a) = self.automix_step() {
            self.act(a);
        }
        false
    }

    /// The transitions one frame on: AUTO (its mix; the take once it ends), the keys' fades, FTB.
    pub(super) fn advance(&mut self, dt: Duration) -> f64 {
        let (mix, done) = self.program.transition.step(Instant::now(), dt.as_secs_f64());
        if done {
            self.swap();
        }
        self.step_keys();
        mix
    }

    /// Finished loads to their place, the sources told to render their next frame (on their threads), the feeds'
    /// framebuffers made, and the sources' newest frames taken.
    pub(super) fn tick_sources(&mut self, dt: Duration) -> Result<Textures, String> {
        self.land();
        self.arm();
        self.rescale();
        self.frame += 1;
        // the program first: when the ME falls behind, the preview renders only every 4th frame (not during
        // AUTO: then it is going on air)
        let auto = self.program.transition.running();
        let pvw_due = auto || dt <= self.pacing.period().mul_f64(1.25) || self.frame % 4 == 0;
        // on air every frame (or as capped); behind: off-air keys like the preview
        let tick = |s: &Arc<SourceThread>| s.tick(self.pacing.tick(), self.per_frame.cap(&s.name));
        if let Some(s) = &self.program.pgm {
            tick(s);
        }
        if let (Some(s), true) = (&self.program.pvw, pvw_due) {
            tick(s);
        }
        for d in &self.keys {
            if let (Some(s), true) = (&d.src, d.state.shows() || pvw_due) {
                tick(s);
            }
        }
        let pvw = self.program.pvw.as_ref().filter(|_| auto);
        let keys = self.keys.iter().filter(|d| d.state.level() > 0.0).filter_map(|d| d.src.as_ref());
        self.health.count_missed(self.program.pgm.iter().chain(pvw).chain(keys));
        let window = self.outputs.window.is_some();
        self.feeds.make(&self.gl.gl, self.outputs.routes(), window, (self.width, self.height))?;
        let (g, r) = (&self.gl.gl, self.reader);
        Ok(Textures {
            pgm: self.program.pgm.as_ref().and_then(|s| s.acquire(g, r)),
            pvw: self.program.pvw.as_ref().and_then(|s| s.acquire(g, r)),
            keys: self.keys.iter().map(|d| d.src.as_ref().and_then(|s| s.acquire(g, r))).collect(),
        })
    }

    /// The frame's times into the second's statistics; once a second: what dropped and why, and the costs.
    pub(super) fn end_frame(&mut self, dt: Duration, late: bool) {
        let Some(w) = self.health.end_frame(dt, late) else { return };
        self.pacing.measured(w.fps as f64);
        if w.late > 0 {
            log::info!(
                "{}: {} late frame{} in the last second ({:.0} fps, the longest {:.0} ms; the busiest frame, ms: {})",
                self.name,
                w.late,
                if w.late == 1 { "" } else { "s" },
                w.fps,
                w.longest.as_secs_f64() * 1000.0,
                timing::describe(&w.worst)
            );
        }
        let cause = self.drop_cause(&w);
        self.health.end_second(cause);
        self.pacing.new_second();
        self.last_second = (Some(w), self.health.drops().clone());
        for s in self.sources() {
            if let Some(c) = s.cost() {
                self.show.costs.set(&s.name, c);
            }
        }
    }
}
