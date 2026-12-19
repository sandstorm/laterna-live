//! A source's thread: loads the content, then renders a frame per tick it is asked for (`Renderer::frame`) into the
//! frame ring, until the handle is dropped; then it frees what it made.

use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, GLuint, OffscreenGlContext, RenderTarget, ShareGroup};
use laterna_content::Content;

use crate::content_loader::ContentLoader;
use crate::mixer::Mixer;

use crate::beat::Beat;
use crate::clock::Tick;
use crate::frame_ring::RING;
use crate::me::{say, Log};
use super::{catch, Follows, SourceSpec, Status, ThreadLink, AUDIO};
use crate::gpu_timer::GpuTimers;
use crate::timing::CostMeter;
use crate::show_state::FrameRateCap;

/// The stack of a source's thread: a cables patch's triggers recurse one level per op of a chain, so a long one needs
/// more than a thread's default 2 MB (the main thread has 8). Only what is used takes memory.
pub const STACK: usize = 16 << 20;

/// What this thread has computed so far, ms (waiting does not count).
fn thread_cpu_ms() -> f64 {
    let mut t: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    t.tv_sec as f64 * 1000.0 + t.tv_nsec as f64 / 1e6
}

/// The thread: load, render until told to quit, keep the last frame of a crash, free.
pub fn run(sh: &ThreadLink, spec: &SourceSpec, group: ShareGroup, log: &Log, tag: &str) -> Result<(), String> {
    let t0 = Instant::now();
    let guard = gl::serial();
    let mut r = Renderer::load(sh, spec, group)?;
    if guard.is_some() {
        // serialized GL: the context is current only during a turn
        r.ctx.release_current();
    }
    drop(guard);
    let load_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let note = r.content.as_ref().and_then(|c| c.note());
    sh.state.lock().unwrap().params = r.content.as_ref().map(|c| c.params()).unwrap_or_default();
    say(log, format!("{}loaded {} ({:.0} ms){}", tag, spec.name, load_ms, note.as_ref().map(|n| format!(", {}", n)).unwrap_or_default()));
    let mut failed = None;
    loop {
        // the first frame at once (also when held), then one per tick
        if !r.first && !r.next_tick(sh) {
            break;
        }
        match r.frame(sh) {
            Ok(()) => {}
            Err(e) => {
                failed = Some(e);
                break;
            }
        }
        if let Some(c) = r.content.as_mut() {
            for l in c.take_log() {
                say(log, format!("{}{}: {}", tag, spec.name, l));
            }
        }
        if std::mem::take(&mut r.first) {
            let mut s = sh.state.lock().unwrap();
            s.load_ms = load_ms;
            s.load_note = note.clone();
            s.status = Status::Ready;
        }
    }
    if let Some(e) = failed {
        // the MEs may still show its last frame, so its ring stays until the last one lets go of it; what the
        // content itself holds is freed now
        sh.state.lock().unwrap().status = Status::Failed(e.clone());
        if !r.first {
            say(log, format!("{}{}: {} (its last frame stays; cue it again for a new copy)", tag, spec.name, e));
        }
        r.drop_content();
        let mut s = sh.state.lock().unwrap();
        while !s.quit {
            s = sh.wake.wait(s).unwrap();
        }
    }
    r.free(sh);
    Ok(())
}

/// A loaded content with its GL objects and where it is in time.
struct Renderer {
    ctx: OffscreenGlContext,
    loader: Arc<dyn ContentLoader>,
    content: Option<Box<dyn Content>>,
    /// what the content renders into, at the render size
    work: RenderTarget,
    /// the frame ring's textures, at the output size
    ring: Vec<RenderTarget>,
    /// the output size and the render size
    size: (i32, i32),
    render: (i32, i32),
    dither: bool,
    /// with a capped blend: the previous and the newest render (at the render size); scaled: their blend before it is
    /// scaled up
    blend: Option<(RenderTarget, RenderTarget)>,
    mid: Option<RenderTarget>,
    mixer: Option<Mixer>,
    gpu: Option<GpuTimers>,
    meter: CostMeter,
    first: bool,
    /// the scene's time is the show clock's since `start`; to be set (`restart`): its next frame is one step after its
    /// first
    start: f64,
    restart: bool,
    tick: Tick,
    cap: FrameRateCap,
    /// the tick it rendered last (a capped one does not render every tick)
    rendered: Option<f64>,
    vars: Vec<(String, serde_json::Value)>,
    follows: Follows,
    beat: Option<Arc<Beat>>,
    /// how strongly the beat and the sound move it (`AUDIO`)
    level: f64,
    /// the beat's time minus the show clock's (which is even; the moment a frame gets to render is not)
    ahead: Option<f64>,
}

impl Renderer {
    /// The content of `spec` with its work target at the render size, the ring at the output size.
    fn load(sh: &ThreadLink, spec: &SourceSpec, group: ShareGroup) -> Result<Renderer, String> {
        let (w, h) = spec.size;
        let (rw, rh) = spec.scale.of(w, h);
        let ctx = OffscreenGlContext::new_shared(&group, rw, rh)?;
        let made = catch(|| -> Result<_, String> {
            let mut content = spec.loader.load(&ctx, &spec.file)?;
            content.set_live();
            let work = RenderTarget::new(&ctx.gl, rw, rh)?;
            let ring = (0..RING).map(|_| RenderTarget::new(&ctx.gl, w, h)).collect::<Result<Vec<_>, _>>()?;
            Ok((content, work, ring))
        });
        let (content, work, ring) = match made.and_then(|r| r) {
            Ok(v) => v,
            Err(e) => {
                ctx.destroy();
                return Err(e);
            }
        };
        let gpu = GpuTimers::new(&ctx, 1);
        // values set before it loaded apply from its first frame
        let (vars, follows, beat) = {
            let mut s = sh.state.lock().unwrap();
            (std::mem::take(&mut s.vars), s.follows.clone(), s.beat.clone())
        };
        Ok(Renderer {
            ctx,
            loader: spec.loader.clone(),
            content: Some(content),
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
            start: 0.0,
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
    fn next_tick(&mut self, sh: &ThreadLink) -> bool {
        let mut s = sh.state.lock().unwrap();
        loop {
            if s.quit {
                return false;
            }
            self.restart |= std::mem::take(&mut s.restart_clock);
            if s.fresh && !s.held {
                break;
            }
            s = sh.wake.wait_timeout(s, Duration::from_millis(200)).unwrap().0;
        }
        s.fresh = false;
        self.tick = s.tick;
        if std::mem::take(&mut self.restart) {
            self.start = self.tick.time - self.tick.step;
            // a capped scene shows its start at once
            self.rendered = None;
        }
        self.cap = s.cap;
        self.vars.append(&mut s.vars);
        self.follows = s.follows.clone();
        true
    }

    /// One tick: the content renders (unless capped and not due), its frame goes into the ring and is published.
    fn frame(&mut self, sh: &ThreadLink) -> Result<(), String> {
        // capped: render once the interval is over (a little early rather than a tick late)
        let interval = if self.cap.fps > 0.0 { 1.0 / self.cap.fps as f64 } else { 0.0 };
        let since = self.rendered.map_or(f64::MAX, |r| self.tick.time - r);
        let due = self.first || since >= interval * 0.95;
        if !due && !self.cap.blend {
            return Ok(());
        }
        let t_turn = Instant::now();
        let turn = self.ctx.turn();
        let turn_ms = t_turn.elapsed().as_secs_f32() * 1000.0;
        // every frame of the ring being read (MEs behind): skip this tick
        let Some(i) = sh.frames.begin_write(&self.ctx.gl) else { return Ok(()) };
        let t = Instant::now();
        let cpu = thread_cpu_ms();
        sh.state.lock().unwrap().busy = Some(t);
        if let Some(gt) = self.gpu.as_mut() {
            let mut out = [None];
            gt.poll(&self.ctx.gl, &mut out);
            if let Some(ms) = out[0] {
                self.meter.add_gpu(ms);
            }
            if due {
                gt.begin(0);
            }
        }
        if due {
            self.draw()?;
            self.rendered = Some(self.tick.time);
        }
        self.copy_out(i, due, interval)?;
        if let Some(gt) = self.gpu.as_mut() {
            gt.end(0);
        }
        let g = &self.ctx.gl;
        if self.first {
            // before the ME can see the ring
            sh.state.lock().unwrap().textures = std::array::from_fn(|i| self.ring[i].texture);
        }
        sh.frames.publish(g, i, false);
        drop(turn);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        if due {
            self.meter.add(ms as f32, (thread_cpu_ms() - cpu) as f32, turn_ms);
        }
        let out = self.content.as_ref().and_then(|c| c.number("outSeconds")).filter(|n| *n > 0.0);
        let mut s = sh.state.lock().unwrap();
        s.busy = None;
        s.out_seconds = out;
        if due {
            s.ms = ms;
        }
        if let Some(c) = self.meter.window() {
            s.cost = Some(c);
        }
        Ok(())
    }

    /// The content renders its frame into `work`, with the values set since and those that follow the beat.
    fn draw(&mut self) -> Result<(), String> {
        let time = if self.first { 0.0 } else { (self.tick.time - self.start).max(0.0) };
        let (level, loader) = (&mut self.level, &self.loader);
        self.vars.retain(|(n, v)| {
            if n == AUDIO {
                *level = v.as_f64().unwrap_or(1.0);
                loader.set_audio_level(*level);
            }
            n != AUDIO
        });
        if let Some(b) = self.beat.as_ref().filter(|_| !self.follows.is_empty()) {
            let d = b.time() - self.tick.time;
            let a = self.ahead.map_or(d, |a| if (d - a).abs() > 0.2 { d } else { a + 0.05 * (d - a) });
            self.ahead = Some(a);
            let now = b.now(self.tick.time + a);
            self.vars.extend(self.follows.iter().map(|(n, f)| (n.clone(), f.value(n, &now, self.level))));
        }
        let (content, vars, fbo) = (self.content.as_mut().expect("loaded"), &mut self.vars, self.work.fbo);
        catch(|| {
            for (n, v) in vars.drain(..) {
                content.set_param(&n, &v);
            }
            content.frame(time, fbo);
        })
    }

    /// The newest render into ring frame `i`: as it is, scaled up to the output size, or (capped with a blend)
    /// crossfaded from the render before.
    fn copy_out(&mut self, i: usize, due: bool, interval: f64) -> Result<(), String> {
        let g = &self.ctx.gl;
        let (rw, rh) = self.render;
        let (w, h) = self.size;
        let scaled = self.render != self.size;
        let blit = |from: GLuint, to: GLuint| unsafe {
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, from);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, to);
            (g.BlitFramebuffer)(0, 0, rw, rh, 0, 0, rw, rh, gl::COLOR_BUFFER_BIT, gl::NEAREST as u32);
        };
        if (scaled || self.cap.blend) && self.mixer.is_none() {
            self.mixer = Some(Mixer::new(g)?);
        }
        let seed = (self.tick.n % 997) as f32 * 0.618;
        let to = self.ring[i].fbo;
        if self.cap.blend && self.cap.fps > 0.0 {
            if self.blend.is_none() {
                self.blend = Some((RenderTarget::new(g, rw, rh)?, RenderTarget::new(g, rw, rh)?));
            }
            let (prev, cur) = self.blend.as_mut().unwrap();
            if due {
                // the newest becomes the previous one; the very first render is both
                std::mem::swap(prev, cur);
                blit(self.work.fbo, cur.fbo);
                if self.first {
                    blit(self.work.fbo, prev.fbo);
                }
            }
            let k = (self.rendered.map_or(0.0, |r| self.tick.time - r) / interval).clamp(0.0, 1.0) as f32;
            let mx = self.mixer.as_ref().unwrap();
            let pair = [(prev.texture, 1.0 - k), (cur.texture, k)];
            if scaled {
                if self.mid.is_none() {
                    self.mid = Some(RenderTarget::new(g, rw, rh)?);
                }
                let m = self.mid.as_ref().unwrap();
                mx.weighted_sum(g, m.fbo, rw, rh, &pair);
                mx.upscale(g, to, w, h, m.texture, self.dither, seed);
            } else {
                mx.weighted_sum(g, to, w, h, &pair);
            }
        } else {
            if let Some((a, b)) = self.blend.take() {
                a.delete(g);
                b.delete(g);
            }
            if scaled {
                self.mixer.as_ref().unwrap().upscale(g, to, w, h, self.work.texture, self.dither, seed);
            } else {
                blit(self.work.fbo, to);
            }
        }
        unsafe { (g.BindFramebuffer)(gl::FRAMEBUFFER, self.work.fbo) };
        Ok(())
    }

    /// Frees what the content holds (in a turn; a crash in it is left out).
    fn drop_content(&mut self) {
        let _turn = self.ctx.turn();
        let content = self.content.take();
        let _ = catch(|| drop(content));
    }

    /// Frees what this source made (textures are shared: they would outlive the context).
    fn free(mut self, sh: &ThreadLink) {
        let turn = self.ctx.turn();
        if turn.is_none() {
            self.ctx.make_current_surfaceless();
        }
        drop(self.content.take());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_is_not_computing() {
        let t = thread_cpu_ms();
        std::thread::sleep(Duration::from_millis(50));
        assert!(thread_cpu_ms() - t < 20.0);
        let (from, t) = (thread_cpu_ms(), Instant::now());
        while thread_cpu_ms() - from < 5.0 {
            assert!(t.elapsed() < Duration::from_secs(10));
        }
    }
}
