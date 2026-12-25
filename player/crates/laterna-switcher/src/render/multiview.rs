//! The multiview: per ME a row of its preview (a green tally, red while AUTO takes it on air) and its program (red),
//! its brightness right of them, the active ME marked light on the left; under the rows the controller's faders,
//! the tempo, the beat and the levels. While a timeline is open in an editor, nothing but its previews, as large as it gets
//! (of several MEs: below each other); a transition brings the rows back. Drawn into a framebuffer of its own from the MEs' frame rings and a
//! `Snapshot`; whoever shows it presents that framebuffer.

use std::sync::Arc;

use laterna_base_gl::{self as gl, GLuint, OffscreenGlContext, RenderTarget};
use laterna_core::api::command::{EditedView, FaderView};
use laterna_show_types::ids::SceneId;
use laterna_core::api::snapshot::Snapshot;

use crate::frames::{Frames, MAX_SCALE, TILE_W};
use super::multiview_panels::{beat_panel, bright_bar, fader_panel, pixel_text, LIGHT};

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
    /// the layout's size (rows, panels and text are laid out in it); drawn `scale` times that
    layout: (i32, i32),
    scale: i32,
    size: (i32, i32),
    mes: Vec<Row>,
    /// what is shown instead of the rows while a timeline is edited
    full: Option<FullScreen>,
}

/// The previews of these MEs alone, below each other, each FULL_W wide (times the scale).
struct FullScreen {
    mes: Vec<usize>,
    target: RenderTarget,
    size: (i32, i32),
}

/// How wide a preview is when it fills the multiview.
const FULL_W: i32 = 2 * TILE_W;

/// An ME's frames and the framebuffers on its shared textures (per slot: pgm, pvw).
struct Row {
    frames: Arc<Frames>,
    read: Vec<(GLuint, GLuint)>,
    /// this frame's slot (pgm fbo, pvw fbo if any), held until `done`
    cur: Option<(GLuint, Option<GLuint>)>,
}

impl Multiview {
    /// The multiview of these MEs' frames (textures shared with `ctx`), drawn `scale` times its layout (1..=MAX_SCALE). With
    /// the GL turn held.
    pub fn new(ctx: &OffscreenGlContext, frames: Vec<Arc<Frames>>, scale: i32) -> Result<Multiview, String> {
        let layout = rows_size(frames.iter().map(|f| (f.width, f.height)));
        let scale = scale.clamp(1, MAX_SCALE);
        let size = (layout.0 * scale, layout.1 * scale);
        let mut mes = vec![];
        for f in frames {
            let read = f.textures.iter().map(|&(pgm, pvw)| Ok((wrap_texture(&ctx.gl, pgm)?, wrap_texture(&ctx.gl, pvw)?))).collect::<Result<_, String>>()?;
            mes.push(Row { frames: f, read, cur: None });
        }
        Ok(Multiview { target: RenderTarget::new(&ctx.gl, size.0, size.1)?, layout, scale, size, mes, full: None })
    }

    /// How many times its layout it is drawn.
    pub fn scale(&self) -> i32 {
        self.scale
    }

    /// The size of what was drawn last.
    pub fn size(&self) -> (i32, i32) {
        self.full.as_ref().map_or(self.size, |full| full.size)
    }

    /// The framebuffer it was drawn into.
    pub fn fbo(&self) -> GLuint {
        self.full.as_ref().map_or(self.target.fbo, |full| full.target.fbo)
    }

    /// The MEs' newest frames and the snapshot into the framebuffer; the frames are held until `done`. With the GL
    /// turn held.
    pub fn draw(&mut self, ctx: &OffscreenGlContext, snapshot: &Snapshot) {
        let g = &ctx.gl;
        self.acquire_frames(g);
        self.fit_full_screen(g, timeline_previews(snapshot));
        if let Some(full) = &self.full {
            self.draw_full_screen(g, full);
            finish(ctx, full.target.fbo);
            return;
        }
        let faders = Some(&snapshot.controller).filter(|c| c.device.is_some()).map_or(vec![], |c| c.faders.clone());
        let (width, height) = self.size;
        let fbo = self.target.fbo;
        let s = self.scale;
        // (laid out in the layout's pixels, drawn s times as large)
        let rect = |x: i32, y: i32, w: i32, h: i32, colour: [f32; 3]| unsafe {
            (g.Scissor)(x * s, y * s, w * s, h * s);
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
        blit_tiles(g, fbo, &tiles, s);
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.Enable)(gl::SCISSOR_TEST);
        }
        beat_panel(&rect, &snapshot.beat, self.layout.0);
        fader_panel(&rect, &faders);
        // RELOADED on a PVW a save just reloaded (top left of the tile)
        for (x, top) in reloaded_labels {
            pixel_text(&rect, "RELOADED", x, top, 3, [0.1, 0.45, 0.95], [1.0, 1.0, 1.0]);
        }
        finish(ctx, fbo);
    }

    /// `full` for the previews of `mes` (none: the rows); without memory for it the rows stay.
    fn fit_full_screen(&mut self, g: &gl::Gl, mut mes: Vec<usize>) {
        mes.retain(|me| *me < self.mes.len());
        if self.full.as_ref().map_or(&[][..], |full| &full.mes) == mes {
            return;
        }
        if let Some(full) = self.full.take() {
            full.target.delete(g);
        }
        if mes.is_empty() {
            return;
        }
        let size = (FULL_W * self.scale, mes.iter().map(|me| self.full_height(*me)).sum::<i32>().max(1) * self.scale);
        self.full = RenderTarget::new(g, size.0, size.1).ok().map(|target| FullScreen { mes, target, size });
    }

    /// The height of ME `me`'s preview at FULL_W.
    fn full_height(&self, me: usize) -> i32 {
        let frames = &self.mes[me].frames;
        ((FULL_W as i64 * frames.height as i64) / frames.width.max(1) as i64) as i32
    }

    fn draw_full_screen(&self, g: &gl::Gl, full: &FullScreen) {
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, full.target.fbo);
            (g.ClearColor)(0.0, 0.0, 0.0, 1.0);
            (g.Clear)(gl::COLOR_BUFFER_BIT);
        }
        let mut top = full.size.1 / self.scale;
        let mut tiles = vec![];
        for me in &full.mes {
            let bottom = top - self.full_height(*me);
            if let Some((_, Some(from))) = self.mes[*me].cur {
                tiles.push(Tile { from, size: self.mes[*me].frames.preview_size, to: (0, bottom, FULL_W, top) });
            }
            top = bottom;
        }
        blit_tiles(g, full.target.fbo, &tiles, self.scale);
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
        let mut top = self.layout.1;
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
            rect(0, y, STRIPE, row_height, if active && self.mes.len() > 1 { LIGHT } else { [0.08, 0.08, 0.08] });
            let pvw_tally = if auto { RED } else if has_pvw { [0.1, 0.75, 0.2] } else { [0.25, 0.25, 0.25] };
            rect(STRIPE, y, TILE_W, row_height, pvw_tally);
            rect(STRIPE + TILE_W, y, TILE_W, row_height, RED);
            rect(STRIPE + BORDER, y + BORDER, TILE_W - 2 * BORDER, row_height - 2 * BORDER, [0.0, 0.0, 0.0]);
            rect(STRIPE + TILE_W + BORDER, y + BORDER, TILE_W - 2 * BORDER, row_height - 2 * BORDER, [0.0, 0.0, 0.0]);
            if let Some((pgm, pvw)) = row.cur {
                let (bottom, top_edge) = (y + BORDER, y + row_height - BORDER);
                if let Some(pvw) = pvw {
                    tiles.push(Tile { from: pvw, size: frames.preview_size, to: (STRIPE + BORDER, bottom, STRIPE + TILE_W - BORDER, top_edge) });
                }
                tiles.push(Tile { from: pgm, size: frames.program_size, to: (STRIPE + TILE_W + BORDER, bottom, STRIPE + 2 * TILE_W - BORDER, top_edge) });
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
        let (mw, mh) = self.size();
        let g = &ctx.gl;
        unsafe { (g.BindFramebuffer)(gl::FRAMEBUFFER, self.fbo()) };
        let px = g.read_pixels([0, 0, mw, mh]);
        unsafe { (g.BindFramebuffer)(gl::FRAMEBUFFER, ctx.fbo) };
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
        if let Some(full) = self.full.take() {
            full.target.delete(g);
        }
    }
}

/// The size of the multiview's rows, for MEs of these sizes.
pub fn rows_size(mes: impl Iterator<Item = (i32, i32)>) -> (i32, i32) {
    let height: i32 = mes.map(|(w, h)| tile_h(w, h)).sum();
    (STRIPE + 2 * TILE_W + BRIGHT_W, height.max(1) + BEAT_H)
}

/// The MEs whose previews fill it while a timeline is edited (`EditedView`): those with the edited timeline on preview, or the active
/// one, unless a transition takes it on air. (On the live screen the rows stay: there the program has to be seen.)
fn timeline_previews(snapshot: &Snapshot) -> Vec<usize> {
    let Some(edited) = snapshot.edited_timeline.as_ref() else { return vec![] };
    let previews_one = |me: usize, fits: &dyn Fn(&SceneId) -> bool| {
        let view = &snapshot.mes[me].view;
        view.preview.as_ref().filter(|_| view.transition_position.is_none()).is_some_and(|preview| fits(&preview.scene))
    };
    match snapshot.edited_view {
        EditedView::Timeline => (0..snapshot.mes.len()).filter(|me| previews_one(*me, &|scene| scene == edited)).collect(),
        EditedView::Preview => [snapshot.active_me.index()].into_iter().filter(|me| *me < snapshot.mes.len() && previews_one(*me, &|_| true)).collect(),
        EditedView::Tiles => vec![],
    }
}

/// `fbo` opaque: transparent program parts (keys, FTB) show as black. Then the context's own framebuffer again.
fn finish(ctx: &OffscreenGlContext, fbo: GLuint) {
    let g = &ctx.gl;
    unsafe {
        (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
        (g.Disable)(gl::SCISSOR_TEST);
        (g.ColorMask)(0, 0, 0, 1);
        (g.ClearColor)(0.0, 0.0, 0.0, 1.0);
        (g.Clear)(gl::COLOR_BUFFER_BIT);
        (g.ColorMask)(1, 1, 1, 1);
        (g.BindFramebuffer)(gl::FRAMEBUFFER, ctx.fbo);
    }
}

/// A picture copied into the multiview: its framebuffer and size, the rectangle (x0, y0, x1, y1) it fills.
struct Tile {
    from: GLuint,
    size: (i32, i32),
    to: (i32, i32, i32, i32),
}

/// The tiles into `fbo`, their places (in the layout's pixels) `scale` times.
fn blit_tiles(g: &gl::Gl, fbo: GLuint, tiles: &[Tile], scale: i32) {
    unsafe {
        (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, fbo);
        for tile in tiles {
            let (x0, y0, x1, y1) = (tile.to.0 * scale, tile.to.1 * scale, tile.to.2 * scale, tile.to.3 * scale);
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

#[cfg(test)]
mod tests {
    use laterna_core::api::me_view::MeView;
    use laterna_show_mixing::OnPreview;
    use laterna_core::api::snapshot::MeSnapshot;

    use super::*;

    /// An ME's frame of `size`: program red, preview green.
    fn frames(ctx: &OffscreenGlContext, size: (i32, i32)) -> (Arc<Frames>, Vec<RenderTarget>) {
        let g = &ctx.gl;
        let targets: Vec<RenderTarget> = (0..8).map(|_| RenderTarget::new(g, size.0, size.1).unwrap()).collect();
        for (i, target) in targets.iter().enumerate() {
            unsafe {
                (g.BindFramebuffer)(gl::FRAMEBUFFER, target.fbo);
                (g.ClearColor)((i % 2 == 0) as i32 as f32, (i % 2) as f32, 0.0, 1.0);
                (g.Clear)(gl::COLOR_BUFFER_BIT);
            }
        }
        let textures = std::array::from_fn(|i| (targets[2 * i].texture, targets[2 * i + 1].texture));
        let frames = Frames { width: size.0, height: size.1, program_size: size, preview_size: size, textures, ring: Default::default(), mark: Default::default(), stride: 1.into() };
        frames.ring.publish(g, 0, true);
        (Arc::new(frames), targets)
    }

    fn me(preview: &str, transition_position: Option<f64>) -> MeSnapshot {
        let preview = Some(OnPreview { scene: preview.into(), render_time: Default::default(), held: false });
        MeSnapshot { view: Arc::new(MeView { preview, transition_position, ..Default::default() }), ..Default::default() }
    }

    /// Only the previews that show the edited timeline fill it, without tallies and panels; an AUTO brings the rows back.
    #[test]
    fn a_timelines_preview_fills_it() {
        let _gl = gl::TEST_LOCK.lock();
        let ctx = OffscreenGlContext::new(16, 16).unwrap();
        let (stage, _stage) = frames(&ctx, (64, 36));
        let (led, _led) = frames(&ctx, (96, 32));
        let mut twice = Multiview::new(&ctx, vec![stage.clone(), led.clone()], 2).unwrap();
        let mut multiview = Multiview::new(&ctx, vec![stage, led], 1).unwrap();
        let rows = multiview.size();
        assert_eq!(twice.size(), (rows.0 * 2, rows.1 * 2), "a large window: twice the layout");
        twice.draw(&ctx, &Snapshot { mes: vec![me("g/other", None), me("g/other", None)], ..Default::default() });
        twice.done(&ctx.gl);
        twice.delete(&ctx.gl);
        let edited = std::cell::Cell::new(true);
        let edited_view = std::cell::Cell::new(EditedView::Timeline);
        let mut drawn = |mes: Vec<MeSnapshot>| {
            let edited_timeline = edited.get().then(|| "g/evening".into());
            multiview.draw(&ctx, &Snapshot { mes, edited_timeline, edited_view: edited_view.get(), ..Default::default() });
            multiview.done(&ctx.gl);
            let green = multiview.read_rgba(&ctx).chunks(4).all(|pixel| pixel == [0, 255, 0, 255]);
            (multiview.size(), green)
        };
        assert_eq!(drawn(vec![me("g/other", None), me("g/other", None)]), (rows, false));
        assert_eq!(drawn(vec![me("g/evening", None), me("g/other", None)]), ((1280, 720), true));
        assert_eq!(drawn(vec![me("g/evening", None), me("g/evening", None)]), ((1280, 720 + 426), true));
        assert_eq!(drawn(vec![me("g/evening", Some(0.5)), me("g/other", None)]), (rows, false));
        edited_view.set(EditedView::Preview);
        assert_eq!(drawn(vec![me("g/other", None), me("g/evening", None)]), ((1280, 720), true), "FULL VIEW in Source mode: the active ME's preview");
        edited_view.set(EditedView::Tiles);
        assert_eq!(drawn(vec![me("g/evening", None), me("g/other", None)]), (rows, false), "FULL VIEW off");
        edited_view.set(EditedView::Timeline);
        edited.set(false);
        assert_eq!(drawn(vec![me("g/evening", None), me("g/other", None)]), (rows, false), "nobody edits it");
        multiview.delete(&ctx.gl);
    }
}
