//! `Identify`: the outputs of an ME (or of the multiview) that show the test image now, each with its picture; with IDENTIFY it flashes.

use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, GLuint, Gl, Picture, RenderTarget};
use laterna_core::api::command::IdentifyRequest;
use laterna_core::show::route::{Shown as Source, Sink};

use crate::clock::FrameRate;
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
    /// the picture without what moves
    still: RenderTarget,
    target: RenderTarget,
}

#[derive(Default)]
pub struct Identify {
    asked: Vec<IdentifyRequest>,
    /// the size of the pictures and the frame rate in them (a card in another mode has it only once it is open again)
    format: Option<((i32, i32), FrameRate)>,
    shown: Vec<Shown>,
    until: Option<Instant>,
}

impl Identify {
    /// These outputs show it now (none: all show their feeds again).
    pub fn set(&mut self, g: &Gl, asked: Vec<IdentifyRequest>, size: (i32, i32), rate: FrameRate) -> Result<(), String> {
        self.until = Some(Instant::now() + LASTS);
        if self.same_pictures(&asked, (size, rate)) {
            for (shown, ask) in self.shown.iter_mut().zip(&asked) {
                shown.flash = ask.flash;
            }
            self.asked = asked;
            return Ok(());
        }
        self.clear(g);
        for ask in &asked {
            self.shown.push(Shown::new(g, ask, size, rate)?);
        }
        (self.asked, self.format) = (asked, Some((size, rate)));
        Ok(())
    }

    /// The same pictures as now: at most which of them flash differs.
    fn same_pictures(&self, asked: &[IdentifyRequest], format: ((i32, i32), FrameRate)) -> bool {
        let same = |a: &IdentifyRequest, b: &IdentifyRequest| (&a.route, &a.lines) == (&b.route, &b.lines);
        asked.len() == self.asked.len() && asked.iter().zip(&self.asked).all(|(a, b)| same(a, b)) && self.format == Some(format)
    }

    pub fn clear(&mut self, g: &Gl) {
        for shown in self.shown.drain(..) {
            shown.still.delete(g);
            shown.target.delete(g);
        }
        self.asked.clear();
    }

    /// Draws this frame's (`time`: the show clock's). Leaves the scissor off and no framebuffer of its own bound (`back`).
    pub fn draw(&mut self, g: &Gl, time: f64, rate: FrameRate, back: GLuint) {
        let Some((size, _)) = self.format.filter(|_| !self.shown.is_empty()) else { return };
        if self.until.is_none_or(|until| Instant::now() > until) {
            return self.clear(g);
        }
        for shown in &self.shown {
            shown.draw(g, size, time, rate);
        }
        unsafe {
            (g.Disable)(gl::SCISSOR_TEST);
            (g.ClearColor)(0.0, 0.0, 0.0, 0.0);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, back);
        }
    }

    /// What this output shows instead of its picture.
    pub fn of(&self, sink: &Sink) -> Option<Picture> {
        let shown = self.shown.iter().find(|shown| shown.sink.is(sink))?;
        self.format.map(|(size, _)| Picture::whole(shown.target.fbo, size))
    }
}

impl Shown {
    /// The picture of `ask`'s output, painted once.
    fn new(g: &Gl, ask: &IdentifyRequest, (w, h): (i32, i32), rate: FrameRate) -> Result<Shown, String> {
        let still = RenderTarget::new(g, w, h)?;
        let card = matches!(ask.route.sink, Sink::DeckLink(_));
        let feed = match &ask.route.shows {
            Source::Multiview => "multiview".to_string(),
            Source::Me { me, feed, .. } => format!("{} - {}", me, feed.name()),
        };
        let px = picture(w as usize, h as usize, &[&ask.lines[0], &ask.lines[1], &feed, &format!("{}x{}  {} FPS", w, h, rate)], !card);
        unsafe {
            (g.BindTexture)(gl::TEXTURE_2D, still.texture);
            (g.TexImage2D)(gl::TEXTURE_2D, 0, gl::RGBA8 as i32, w, h, 0, gl::RGBA, gl::UNSIGNED_BYTE, px.as_ptr() as *const _);
        }
        Ok(Shown { sink: ask.route.sink.clone(), flash: ask.flash, still, target: RenderTarget::new(g, w, h)? })
    }

    /// The still picture with what moves at `time` on it, or dark while it flashes.
    fn draw(&self, g: &Gl, (w, h): (i32, i32), time: f64, rate: FrameRate) {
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
