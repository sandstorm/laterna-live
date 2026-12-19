//! `Renderer`: a loaded source with its GL objects and where it is in time; renders a frame, blends between capped
//! renders (`copy_out`), frees it all.

use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_algo_frametime::FrameTime;
use laterna_base_gl::{OffscreenGlContext, RenderTarget, ShareGroup};
use laterna_core::show::state::FrameRateCap;
use laterna_source::{ParamValue, Source};

use crate::clock::Tick;
use crate::render::gpu_timer::GpuTimers;
use crate::render::mixer::Mixer;
use crate::show::beat::{follow_value, Beat};
use crate::timing::CostMeter;
use super::catch::catch;
use super::frame_ring::RING;
use super::link::{AUDIO, Follows, ThreadLink};
use super::source_thread::SourceSpec;
use super::thread::thread_cpu;

/// A loaded source with its GL objects and where it is in time.
pub(super) struct Renderer {
    pub(super) ctx: OffscreenGlContext,
    pub(super) source: Option<Box<dyn Source>>,
    /// what the source renders into, at the render size
    pub(super) work: RenderTarget,
    /// the frame ring's textures, at the output size
    pub(super) ring: Vec<RenderTarget>,
    /// the output size and the render size
    pub(super) size: (i32, i32),
    pub(super) render: (i32, i32),
    pub(super) dither: bool,
    /// with a capped blend: the previous and the newest render (at the render size); scaled: their blend before it is
    /// scaled up
    pub(super) blend: Option<(RenderTarget, RenderTarget)>,
    pub(super) mid: Option<RenderTarget>,
    pub(super) mixer: Option<Mixer>,
    pub(super) gpu: Option<GpuTimers>,
    pub(super) meter: CostMeter,
    pub(super) first: bool,
    /// the show clock's frame at which the scene's time is 0 (set again at the next tick when `restart`)
    pub(super) start: FrameTime,
    pub(super) restart: bool,
    pub(super) tick: Tick,
    pub(super) cap: FrameRateCap,
    /// the tick it rendered last (a capped one does not render every tick)
    pub(super) rendered: Option<FrameTime>,
    pub(super) vars: Vec<(String, ParamValue)>,
    pub(super) follows: Follows,
    pub(super) beat: Option<Arc<Beat>>,
    /// how strongly the beat and the sound move it (`AUDIO`)
    pub(super) level: f64,
    /// the beat's time minus the show clock's (which is even; the moment a frame gets to render is not)
    pub(super) ahead: Option<f64>,
}

impl Renderer {
    /// The source of `spec` with its work target at the render size, the ring at the output size.
    pub(super) fn load(sh: &ThreadLink, spec: &SourceSpec, group: ShareGroup) -> Result<Renderer, String> {
        let (w, h) = spec.size;
        let (rw, rh) = spec.scale.of(w, h);
        let ctx = OffscreenGlContext::new_shared(&group, rw, rh)?;
        let made = catch(|| -> Result<_, String> {
            let source = spec.loader.load(&ctx, &spec.file)?;
            let work = RenderTarget::new(&ctx.gl, rw, rh)?;
            let ring = (0..RING).map(|_| RenderTarget::new(&ctx.gl, w, h)).collect::<Result<Vec<_>, _>>()?;
            Ok((source, work, ring))
        });
        let (source, work, ring) = match made.and_then(|r| r) {
            Ok(v) => v,
            Err(e) => {
                ctx.destroy();
                return Err(e);
            }
        };
        let gpu = GpuTimers::new(&ctx, 1);
        // values set before it loaded apply from its first frame
        let (vars, follows, beat) = {
            let mut s = sh.state.lock();
            (std::mem::take(&mut s.vars), s.follows.clone(), s.beat.clone())
        };
        Ok(Renderer {
            ctx,
            source: Some(source),
            work,
            ring,
            size: (w, h),
            render: (rw, rh),
            dither: spec.scale.dither,
            blend: None,
            mid: None,
            mixer: None,
            gpu,
            meter: CostMeter::default(),
            first: true,
            start: Tick::default().at,
            restart: true,
            tick: Tick::default(),
            cap: FrameRateCap::default(),
            rendered: None,
            vars,
            follows,
            beat,
            level: 1.0,
            ahead: None,
        })
    }

    /// Waits for a tick it has not rendered (and that it is not held at); false: quit.
    pub(super) fn next_tick(&mut self, sh: &ThreadLink) -> bool {
        let mut s = sh.state.lock();
        loop {
            if s.quit {
                return false;
            }
            self.restart |= std::mem::take(&mut s.restart_clock);
            if s.fresh && !s.held {
                break;
            }
            sh.wake.wait_for(&mut s, Duration::from_millis(200));
        }
        s.fresh = false;
        self.tick = s.tick;
        if std::mem::take(&mut self.restart) {
            self.start = self.tick.at.plus(-1);
            // a capped scene shows its start at once
            self.rendered = None;
        }
        self.cap = s.cap;
        self.vars.append(&mut s.vars);
        self.follows = s.follows.clone();
        true
    }

    /// One tick: the source renders (unless capped and not due), its frame goes into the ring and is published.
    pub(super) fn frame(&mut self, sh: &ThreadLink) -> Result<(), String> {
        // capped: render once the interval is over (a little early rather than a tick late)
        let interval = if self.cap.fps > 0.0 { 1.0 / self.cap.fps as f64 } else { 0.0 };
        let since = self.rendered.map_or(f64::MAX, |r| self.tick.at.seconds_since(r));
        let due = self.first || since >= interval * 0.95;
        if !due && !self.cap.blend {
            return Ok(());
        }
        let t_turn = Instant::now();
        let turn = self.ctx.turn();
        let turn_wait = t_turn.elapsed();
        // every frame of the ring being read (MEs behind): skip this tick
        let Some(i) = sh.frames.begin_write(&self.ctx.gl) else { return Ok(()) };
        let t = Instant::now();
        let cpu = thread_cpu();
        sh.state.lock().busy = Some(t);
        if let Some(gt) = self.gpu.as_mut() {
            let mut out = [None];
            gt.poll(&self.ctx.gl, &mut out);
            if let Some(t) = out[0] {
                self.meter.add_gpu(t);
            }
            if due {
                gt.begin(0);
            }
        }
        if due {
            self.draw()?;
            self.rendered = Some(self.tick.at);
        }
        self.copy_out(i, due, interval)?;
        if let Some(gt) = self.gpu.as_mut() {
            gt.end(0);
        }
        let g = &self.ctx.gl;
        if self.first {
            // before the ME can see the ring
            sh.state.lock().textures = std::array::from_fn(|i| self.ring[i].texture);
        }
        sh.frames.publish(g, i, false);
        drop(turn);
        let took = t.elapsed();
        if due {
            self.meter.add(took, thread_cpu().saturating_sub(cpu), turn_wait);
        }
        let out = self.source.as_ref().and_then(|c| c.number("outSeconds")).filter(|n| *n > 0.0);
        let mut s = sh.state.lock();
        s.busy = None;
        s.out_seconds = out;
        if due {
            s.took = took;
        }
        if let Some(c) = self.meter.window() {
            s.cost = Some(c);
        }
        Ok(())
    }

    /// The source renders its frame into `work`, with the values set since and those that follow the beat.
    fn draw(&mut self) -> Result<(), String> {
        let time = if self.first { 0.0 } else { self.tick.at.seconds_since(self.start).max(0.0) };
        let (level, source) = (&mut self.level, self.source.as_mut().expect("loaded"));
        self.vars.retain(|(n, v)| {
            if n == AUDIO {
                *level = v.as_f64().unwrap_or(1.0);
                source.set_audio_level(*level as f32);
            }
            n != AUDIO
        });
        if let Some(b) = self.beat.as_ref().filter(|_| !self.follows.is_empty()) {
            let d = b.time() - self.tick.seconds();
            let a = self.ahead.map_or(d, |a| if (d - a).abs() > 0.2 { d } else { a + 0.05 * (d - a) });
            self.ahead = Some(a);
            let now = b.now(self.tick.seconds() + a);
            self.vars.extend(self.follows.iter().map(|(n, f)| (n.clone(), follow_value(f, n, &now, self.level))));
        }
        let (source, vars, fbo) = (self.source.as_mut().expect("loaded"), &mut self.vars, self.work.fbo);
        catch(|| {
            for (n, v) in vars.drain(..) {
                source.set_param(&n, &v);
            }
            source.frame(time, fbo);
        })
    }

    /// Frees what the source holds (in a turn; a crash in it is left out).
    pub(super) fn drop_source(&mut self) {
        let _turn = self.ctx.turn();
        let source = self.source.take();
        let _ = catch(|| drop(source));
    }

    /// Frees what this source made (textures are shared: they would outlive the context).
    pub(super) fn free(mut self, sh: &ThreadLink) {
        let turn = self.ctx.turn();
        if turn.is_none() {
            self.ctx.make_current_surfaceless();
        }
        drop(self.source.take());
        let g = &self.ctx.gl;
        if let Some(gt) = self.gpu.as_mut() {
            gt.delete();
        }
        sh.frames.delete(g);
        self.work.delete(g);
        if let Some((a, b)) = self.blend.take() {
            a.delete(g);
            b.delete(g);
        }
        for t in self.mid.take().into_iter().chain(std::mem::take(&mut self.ring)) {
            t.delete(g);
        }
        if let Some(m) = self.mixer.take() {
            m.delete(g);
        }
        self.ctx.destroy();
        drop(turn);
    }
}
