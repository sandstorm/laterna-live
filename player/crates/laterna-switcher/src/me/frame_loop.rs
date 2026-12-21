//! The frame loop: pace, commands, transitions, the sources' next frames, compose, present, publish; once a second
//! the statistics.

use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use laterna_algo_frametime::{self as timing, Stage};
use laterna_core::api::command::MeCommand;
use laterna_core::api::me_view::MeView;

use crate::source::{catch, SourceThread};
use super::handle::Cmd;
use super::me::{MAX_CRASHES, Me, Textures};
use super::outputs::OutSurface;

impl Me {
    /// The frame loop: pace → commands → program → keys → compose → present → publish, until told to quit.
    pub(super) fn run(&mut self, received: Receiver<Cmd>) {
        loop {
            self.health.begin_frame();
            self.pacing.next_tick();
            self.health.mark(Stage::Clock);
            self.show.refresh();
            let guard = self.gl.turn();
            self.health.mark(Stage::Turn);
            match catch(|| self.commands(&received)) {
                Ok(true) => break,
                Ok(false) => {}
                Err(e) => self.crash(e),
            }
            let (dt, missed) = self.pacing.since_last(self.outputs.window.as_deref());
            let late = self.age.frames > 0 && missed > 0 && self.age.started_at.elapsed().as_secs_f64() > 1.0;
            self.health.late(late, missed);
            let result = self.frame_or_crash(dt);
            drop(guard);
            if let Err(e) = result {
                self.stop(e, &received);
                break;
            }
            self.publish_view();
            self.pacing.wait(self.outputs.window.as_deref());
            self.health.mark(Stage::Pace);
            self.end_frame(dt, late);
        }
        self.close();
    }

    /// `frame`, with a crash in it counted: Err once the ME crashed MAX_CRASHES frames in a row, or the frame failed.
    fn frame_or_crash(&mut self, dt: Duration) -> Result<(), String> {
        match catch(|| self.frame(dt)) {
            Ok(result) => {
                self.health.frame_ok();
                result
            }
            Err(e) => {
                self.health.frame_crashed();
                self.crash(e.clone());
                // no output paced this frame
                std::thread::sleep(self.pacing.period());
                if self.health.crashes() < MAX_CRASHES { Ok(()) } else { Err(e) }
            }
        }
    }

    /// The ME stops for `error`: its view says so; the thread (and its frames) stay until its handle is dropped.
    fn stop(&mut self, error: String, received: &Receiver<Cmd>) {
        log::warn!("{}: stopped: {}", self.name, error);
        self.views.store(Arc::new(MeView { error: Some(error), ..(*self.views.load_full()).clone() }));
        for command in received.iter() {
            if matches!(command, Cmd::Quit) {
                break;
            }
        }
    }

    /// One frame, in the stages the timing shows: transitions, sources, compose, outputs, window, multiview.
    pub(super) fn frame(&mut self, dt: Duration) -> Result<(), String> {
        let mix = self.advance(dt);
        self.health.mark(Stage::Commands);
        let textures = self.tick_sources(dt)?;
        self.health.mark(Stage::Sources);
        self.health.poll_gpu(&self.gl.gl);
        self.health.gpu_begin(0);
        self.compose_feeds(mix, &textures);
        self.health.mark(Stage::Compose);
        self.health.gpu_end(0);
        self.health.gpu_begin(1);
        self.present_outputs();
        self.health.mark(Stage::Outputs);
        self.health.gpu_end(1);
        self.present_window();
        self.health.mark(Stage::Window);
        self.health.gpu_begin(2);
        self.multiview(&textures);
        self.health.gpu_end(2);
        self.health.mark(Stage::Multiview);
        Ok(())
    }

    /// The commands waiting, the outputs' retries and automix's next move; true: quit.
    pub(super) fn commands(&mut self, received: &Receiver<Cmd>) -> bool {
        for command in received.try_iter() {
            match command {
                Cmd::Me(command) => {
                    self.automix.operator(&command);
                    self.act(command)
                }
                Cmd::Auto(rate) => {
                    self.automix.operator(&MeCommand::Auto);
                    self.auto(Some(rate));
                }
                Cmd::Saved { scene, reload } => self.reload_saved(&scene, reload),
                Cmd::Edit { scene, param, value, reload } => self.edit_value(&scene, &param, value, reload),
                Cmd::FrameRate(fps) => self.pacing.set_frame_rate(fps),
                Cmd::Window(window) => self.set_window(window),
                Cmd::ReleaseWindow(released) => {
                    self.set_window(None);
                    let _ = released.send(());
                }
                Cmd::Route(routes, phase, ack) => {
                    let _ = ack.send(self.reroute(&routes, phase));
                }
                Cmd::Identify(asked) => {
                    let mine = asked.into_iter().filter(|ask| ask.route.me == self.name).collect();
                    if let Err(e) = self.outputs.identify.set(&self.gl.gl, mine, (self.width, self.height), self.pacing.frame_rate()) {
                        log::warn!("{}: test image: {}", self.name, e);
                    }
                }
                Cmd::Quit => return true,
            }
        }
        self.retry_step();
        if let Some(command) = self.automix_step() {
            self.act(command);
        }
        false
    }

    /// Presents to `window` from now on (None: to none).
    fn set_window(&mut self, window: Option<Arc<OutSurface>>) {
        if window.is_none() {
            // the window's surface is no longer this context's
            self.gl.make_current_surfaceless();
        }
        self.outputs.set_window(window);
        self.pacing.window_changed();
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
        self.keep_colors();
        self.follow_timeline_keys();
        self.age.frames += 1;
        self.tick_due_sources(dt);
        let auto = self.program.transition.running();
        let pvw = self.program.pvw.as_ref().filter(|_| auto);
        let keys = self.dsks.iter().filter(|key| key.state.level() > 0.0).filter_map(|key| key.src.as_ref());
        self.health.count_missed(self.program.pgm.iter().chain(pvw).chain(keys));
        let window = self.outputs.window.is_some();
        self.feeds.make(&self.gl.gl, self.outputs.routes(), window, (self.width, self.height))?;
        let (g, reader) = (&self.gl.gl, self.reader);
        let acquire = |source: &Option<Arc<SourceThread>>| source.as_ref().and_then(|source| source.acquire(g, reader));
        let timeline_keys = self.timeline_keys.iter().map(|key| key.source.acquire(g, reader)).collect();
        Ok(Textures { timeline_keys, pgm: acquire(&self.program.pgm), pvw: acquire(&self.program.pvw), keys: self.dsks.iter().map(|key| acquire(&key.src)).collect() })
    }

    /// The program's source renders every frame (or as capped), and keys on air. When the ME falls behind, the
    /// preview and the keys off air render only every 4th frame (not during AUTO: then the preview goes on air).
    fn tick_due_sources(&self, dt: Duration) {
        let auto = self.program.transition.running();
        let pvw_due = auto || dt <= self.pacing.period().mul_f64(1.25) || self.age.frames % 4 == 0;
        let tick = |source: &Arc<SourceThread>| source.tick(self.pacing.tick(), self.show.per_frame.cap(&source.name));
        if let Some(source) = &self.program.pgm {
            tick(source);
        }
        if let (Some(source), true) = (&self.program.pvw, pvw_due) {
            tick(source);
        }
        for key in &self.timeline_keys {
            tick(&key.source);
        }
        for key in &self.dsks {
            if let (Some(source), true) = (&key.src, key.state.shows() || pvw_due) {
                tick(source);
            }
        }
    }

    /// The frame's times into the second's statistics; once a second: what dropped and why, and the costs.
    pub(super) fn end_frame(&mut self, dt: Duration, late: bool) {
        let Some(second) = self.health.end_frame(dt, late) else { return };
        self.pacing.measured(second.fps as f64);
        if second.late > 0 {
            log::info!(
                "{}: {} late frame{} in the last second ({:.0} fps, the longest {:.0} ms; the busiest frame, ms: {})",
                self.name,
                second.late,
                if second.late == 1 { "" } else { "s" },
                second.fps,
                second.longest.as_secs_f64() * 1000.0,
                timing::describe(&second.worst)
            );
        }
        let cause = self.drop_cause(&second);
        self.health.end_second(second, cause);
        self.pacing.new_second();
        for source in self.sources() {
            if let Some(cost) = source.cost() {
                self.show.parts.costs.set(&source.name, cost);
            }
        }
    }
}
