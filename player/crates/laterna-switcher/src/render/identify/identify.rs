//! `Identify`: the outputs of an ME (or of the multiview) that show the test image now, each with its picture; with IDENTIFY it flashes.

use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, GLuint, Gl, Picture, RenderTarget};
use laterna_show_types::time::ShowSeconds;
use laterna_core::api::command::IdentifyRequest;
use laterna_core::show::routing::route::{Route, Shown as Source, Sink};

use crate::clock::FrameRate;
use super::grid::grid;
use super::picture::{moving, picture};

/// The page repeats what it wants; without it (the page is gone) the feeds come back after this.
const LASTS: Duration = Duration::from_millis(1800);

/// Flashing: this long per flash, and dark for this long of it. Two a second: more than three can set off seizures.
const FLASH: f64 = 0.5;
const DARK: f64 = 0.17;

fn dark(time: f64) -> bool {
    time.rem_euclid(FLASH) >= FLASH - DARK
}

struct Shown {
    sink: Sink,
    flash: bool,
    /// its section's (an output shows it whole and upright), else the ME's
    size: (i32, i32),
    /// the picture without what moves
    still: RenderTarget,
    target: RenderTarget,
}

/// The grid over the ME's whole picture: one for all outputs.
struct Grid {
    size: (i32, i32),
    target: RenderTarget,
}

#[derive(Default)]
pub struct Identify {
    asked: Vec<IdentifyRequest>,
    /// the size of the pictures and the frame rate in them (a card in another mode has it only once it is open again)
    format: Option<((i32, i32), FrameRate)>,
    shown: Vec<Shown>,
    /// the outputs that show the grid instead, and that
    on_grid: Vec<Sink>,
    grid: Option<Grid>,
    until: Option<Instant>,
}

impl Identify {
    /// These outputs show it now (none: all show their feeds again).
    pub fn set(&mut self, g: &Gl, asked: Vec<IdentifyRequest>, size: (i32, i32), rate: FrameRate) -> Result<(), String> {
        self.until = Some(Instant::now() + LASTS);
        let (on_grid, asked): (Vec<_>, Vec<_>) = asked.into_iter().partition(|ask| ask.grid);
        self.set_grid(g, on_grid.into_iter().map(|ask| ask.route.sink).collect(), size)?;
        if self.same_pictures(&asked, (size, rate)) {
            for (shown, ask) in self.shown.iter_mut().zip(&asked) {
                shown.flash = ask.flash;
            }
            self.asked = asked;
            return Ok(());
        }
        self.clear_shown(g);
        for ask in &asked {
            self.shown.push(Shown::new(g, ask, size, rate)?);
        }
        (self.asked, self.format) = (asked, Some((size, rate)));
        Ok(())
    }

    /// `on_grid` show the grid (none: it is let go).
    fn set_grid(&mut self, g: &Gl, on_grid: Vec<Sink>, size: (i32, i32)) -> Result<(), String> {
        self.on_grid = on_grid;
        if self.grid.as_ref().is_some_and(|grid| self.on_grid.is_empty() || grid.size != size) {
            self.clear_grid(g);
        }
        if !self.on_grid.is_empty() && self.grid.is_none() {
            let target = RenderTarget::new(g, size.0, size.1)?;
            upload(g, &target, size, &grid(size.0 as usize, size.1 as usize));
            self.grid = Some(Grid { size, target });
        }
        Ok(())
    }

    /// The same pictures as now: at most which of them flash differs.
    fn same_pictures(&self, asked: &[IdentifyRequest], format: ((i32, i32), FrameRate)) -> bool {
        let same = |a: &IdentifyRequest, b: &IdentifyRequest| (&a.route, &a.lines) == (&b.route, &b.lines);
        asked.len() == self.asked.len() && asked.iter().zip(&self.asked).all(|(a, b)| same(a, b)) && self.format == Some(format)
    }

    pub fn clear(&mut self, g: &Gl) {
        self.clear_shown(g);
        self.clear_grid(g);
        self.on_grid.clear();
    }

    fn clear_grid(&mut self, g: &Gl) {
        if let Some(grid) = self.grid.take() {
            grid.target.delete(g);
        }
    }

    fn clear_shown(&mut self, g: &Gl) {
        for shown in self.shown.drain(..) {
            shown.still.delete(g);
            shown.target.delete(g);
        }
        self.asked.clear();
    }

    /// Draws this frame's (`time`: the show clock's). Leaves the scissor off and no framebuffer of its own bound (`back`).
    pub fn draw(&mut self, g: &Gl, time: ShowSeconds, rate: FrameRate, back: GLuint) {
        if self.shown.is_empty() && self.grid.is_none() {
            return;
        }
        if self.until.is_none_or(|until| Instant::now() > until) {
            return self.clear(g);
        }
        for shown in &self.shown {
            shown.draw(g, time.as_f64(), rate);
        }
        unsafe {
            (g.Disable)(gl::SCISSOR_TEST);
            (g.ClearColor)(0.0, 0.0, 0.0, 0.0);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, back);
        }
    }

    /// What this output shows instead of its picture (one with a section shows that of the `grid`).
    pub fn of(&self, route: &Route) -> Option<Picture> {
        if let Some(shown) = self.shown.iter().find(|shown| shown.sink.is(&route.sink)) {
            return Some(Picture::whole(shown.target.fbo, shown.size));
        }
        let grid = self.grid.as_ref().filter(|_| route.section.is_none() && self.is_on_grid(route))?;
        Some(Picture::whole(grid.target.fbo, grid.size))
    }

    /// The grid as a texture, if this output shows it now.
    pub fn grid(&self, route: &Route) -> Option<GLuint> {
        self.grid.as_ref().filter(|_| self.is_on_grid(route)).map(|grid| grid.target.texture)
    }

    fn is_on_grid(&self, route: &Route) -> bool {
        self.on_grid.iter().any(|sink| sink.is(&route.sink))
    }
}

impl Shown {
    /// The picture of `ask`'s output, painted once.
    fn new(g: &Gl, ask: &IdentifyRequest, size: (i32, i32), rate: FrameRate) -> Result<Shown, String> {
        let side = |v: f64| v.round().clamp(16.0, 8192.0) as i32;
        let (w, h) = ask.route.section.map_or(size, |section| (side(section.size().0), side(section.size().1)));
        let still = RenderTarget::new(g, w, h)?;
        let card = matches!(ask.route.sink, Sink::DeckLink(_));
        let feed = match &ask.route.shows {
            Source::Multiview => "multiview".to_string(),
            Source::Me { me, feed, .. } => format!("{} - {}", me, feed.name()),
        };
        let px = picture(w as usize, h as usize, &[&ask.lines[0], &ask.lines[1], &feed, &format!("{}x{}  {} FPS", w, h, rate)], !card);
        upload(g, &still, (w, h), &px);
        Ok(Shown { sink: ask.route.sink.clone(), flash: ask.flash, size: (w, h), still, target: RenderTarget::new(g, w, h)? })
    }

    /// The still picture with what moves at `time` on it, or dark while it flashes.
    fn draw(&self, g: &Gl, time: f64, rate: FrameRate) {
        let (w, h) = self.size;
        unsafe {
            (g.Disable)(gl::SCISSOR_TEST);
            (g.ColorMask)(1, 1, 1, 1);
            if self.flash && dark(time) {
                (g.BindFramebuffer)(gl::FRAMEBUFFER, self.target.fbo);
                (g.ClearColor)(0.0, 0.0, 0.0, 0.0);
                (g.Clear)(gl::COLOR_BUFFER_BIT);
                return;
            }
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, self.still.fbo);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, self.target.fbo);
            (g.BlitFramebuffer)(0, 0, w, h, 0, 0, w, h, gl::COLOR_BUFFER_BIT, gl::NEAREST as _);
            (g.Enable)(gl::SCISSOR_TEST);
            (g.ClearColor)(1.0, 1.0, 1.0, 1.0);
            for (x, y, rect_w, rect_h) in moving(w, h, time, rate) {
                (g.Scissor)(x, y, rect_w, rect_h);
                (g.Clear)(gl::COLOR_BUFFER_BIT);
            }
        }
    }
}

fn upload(g: &Gl, target: &RenderTarget, (w, h): (i32, i32), px: &[u8]) {
    unsafe {
        (g.BindTexture)(gl::TEXTURE_2D, target.texture);
        (g.TexImage2D)(gl::TEXTURE_2D, 0, gl::RGBA8 as i32, w, h, 0, gl::RGBA, gl::UNSIGNED_BYTE, px.as_ptr() as *const _);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flashes_twice_a_second() {
        let dark: Vec<bool> = (0..50).map(|k| dark(k as f64 / 50.0)).collect();
        assert_eq!(dark.windows(2).filter(|d| !d[0] && d[1]).count(), 2);
        assert!(!dark[0] && dark.iter().filter(|d| **d).count() < 20, "mostly the picture");
    }
}
