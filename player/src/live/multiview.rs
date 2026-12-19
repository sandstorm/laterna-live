//! The multiview: per ME its preview and program from the ME's frame ring, the tally, the brightness, the faders, the
//! beat and the log, drawn on the main thread at MULTIVIEW_FPS into its own window (or, headless, only for `--snap`).

use super::*;

/// The multiview: per ME a row of two tiles (PVW | PGM), TILE_W wide each, after the active-ME stripe.
pub(super) const STRIPE: i32 = 8;
/// the line under the pictures: tempo, beat, levels
pub(super) const BEAT_H: i32 = 36;
/// The column right of the program: the ME's brightness.
pub(super) const BRIGHT_W: i32 = 44;

/// What the UI thread has of an ME: the handle and framebuffers on its shared textures (per slot: pgm, pvw).
pub(super) struct UiMe {
    pub(super) h: MeHandle,
    pub(super) read: Vec<(GLuint, GLuint)>,
    /// this frame's slot (pgm fbo, pvw fbo if any)
    pub(super) cur: Option<(GLuint, Option<GLuint>)>,
    pub(super) out: Option<OutWin>,
    pub(super) monitor: Option<MonitorHandle>,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(super) fps: f64,
    /// show.json gives the ME a frame rate of its own: the show's does not change it
    pub(super) own_fps: bool,
    /// its output window goes fullscreen (show.json, and the display is there)
    pub(super) full: bool,
}

/// Field order = drop order: the MEs (their threads end and free their GL objects) before the context.
pub(super) struct Running {
    pub(super) mes: Vec<UiMe>,
    pub(super) multiview: RenderTarget,
    pub(super) mv_size: (i32, i32),
    pub(super) gl: OffscreenGlContext,
    pub(super) mv_window: Option<(WindowSurface, Window)>,
}

impl Drop for Running {
    /// The framebuffers on the MEs' textures and the multiview's, then (field order) the MEs, whose threads end and free
    /// their GL objects, then the context.
    fn drop(&mut self) {
        let _turn = self.gl.turn();
        let g = &self.gl.gl;
        for b in &self.mes {
            for (a, c) in &b.read {
                unsafe { (g.DeleteFramebuffers)(2, [*a, *c].as_ptr()) };
            }
        }
        self.multiview.delete(g);
    }
}

impl Shell {
    pub(super) fn snap(&mut self) {
        let Some(dir) = self.opts.snap_dir.clone() else { return self.say("snap: no --snap <dir>") };
        let _ = std::fs::create_dir_all(&dir);
        let Some(r) = &self.running else { return };
        let (mw, mh) = r.mv_size;
        let g = &r.gl.gl;
        self.snaps += 1;
        let mut px = vec![0u8; (mw * mh * 4) as usize];
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, r.multiview.fbo);
            (g.PixelStorei)(gl::PACK_ALIGNMENT, 1);
            (g.ReadPixels)(0, 0, mw, mh, gl::RGBA, gl::UNSIGNED_BYTE, px.as_mut_ptr() as *mut std::ffi::c_void);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, r.gl.fbo);
        }
        let flipped: Vec<u8> = px.chunks((mw * 4) as usize).rev().flatten().copied().collect();
        let file = dir.join(format!("snap_{}.png", self.snaps));
        match std::fs::write(&file, laterna_base_media::png::encode_rgba(mw as u32, mh as u32, &flipped)) {
            Ok(()) => self.say(format!("snap: {}", file.display())),
            Err(e) => self.say(format!("{}: {}", file.display(), e)),
        }
    }

    /// The MEs' newest frames into the multiview and its window; `snap`: then into a PNG (P, a script's "snap").
    pub(super) fn draw(&mut self, snap: bool) {
        let mut stopped = None;
        let mut down = None;
        let guard = self.running.as_ref().unwrap().gl.turn();
        let active = self.active;
        let faders = Some(&self.controller).filter(|c| c.device.is_some()).map_or(vec![], |c| c.faders.clone());
        let r = self.running.as_mut().unwrap();
        let g = &r.gl.gl;

        // the newest frame of every ME (held until the end of this frame)
        for b in r.mes.iter_mut() {
            b.cur = b.h.frames.ring.acquire(g, 0).map(|(slot, has_pvw)| {
                // GL makes another context's writes to a shared texture visible once it is attached again here
                let (pgm_t, pvw_t) = b.h.frames.textures[slot];
                unsafe {
                    for (fbo, tex) in [(b.read[slot].0, pgm_t), (b.read[slot].1, pvw_t)] {
                        (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
                        (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, tex, 0);
                    }
                }
                (b.read[slot].0, has_pvw.then_some(b.read[slot].1))
            });
            let v = b.h.view.lock().unwrap();
            if let Some(e) = &v.error {
                stopped = Some(format!("ME {}: {}", b.h.name, e));
            }
            if let Some((r, e)) = v.down.first() {
                down = Some(format!("ME {}: {}: {}", b.h.name, route::describe(r), e));
            }
        }

        // multiview: a row per ME, PVW left (green tally, red while it dissolves on air), PGM right (red)
        let (mw, mh) = r.mv_size;
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, r.multiview.fbo);
            (g.Viewport)(0, 0, mw, mh);
            (g.Enable)(gl::SCISSOR_TEST);
            let rect = |x: i32, y: i32, ww: i32, hh: i32, c: [f32; 3]| {
                (g.Scissor)(x, y, ww, hh);
                (g.ClearColor)(c[0], c[1], c[2], 1.0);
                (g.Clear)(gl::COLOR_BUFFER_BIT);
            };
            let mut top = mh;
            let mut tiles = vec![];
            let mut labels = vec![];
            for (i, b) in r.mes.iter().enumerate() {
                let th = tile_h(b.h.frames.width, b.h.frames.height);
                let (w, h) = (b.h.frames.tex_w, b.h.frames.tex_h);
                let y = top - th;
                top = y;
                let (auto, has_pvw, reloaded, brightness) = {
                    let v = b.h.view.lock().unwrap();
                    (v.mix.is_some(), v.pvw.is_some(), v.reloaded.is_some_and(|t| t.elapsed().as_secs_f64() < RELOADED_SECS), v.brightness)
                };
                bright_bar(&rect, brightness, faders.get(8).filter(|_| i == active).and_then(FaderView::waits), STRIPE + 2 * TILE_W, y, th);
                if reloaded && has_pvw {
                    labels.push((STRIPE + 3 + 6, y + th - 3 - 6));
                }
                let bw = 3;
                rect(0, y, STRIPE, th, if i == active && r.mes.len() > 1 { [0.95, 0.8, 0.1] } else { [0.08, 0.08, 0.08] });
                let pvw_tally = if auto { [0.85, 0.1, 0.1] } else if has_pvw { [0.1, 0.75, 0.2] } else { [0.25, 0.25, 0.25] };
                rect(STRIPE, y, TILE_W, th, pvw_tally);
                rect(STRIPE + TILE_W, y, TILE_W, th, [0.85, 0.1, 0.1]);
                rect(STRIPE + bw, y + bw, TILE_W - 2 * bw, th - 2 * bw, [0.0, 0.0, 0.0]);
                rect(STRIPE + TILE_W + bw, y + bw, TILE_W - 2 * bw, th - 2 * bw, [0.0, 0.0, 0.0]);
                if let Some((pgm, pvw)) = b.cur {
                    if let Some(pvw) = pvw {
                        tiles.push((pvw, w, h, STRIPE + bw, y + bw, STRIPE + TILE_W - bw, y + th - bw));
                    }
                    tiles.push((pgm, w, h, STRIPE + TILE_W + bw, y + bw, STRIPE + 2 * TILE_W - bw, y + th - bw));
                }
            }
            (g.Disable)(gl::SCISSOR_TEST);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, r.multiview.fbo);
            for (src, w, h, x0, y0, x1, y1) in tiles {
                (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, src);
                (g.BlitFramebuffer)(0, 0, w, h, x0, y0, x1, y1, gl::COLOR_BUFFER_BIT, gl::LINEAR as u32);
            }
            // RELOADED on a PVW a save just reloaded (top left of the tile)
            (g.BindFramebuffer)(gl::FRAMEBUFFER, r.multiview.fbo);
            (g.Enable)(gl::SCISSOR_TEST);
            if let Some(show) = &self.show {
                beat_panel(&rect, &show.beat, mw);
                fader_panel(&rect, &faders);
            }
            for (x, top) in labels {
                pixel_text(&rect, "RELOADED", x, top, 3, [0.1, 0.45, 0.95], [1.0, 1.0, 1.0]);
            }
            (g.Disable)(gl::SCISSOR_TEST);
            // the multiview is opaque: transparent program parts (keys, FTB) show as black
            (g.BindFramebuffer)(gl::FRAMEBUFFER, r.multiview.fbo);
            (g.ColorMask)(0, 0, 0, 1);
            (g.ClearColor)(0.0, 0.0, 0.0, 1.0);
            (g.Clear)(gl::COLOR_BUFFER_BIT);
            (g.ColorMask)(1, 1, 1, 1);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, r.gl.fbo);
        }

        // the output windows are presented by their MEs (their size from here); the multiview here
        for b in &r.mes {
            if let Some(o) = b.out.as_ref().filter(|o| o.visible) {
                let size = o.window.inner_size();
                o.surface.set_size(size.width, size.height);
                #[cfg(target_os = "macos")]
                if let Some(m) = o.window.current_monitor() {
                    use winit::platform::macos::MonitorHandleExtMacOS;
                    o.surface.set_display(m.native_id());
                }
                o.surface.set_refresh(o.window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).unwrap_or(0));
            }
        }
        let mut res = Ok(());
        let shown = self.mv_down.is_none_or(|again| Instant::now() >= again);
        if let Some((surface, window)) = r.mv_window.as_ref().filter(|_| shown) {
            let size = window.inner_size();
            res = r.gl.present_from(surface, size.width as i32, size.height as i32, r.multiview.fbo, mw, mh, Some(0));
            if res.is_err() {
                r.gl.make_current_surfaceless();
            }
        }
        if snap {
            self.snap();
        }
        let r = self.running.as_mut().unwrap();
        // the MEs may write these slots again once the reads are done (a fence their GPUs wait for)
        for b in r.mes.iter_mut() {
            if b.cur.take().is_some() {
                b.h.frames.ring.release(&r.gl.gl, 0);
            }
        }
        drop(guard);
        // the multiview shows the show, it is not the show: the MEs go on, its window is tried again every second
        match res {
            Ok(()) if shown => {
                if self.mv_down.take().is_some() {
                    self.say("multiview: back");
                }
            }
            Ok(()) => {}
            Err(e) => {
                if self.mv_down.is_none() {
                    self.say(format!("multiview: {} (the MEs go on)", e));
                }
                self.mv_down = Some(Instant::now() + Duration::from_secs(1));
                down.get_or_insert(format!("multiview: {}", e));
            }
        }
        if let (Some(e), true) = (stopped, self.opts.no_window) {
            // a test run (no windows) fails when an ME stops; with windows the operator sees it and goes on
            self.error = Some(e);
            self.quit = true;
        } else if self.opts.seconds.is_some() && self.error.is_none() {
            // a test run goes on without a failed output, and fails at its end
            self.error = down;
        }
    }
}

/// The multiview's framebuffer for these MEs, and its size.
pub(super) fn target(gl: &OffscreenGlContext, mes: &[UiMe]) -> Result<(RenderTarget, (i32, i32)), String> {
    let mv_h: i32 = mes.iter().map(|b| tile_h(b.h.frames.width, b.h.frames.height)).sum();
    let size = (STRIPE + 2 * TILE_W + BRIGHT_W, mv_h.max(1) + BEAT_H);
    let _turn = gl.turn();
    Ok((RenderTarget::new(&gl.gl, size.0, size.1)?, size))
}

/// The multiview tile height for a w × h ME.
pub(super) fn tile_h(w: i32, h: i32) -> i32 {
    ((TILE_W as i64 * h as i64) / w.max(1) as i64) as i32
}

/// The multiview's frame rate (the UI thread's pace; the outputs run at their MEs').
pub(super) const MULTIVIEW_FPS: f64 = 60.0;

/// How long the multiview shows RELOADED on a preview.
pub(super) const RELOADED_SECS: f64 = 3.0;

/// Text in a 5×7 pixel font of rects (scale: pixel size), on a box; `top` is the top edge (GL y up).
pub(super) fn pixel_text(rect: &dyn Fn(i32, i32, i32, i32, [f32; 3]), text: &str, x: i32, top: i32, scale: i32, bg: [f32; 3], fg: [f32; 3]) {
    let pad = 2 * scale;
    let n = text.chars().count() as i32;
    rect(x, top - 7 * scale - 2 * pad, n * 6 * scale - scale + 2 * pad, 7 * scale + 2 * pad, bg);
    for (k, c) in text.chars().enumerate() {
        let rows: [u8; 7] = match c {
            'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
            'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
            'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
            'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
            'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
            'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
            'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
            'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
            'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
            '-' => [0, 0, 0, 0b11111, 0, 0, 0],
            '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
            '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
            '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
            '3' => [0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110],
            '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
            '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
            '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
            '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
            '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
            '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
            _ => [0; 7],
        };
        let gx = x + pad + k as i32 * 6 * scale;
        for (row, bits) in rows.iter().enumerate() {
            for col in 0..5 {
                if bits & (1 << (4 - col)) != 0 {
                    rect(gx + col * scale, top - pad - (row as i32 + 1) * scale, scale, scale, fg);
                }
            }
        }
    }
}

/// How bright an ME's outputs are, right of its program (the pictures here are not darkened): a bar and per cent,
/// yellow below full.
pub(super) fn bright_bar(rect: &dyn Fn(i32, i32, i32, i32, [f32; 3]), brightness: f64, fader: Option<f64>, x: i32, y: i32, h: i32) {
    rect(x, y, BRIGHT_W, h, [0.0; 3]);
    let c = if brightness < 0.995 { [0.95, 0.8, 0.1] } else { [0.45, 0.45, 0.45] };
    let (bottom, full) = (y + 24, h - 24 - 6);
    rect(x + 16, bottom, 12, full, [0.16, 0.16, 0.16]);
    let lit = (brightness * full as f64).round() as i32;
    if lit > 0 {
        rect(x + 16, bottom, 12, lit, c);
    }
    // the controller's fader, until it has the value
    if let Some(hw) = fader {
        rect(x + 8, bottom + (hw * (full - 2) as f64) as i32, 28, 2, [0.95, 0.8, 0.1]);
    }
    let text = format!("{:.0}", brightness * 100.0);
    // 12 px a digit and 8 around them
    let w = text.len() as i32 * 12 + 6;
    pixel_text(rect, &text, x + (BRIGHT_W - w) / 2, y + 22, 2, [0.0; 3], c);
}

/// The controller's faders 1 to 8 under the preview, where they move something: the value, and a yellow mark where the fader
/// is until it has the value.
pub(super) fn fader_panel(rect: &dyn Fn(i32, i32, i32, i32, [f32; 3]), faders: &[FaderView]) {
    let (w, y) = (TILE_W / 8, 16);
    for (k, f) in faders.iter().take(8).enumerate().filter(|(_, f)| !f.label.is_empty()) {
        let (x, long) = (STRIPE + k as i32 * w + 4, w - 12);
        rect(x, y, long, 4, [0.16, 0.16, 0.16]);
        let v = (f.value * long as f64) as i32;
        if v > 0 {
            rect(x, y, v, 4, if f.caught { [0.3, 0.5, 0.85] } else { [0.35, 0.35, 0.35] });
        }
        if let Some(hw) = f.waits() {
            rect(x + (hw * (long - 2) as f64) as i32, y - 6, 2, 16, [0.95, 0.8, 0.1]);
        }
    }
}

/// The tempo, the beat of the bar and the levels, in the line under the multiview's pictures (once there is any).
pub(super) fn beat_panel(rect: &dyn Fn(i32, i32, i32, i32, [f32; 3]), beat: &beat::Beat, mw: i32) {
    rect(0, 0, mw, BEAT_H, [0.0; 3]);
    if !beat.on() {
        return;
    }
    let now = beat.now(beat.time());
    let (y, h) = (9, 18);
    let mut x = mw - 300;
    let text = if now.beat.is_some() { format!("{:>3.0} BPM", now.bpm) } else { "--- BPM".into() };
    pixel_text(rect, &text, x, y + h + 4, 2, [0.0; 3], [1.0, 1.0, 1.0]);
    x += 100;
    for k in 0..4 {
        let lit = now.beat.is_some_and(|b| b.rem_euclid(4.0) as i32 == k && b.rem_euclid(1.0) < 0.6);
        let c = if !lit { [0.2, 0.2, 0.2] } else if k == 0 { [0.95, 0.3, 0.2] } else { [0.95, 0.8, 0.1] };
        rect(x + k * 28, y, 24, h, c);
    }
    x += 4 * 28 + 10;
    for (k, l) in now.levels.iter().take(3).enumerate() {
        let x = x + k as i32 * 24;
        rect(x, y, 20, h, [0.16, 0.16, 0.16]);
        let l = (l * h as f32) as i32;
        if l > 0 {
            rect(x, y, 20, l, [0.2, 0.75, 0.35]);
        }
    }
}

pub(super) fn wrap_texture(g: &gl::Gl, tex: GLuint) -> Result<GLuint, String> {
    unsafe {
        let mut fbo = 0;
        (g.GenFramebuffers)(1, &mut fbo);
        (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
        (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, tex, 0);
        let ok = (g.CheckFramebufferStatus)(gl::FRAMEBUFFER) == gl::FRAMEBUFFER_COMPLETE;
        (g.BindFramebuffer)(gl::FRAMEBUFFER, 0);
        if ok {
            Ok(fbo)
        } else {
            Err("an ME frame texture is not usable in the UI context (no shared textures?)".into())
        }
    }
}
