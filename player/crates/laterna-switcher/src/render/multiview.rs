//! The multiview: per ME a row of its preview (a green tally, red while AUTO takes it on air) and its program (red),
//! its brightness right of them, the active ME marked yellow on the left; under the rows the controller's faders,
//! the tempo, the beat and the levels. Drawn into a framebuffer of its own from the MEs' frame rings and a
//! `Snapshot`; whoever shows it presents that framebuffer.

use std::sync::Arc;

use laterna_base_gl::{self as gl, GLuint, OffscreenGlContext, RenderTarget};
use laterna_core::api::command::FaderView;
use laterna_core::api::snapshot::Snapshot;

use crate::me::{Frames, TILE_W};
use super::multiview_panels::{beat_panel, bright_bar, fader_panel, pixel_text};

/// Per ME a row of two tiles (PVW | PGM), TILE_W wide each, after the active-ME stripe.
pub(super) const STRIPE: i32 = 8;
/// the line under the pictures: tempo, beat, levels
pub(super) const BEAT_H: i32 = 36;
/// The column right of the program: the ME's brightness.
pub(super) const BRIGHT_W: i32 = 44;
/// How long the multiview shows RELOADED on a preview.
const RELOADED_SECS: f64 = 3.0;

pub(super) type Rect<'a> = &'a dyn Fn(i32, i32, i32, i32, [f32; 3]);

pub struct Multiview {
    target: RenderTarget,
    size: (i32, i32),
    mes: Vec<Row>,
}

/// An ME's frames and the framebuffers on its shared textures (per slot: pgm, pvw).
struct Row {
    frames: Arc<Frames>,
    read: Vec<(GLuint, GLuint)>,
    /// this frame's slot (pgm fbo, pvw fbo if any), held until `done`
    cur: Option<(GLuint, Option<GLuint>)>,
}

impl Multiview {
    /// The multiview of these MEs' frames (textures shared with `ctx`).
    pub fn new(ctx: &OffscreenGlContext, frames: Vec<Arc<Frames>>) -> Result<Multiview, String> {
        let h: i32 = frames.iter().map(|f| tile_h(f.width, f.height)).sum();
        let size = (STRIPE + 2 * TILE_W + BRIGHT_W, h.max(1) + BEAT_H);
        let _turn = ctx.turn();
        let mut mes = vec![];
        for f in frames {
            let read = f.textures.iter().map(|&(pgm, pvw)| Ok((wrap_texture(&ctx.gl, pgm)?, wrap_texture(&ctx.gl, pvw)?))).collect::<Result<_, String>>()?;
            mes.push(Row { frames: f, read, cur: None });
        }
        Ok(Multiview { target: RenderTarget::new(&ctx.gl, size.0, size.1)?, size, mes })
    }

    pub fn size(&self) -> (i32, i32) {
        self.size
    }

    /// The framebuffer it is drawn into.
    pub fn fbo(&self) -> GLuint {
        self.target.fbo
    }

    /// The MEs' newest frames and the snapshot into the framebuffer; the frames are held until `done`. With the GL
    /// turn held.
    pub fn draw(&mut self, ctx: &OffscreenGlContext, snapshot: &Snapshot) {
        let g = &ctx.gl;
        self.acquire_frames(g);
        let faders = Some(&snapshot.controller).filter(|c| c.device.is_some()).map_or(vec![], |c| c.faders.clone());
        let (width, height) = self.size;
        let fbo = self.target.fbo;
        let rect = |x: i32, y: i32, w: i32, h: i32, colour: [f32; 3]| unsafe {
            (g.Scissor)(x, y, w, h);
            (g.ClearColor)(colour[0], colour[1], colour[2], 1.0);
            (g.Clear)(gl::COLOR_BUFFER_BIT);
        };
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.Viewport)(0, 0, width, height);
            (g.Enable)(gl::SCISSOR_TEST);
        }
        let (tiles, reloaded_labels) = self.draw_rows(&rect, snapshot, &faders);
        unsafe { (g.Disable)(gl::SCISSOR_TEST) };
        blit_tiles(g, fbo, &tiles);
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.Enable)(gl::SCISSOR_TEST);
        }
        beat_panel(&rect, &snapshot.beat, width);
        fader_panel(&rect, &faders);
        // RELOADED on a PVW a save just reloaded (top left of the tile)
        for (x, top) in reloaded_labels {
            pixel_text(&rect, "RELOADED", x, top, 3, [0.1, 0.45, 0.95], [1.0, 1.0, 1.0]);
        }
        unsafe {
            (g.Disable)(gl::SCISSOR_TEST);
            // opaque: transparent program parts (keys, FTB) show as black
            (g.ColorMask)(0, 0, 0, 1);
            (g.ClearColor)(0.0, 0.0, 0.0, 1.0);
            (g.Clear)(gl::COLOR_BUFFER_BIT);
            (g.ColorMask)(1, 1, 1, 1);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, ctx.fbo);
        }
    }

    /// Each ME's newest frame, held as `cur` until `done`.
    fn acquire_frames(&mut self, g: &gl::Gl) {
        for row in self.mes.iter_mut() {
            let frames = &row.frames;
            row.cur = frames.ring.acquire(g, 0).map(|(slot, has_pvw)| {
                // GL makes another context's writes to a shared texture visible once it is attached again here
                let (pgm_texture, pvw_texture) = frames.textures[slot];
                unsafe {
                    for (fbo, texture) in [(row.read[slot].0, pgm_texture), (row.read[slot].1, pvw_texture)] {
                        (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
                        (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, texture, 0);
                    }
                }
                (row.read[slot].0, has_pvw.then_some(row.read[slot].1))
            });
        }
    }

    /// Per ME, top down: the active stripe, the tally frames, the brightness bar. Returns the pictures to copy into
    /// the frames, and where a RELOADED label goes.
    fn draw_rows(&self, rect: Rect, snapshot: &Snapshot, faders: &[FaderView]) -> (Vec<Tile>, Vec<(i32, i32)>) {
        const BORDER: i32 = 3;
        const RED: [f32; 3] = [0.85, 0.1, 0.1];
        let mut top = self.size.1;
        let mut tiles = vec![];
        let mut labels = vec![];
        for (i, row) in self.mes.iter().enumerate() {
            let frames = &row.frames;
            let row_height = tile_h(frames.width, frames.height);
            let y = top - row_height;
            top = y;
            let view = snapshot.mes.get(i).map(|me| me.view.clone()).unwrap_or_default();
            let (auto, has_pvw) = (view.transition_position.is_some(), view.preview.is_some());
            let active = i == snapshot.active_me.index();
            let master_fader = faders.get(8).filter(|_| active).and_then(FaderView::waits);
            bright_bar(rect, view.brightness.get() as f64, master_fader, STRIPE + 2 * TILE_W, y, row_height);
            if has_pvw && view.reloaded.is_some_and(|at| at.elapsed().as_secs_f64() < RELOADED_SECS) {
                labels.push((STRIPE + BORDER + 6, y + row_height - BORDER - 6));
            }
            rect(0, y, STRIPE, row_height, if active && self.mes.len() > 1 { [0.95, 0.8, 0.1] } else { [0.08, 0.08, 0.08] });
            let pvw_tally = if auto { RED } else if has_pvw { [0.1, 0.75, 0.2] } else { [0.25, 0.25, 0.25] };
            rect(STRIPE, y, TILE_W, row_height, pvw_tally);
            rect(STRIPE + TILE_W, y, TILE_W, row_height, RED);
            rect(STRIPE + BORDER, y + BORDER, TILE_W - 2 * BORDER, row_height - 2 * BORDER, [0.0, 0.0, 0.0]);
            rect(STRIPE + TILE_W + BORDER, y + BORDER, TILE_W - 2 * BORDER, row_height - 2 * BORDER, [0.0, 0.0, 0.0]);
            if let Some((pgm, pvw)) = row.cur {
                let size = (frames.tex_w, frames.tex_h);
                let (bottom, top_edge) = (y + BORDER, y + row_height - BORDER);
                if let Some(pvw) = pvw {
                    tiles.push(Tile { from: pvw, size, to: (STRIPE + BORDER, bottom, STRIPE + TILE_W - BORDER, top_edge) });
                }
                tiles.push(Tile { from: pgm, size, to: (STRIPE + TILE_W + BORDER, bottom, STRIPE + 2 * TILE_W - BORDER, top_edge) });
            }
        }
        (tiles, labels)
    }

    /// The MEs may write the frames `draw` held again (a fence their GPUs wait for). With the GL turn held.
    pub fn done(&mut self, g: &gl::Gl) {
        for row in self.mes.iter_mut() {
            if row.cur.take().is_some() {
                row.frames.ring.release(g, 0);
            }
        }
    }

    /// What was drawn last, RGBA, the top row first. With the GL turn held.
    pub fn read_rgba(&self, ctx: &OffscreenGlContext) -> Vec<u8> {
        let (mw, mh) = self.size;
        let g = &ctx.gl;
        let mut px = vec![0u8; (mw * mh * 4) as usize];
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.target.fbo);
            (g.PixelStorei)(gl::PACK_ALIGNMENT, 1);
            (g.ReadPixels)(0, 0, mw, mh, gl::RGBA, gl::UNSIGNED_BYTE, px.as_mut_ptr() as *mut std::ffi::c_void);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, ctx.fbo);
        }
        px.chunks((mw * 4) as usize).rev().flatten().copied().collect()
    }

    /// Its framebuffers, those on the MEs' textures too. With the GL turn held, before the MEs end.
    pub fn delete(&mut self, g: &gl::Gl) {
        for row in &self.mes {
            for (a, c) in &row.read {
                unsafe { (g.DeleteFramebuffers)(2, [*a, *c].as_ptr()) };
            }
        }
        self.mes.clear();
        self.target.delete(g);
    }
}

/// A picture copied into the multiview: its framebuffer and size, the rectangle (x0, y0, x1, y1) it fills.
struct Tile {
    from: GLuint,
    size: (i32, i32),
    to: (i32, i32, i32, i32),
}

fn blit_tiles(g: &gl::Gl, fbo: GLuint, tiles: &[Tile]) {
    unsafe {
        (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, fbo);
        for tile in tiles {
            let (x0, y0, x1, y1) = tile.to;
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, tile.from);
            (g.BlitFramebuffer)(0, 0, tile.size.0, tile.size.1, x0, y0, x1, y1, gl::COLOR_BUFFER_BIT, gl::LINEAR as u32);
        }
    }
}

/// The tile height for a w × h ME.
fn tile_h(w: i32, h: i32) -> i32 {
    ((TILE_W as i64 * h as i64) / w.max(1) as i64) as i32
}

fn wrap_texture(g: &gl::Gl, tex: GLuint) -> Result<GLuint, String> {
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
            Err("an ME frame texture is not usable in the multiview's context (no shared textures?)".into())
        }
    }
}
