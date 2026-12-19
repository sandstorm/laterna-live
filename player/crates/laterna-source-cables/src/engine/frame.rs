//! The frame loop: timers, renderStart's one-time callbacks, the patch clocks, and `Engine::frame`.

use super::graph::Engine;
use super::value::OpId;

impl Engine {
    /// cgl.addNextFrameOnceCallback(cb): queue `op`'s frame_once once (already queued: no-op)
    pub fn add_next_frame_once(&mut self, op: OpId) {
        if !self.frame_once.contains(&op) {
            self.frame_once.push(op);
        }
    }

    /// cgl._execOneTimeCallbacks, called by the main loop right after renderStart
    pub fn exec_frame_once(&mut self) {
        let mut i = 0;
        while i < self.frame_once.len() {
            let op = self.frame_once[i];
            self.with_op(op, |o, e| o.frame_once(e));
            i += 1;
        }
        self.frame_once.clear();
        self.cgl.reset_texture_units();
    }

    /// patch.freeTimer.get(): seconds since the patch started, 0 until the first frame updated it
    pub fn free_timer(&self) -> f64 {
        if self.frame == 0 { 0.0 } else { self.now - self.free_start }
    }

    // -- frame loop -----------------------------------------------------------------------------
    /// patch.exec() for one frame at `now` seconds on the patch clock.
    /// Due time (patch clock, s) of setTimeout(cb, delay_s * 1000), scheduled like the conformance reference
    /// does (docs/protocol.md "Timers"): on the virtual clock, from the running timer's due time inside a timer
    /// callback, at least 4 ms; except short timers started while loading, which run in real time there and
    /// so fire before the first frame (cables' own loading timeouts are 100 ms). One started from such a timer's
    /// callback while loading counts from that callback (the reference repeats it in real time while loading).
    pub fn timeout_due(&self, delay_s: f64) -> f64 {
        let d = if delay_s.is_nan() || delay_s < 0.0 { 0.0 } else { delay_s };
        if self.loading && self.timer_now.is_none() && d <= 0.1 {
            return self.now;
        }
        self.timer_now.unwrap_or(self.now) + d.max(0.004)
    }

    pub fn frame(&mut self, now: f64) {
        self.now = now;
        self.timer_now = None;
        self.triggers = 0;
        self.many_since = None;
        self.frame += 1;
        // browser timers and next-frame callbacks, before the frame (requestAnimationFrame)
        for i in 0..self.before_frame_ops.len() {
            let op = self.before_frame_ops[i];
            self.with_op(op, |o, e| o.before_frame(e, now));
        }
        // CglRenderLoop.exec: with an FPS limit the whole frame (timer, anims, render) is skipped until more than
        // 1000 / limit ms passed since the last rendered one; the canvas keeps the last image. 60 fps steps with
        // limit 30 render frames 1, 2, 4, 6, ... (the limit is set by the MainLoop inside frame 1).
        if self.fps_limit > 0.0 {
            self.frame_interval = 1000.0 / self.fps_limit;
        }
        let now_ms = now * 1000.0 + 0.0001; // CABLES.now(): performance.now, first call in the frame
        let delta = now_ms - self.frame_next;
        if !(self.fps_limit == 0.0 || delta > self.frame_interval - self.fps_limit_slack_ms) {
            return;
        }
        let interval = self.frame_interval;
        if interval > 0.0 {
            self.frame_next = now_ms - delta % interval;
        }
        // patch.updateAnims: timer.update(rAF timestamp); onAnimFrame ops get the timeline time
        self.timer.update(now);
        let time = self.timer.time();
        // Animated ports evaluate lazily on port.get(), so every read this frame sees the value
        // at the current timeline time...
        let t = self.timer.time();
        for i in 0..self.animated.len() {
            // --- timeline --- read before the timer update (a browser timer triggered its op):
            // the value stays cached for this frame, as port.get() caches per frameNum
            if self.animated[i].read_frame == self.frame {
                continue;
            }
            self.eval_anim(i, t);
        }
        for i in 0..self.anim_ops.len() {
            let op = self.anim_ops[i];
            self.with_op(op, |o, e| o.anim_frame(e, time));
        }
        // ...and the change event follows on EVENT_RENDER_FRAME, after the frame was rendered
        // (Port.updateAnim). Ops that cache a value in onChange see it one frame late, as in cables.
        for i in 0..self.animated.len() {
            let p = self.animated[i].port;
            let v = self.ports[p].value.num();
            if self.animated[i].last_fired != Some(v) {
                self.animated[i].last_fired = Some(v);
                let op = self.ports[p].op;
                self.with_op(op, |o, e| o.changed(e, p));
            }
        }
    }
}
