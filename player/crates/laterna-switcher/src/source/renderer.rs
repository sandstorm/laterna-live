//! `Renderer`: a loaded source with its GL objects and where it is in time; renders a frame, blends between capped
//! renders (`copy_out`), frees it all.
//!
//! A capped scene (`FrameRateCap`, per scene in the show's state) renders at most `fps` frames a second, e.g. a slow
//! background at 2. Between its renders it holds the last frame or, with `blend`, crossfades from the render before
//! to the newest over the interval (one interval behind): a cheap blend per tick instead of the whole scene.

use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_algo_frametime::FrameTime;
use laterna_base_gl::{OffscreenGlContext, RenderTarget, ShareGroup};
use laterna_core::show::ids::ControlName;
use laterna_core::show::color_wheel::{ColorWheel, Harmony};
use laterna_core::show::palette::Palette;
use laterna_core::show::state::FrameRateCap;
use laterna_source::{ParamValue, SoundFollow, Source};

use crate::clock::Tick;
use crate::render::gpu_timer::GpuTimers;
use crate::render::mixer::Mixer;
use crate::playing::beat::{animation_value, Beat, Now};
use crate::timing::CostMeter;
use super::catch::catch;
use crate::frames::frame_ring::RING;
use super::link::{AUDIO, AUDIO_GAIN, Animations, ThreadLink};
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
    /// the scene's time instead of the one since `start` (`SourceThread::tick_at`)
    pub(super) scene_time: Option<f64>,
    /// the beat and the sound there, instead of the show's
    pub(super) heard: Option<Now>,
    pub(super) cap: FrameRateCap,
    /// the tick it rendered last (a capped one does not render every tick)
    pub(super) rendered: Option<FrameTime>,
    pub(super) vars: Vec<(ControlName, ParamValue)>,
    pub(super) animations: Animations,
    pub(super) beat: Option<Arc<Beat>>,
    /// its colours as they are set, and how they are connected
    pub(super) colors: ColorWheel,
    pub(super) harmony: Option<Harmony>,
    /// the colours of the ME that shows it, instead of its own
    pub(super) palette: Option<Arc<Palette>>,
    /// how strongly the beat and the sound move it (`AUDIO`)
    pub(super) level: f64,
    /// how strongly it hears the sound before `level` (`AUDIO_GAIN`)
    pub(super) gain: f64,
    /// the beat's time minus the show clock's (which is even; the moment a frame gets to render is not)
    pub(super) ahead: Option<f64>,
}

impl Renderer {
    /// The source of `spec` with its work target at the render size, the ring at the output size.
    pub(super) fn load(link: &ThreadLink, spec: &SourceSpec, group: ShareGroup) -> Result<Renderer, String> {
        let (width, height) = spec.size;
        let (render_width, render_height) = spec.scale.of(width, height);
        let ctx = OffscreenGlContext::new_shared(&group, render_width, render_height)?;
        let made = catch(|| -> Result<_, String> {
            let source = spec.loader.load(&ctx, &spec.file)?;
            let work = RenderTarget::new(&ctx.gl, render_width, render_height)?;
            let ring = (0..RING).map(|_| RenderTarget::new(&ctx.gl, width, height)).collect::<Result<Vec<_>, _>>()?;
            Ok((source, work, ring))
        });
        let (source, work, ring) = match made.and_then(|made| made) {
            Ok(made) => made,
            Err(e) => {
                ctx.destroy();
                return Err(e);
            }
        };
        let gpu = GpuTimers::new(&ctx, 1);
        // values set before it loaded apply from its first frame
        let (vars, animations, beat, harmony, palette) = {
            let mut state = link.state.lock();
            (std::mem::take(&mut state.vars), state.animations.clone(), state.beat.clone(), state.harmony, state.palette.clone())
        };
        let colors = ColorWheel::of(&source.params());
        Ok(Renderer {
            ctx,
            source: Some(source),
            work,
            ring,
            size: (width, height),
            render: (render_width, render_height),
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
            scene_time: None,
            heard: None,
            cap: FrameRateCap::default(),
            rendered: None,
            vars,
            animations,
            beat,
            colors,
            harmony,
            palette,
            level: 1.0,
            gain: 1.0,
            ahead: None,
        })
    }

    /// Waits for a tick it has not rendered (and that it is not held at); false: quit.
    pub(super) fn next_tick(&mut self, link: &ThreadLink) -> bool {
        let mut state = link.state.lock();
        loop {
            if state.quit {
                return false;
            }
            self.restart |= std::mem::take(&mut state.restart_clock);
            if state.fresh && !state.held {
                break;
            }
            link.wake.wait_for(&mut state, Duration::from_millis(200));
        }
        state.fresh = false;
        self.tick = state.tick;
        (self.scene_time, self.heard) = (state.scene_time, state.heard);
        if std::mem::take(&mut self.restart) {
            self.start = self.tick.at.plus(-1);
            // a capped scene shows its start at once
            self.rendered = None;
        }
        self.cap = state.cap;
        self.vars.append(&mut state.vars);
        self.animations = state.animations.clone();
        if self.beat.is_none() {
            self.beat = state.beat.clone();
        }
        let harmony = std::mem::replace(&mut self.harmony, state.harmony);
        let palette = std::mem::replace(&mut self.palette, state.palette.clone());
        if (harmony.is_some() && self.harmony.is_none()) || (palette.is_some() && self.palette.is_none()) {
            // each on its own again: as they are set (what was set since comes after)
            self.vars.splice(0..0, self.colors.values());
        }
        true
    }

    /// One tick: the source renders (unless capped and not due), its frame goes into the ring and is published.
    pub(super) fn frame(&mut self, link: &ThreadLink) -> Result<(), String> {
        let interval = self.cap_interval();
        // capped: render once the interval is over (a little early rather than a tick late)
        let due = self.first || self.since_rendered() >= interval * 0.95;
        if !due && !self.cap.blend {
            return Ok(());
        }
        let asked_for_turn = Instant::now();
        let turn = self.ctx.turn();
        let turn_wait = asked_for_turn.elapsed();
        // every frame of the ring being read (MEs behind): skip this tick
        let Some(ring_index) = link.frames.begin_write(&self.ctx.gl) else { return Ok(()) };
        let started = Instant::now();
        let cpu_before = thread_cpu();
        {
            let mut state = link.state.lock();
            state.busy = Some(started);
            if self.first {
                // (asked for while it loaded: not its start first)
                (self.scene_time, self.heard) = (state.scene_time, state.heard);
            }
        }
        self.gpu_timer_begin(due);
        if due {
            self.draw()?;
            self.rendered = Some(self.tick.at);
        }
        self.copy_out(ring_index, due, interval)?;
        if let Some(timers) = self.gpu.as_mut() {
            timers.end(0);
        }
        if self.first {
            // before the ME can see the ring
            link.state.lock().textures = std::array::from_fn(|i| self.ring[i].texture);
        }
        link.frames.publish(&self.ctx.gl, ring_index, false);
        drop(turn);
        let took = started.elapsed();
        if due {
            self.meter.add(took, thread_cpu().saturating_sub(cpu_before), turn_wait);
        }
        self.report(link, due.then_some(took));
        Ok(())
    }

    /// Seconds between two renders of a capped scene (0: every tick).
    fn cap_interval(&self) -> f64 {
        if self.cap.fps > 0.0 {
            1.0 / self.cap.fps as f64
        } else {
            0.0
        }
    }

    /// Seconds of the show clock since the last render (MAX: none yet).
    fn since_rendered(&self) -> f64 {
        self.rendered.map_or(f64::MAX, |rendered| self.tick.at.seconds_since(rendered))
    }

    /// Reads the GPU time of an earlier frame; times this one if it renders.
    fn gpu_timer_begin(&mut self, due: bool) {
        let Some(timers) = self.gpu.as_mut() else { return };
        let mut finished = [None];
        timers.poll(&self.ctx.gl, &mut finished);
        if let Some(gpu_time) = finished[0] {
            self.meter.add_gpu(gpu_time);
        }
        if due {
            timers.begin(0);
        }
    }

    /// What the handle reads after a frame: not busy, the out animation's length, the render time (`took`: it
    /// rendered), the last second's cost.
    fn report(&mut self, link: &ThreadLink, took: Option<Duration>) {
        let out_seconds = self.source.as_ref().and_then(|source| source.number("outSeconds")).filter(|n| *n > 0.0);
        let cost = self.meter.window();
        let mut state = link.state.lock();
        state.busy = None;
        state.out_seconds = out_seconds;
        if let Some(took) = took {
            state.took = took;
        }
        if cost.is_some() {
            state.cost = cost;
        }
    }

    /// The source renders its frame into `work`, with the values set since, those that follow the beat, and its colours
    /// connected or in the palette of its ME.
    fn draw(&mut self) -> Result<(), String> {
        let time = match self.scene_time {
            Some(time) => time,
            None if self.first => 0.0,
            None => self.tick.at.seconds_since(self.start).max(0.0),
        };
        self.take_audio_level();
        self.pass_sound_follow();
        for (name, value) in &self.vars {
            self.colors.set(name, value);
        }
        let now = self.beat_now();
        let moving = now.as_ref().map_or(vec![], |now| self.animation_values(now));
        let colors = match (&self.palette, self.harmony) {
            (Some(palette), _) => {
                let kept = now.as_ref().map_or(vec![], |now| palette.moving(|animation, name, level| animation_value(animation, name, now, level)));
                palette.applied(&self.colors, &kept)
            }
            (None, Some(harmony)) => self.colors.connected(harmony, &moving),
            (None, None) => vec![],
        };
        self.vars.extend(moving);
        self.vars.extend(colors);
        let (source, vars, fbo) = (self.source.as_mut().expect("loaded"), &mut self.vars, self.work.fbo);
        catch(|| {
            for (name, value) in vars.drain(..) {
                source.set_param(name.as_str(), &value);
            }
            source.frame(time, fbo);
        })
    }

    /// `AUDIO` and `AUDIO_GAIN` among the values set: how strongly the beat and the sound move the scene, kept; the
    /// source hears the sound at both (the gain does not move the values that follow the beat: it calibrates what the
    /// scene makes of the sound itself).
    fn take_audio_level(&mut self) {
        let last = |vars: &[(ControlName, ParamValue)], wanted: &str| vars.iter().rev().find(|(name, _)| *name == *wanted).map(|(_, value)| value.as_f64().unwrap_or(1.0));
        let (level, gain) = (last(&self.vars, AUDIO), last(&self.vars, AUDIO_GAIN));
        if level.is_none() && gain.is_none() {
            return;
        }
        self.level = level.unwrap_or(self.level);
        self.gain = gain.unwrap_or(self.gain);
        self.vars.retain(|(name, _)| *name != AUDIO && *name != AUDIO_GAIN);
        self.source.as_mut().expect("loaded").set_audio_level((self.level * self.gain) as f32);
    }

    /// How fast the scene's spectrums follow the sound: the show's attack and release.
    fn pass_sound_follow(&mut self) {
        let follow = self.beat.as_ref().map(|beat| beat.settings()).map(|settings| SoundFollow { attack: settings.attack, release: settings.release });
        self.source.as_mut().expect("loaded").set_sound_follow(follow);
    }

    /// The beat and the sound at this frame (None: nothing follows them).
    fn beat_now(&mut self) -> Option<Now> {
        let beat = self.beat.as_ref().filter(|_| !self.animations.is_empty() || self.palette.is_some())?;
        if self.heard.is_some() {
            return self.heard;
        }
        let ahead = smoothed_ahead(self.ahead, beat.time() - self.tick.seconds().as_f64());
        self.ahead = Some(ahead);
        Some(beat.at(self.tick.seconds(), self.tick.seconds().as_f64() + ahead))
    }

    /// The values that follow the beat or the sound, `now`.
    fn animation_values(&self, now: &Now) -> Vec<(ControlName, ParamValue)> {
        self.animations.iter().map(|(name, animation)| (name.clone(), animation_value(animation, name, now, self.level))).collect()
    }

    /// Frees what the source holds (in a turn; a crash in it is left out).
    pub(super) fn drop_source(&mut self) {
        let _turn = self.ctx.turn();
        let source = self.source.take();
        let _ = catch(|| drop(source));
    }

    /// Frees what this source made (textures are shared: they would outlive the context).
    pub(super) fn free(mut self, link: &ThreadLink) {
        let turn = self.ctx.turn();
        if turn.is_none() {
            self.ctx.make_current_surfaceless();
        }
        drop(self.source.take());
        let g = &self.ctx.gl;
        if let Some(timers) = self.gpu.as_mut() {
            timers.delete();
        }
        link.frames.delete(g);
        self.work.delete(g);
        if let Some((previous, newest)) = self.blend.take() {
            previous.delete(g);
            newest.delete(g);
        }
        for target in self.mid.take().into_iter().chain(std::mem::take(&mut self.ring)) {
            target.delete(g);
        }
        if let Some(mixer) = self.mixer.take() {
            mixer.delete(g);
        }
        self.ctx.destroy();
        drop(turn);
    }
}

/// The beat's time minus the show clock's, smoothed: the show clock is even, the moment a frame gets to render is
/// not. A jump of more than 0.2 s is taken at once.
fn smoothed_ahead(before: Option<f64>, measured: f64) -> f64 {
    match before {
        Some(before) if (measured - before).abs() <= 0.2 => before + 0.05 * (measured - before),
        _ => measured,
    }
}
