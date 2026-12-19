//! The test image an output shows instead of its feed while the Outputs page asks for it (IDENTIFY held, or the test image
//! on all outputs): which output it is, its connection, what it shows, size and frame rate, over colour bars, a grey ramp
//! and a frame at the very edge (what of it is missing, the screen cuts off). A line runs across once in 2 seconds, with
//! a flash and a counter (seconds:frame) at the bottom, all from the show clock: outputs in step show the same at the
//! same time. With IDENTIFY the image flashes.
//!
//! The key signal (alpha) of a card shows it too: the texts white on black, the bars in grey.

use std::time::{Duration, Instant};

use super::route::{Route, Sink};
use laterna_base_gl::{self as gl, Gl, GLuint};
use laterna_base_gl::RenderTarget;
use laterna_base_media::pixelfont::{glyph, text};

/// The page repeats what it wants; without it (the page is gone) the feeds come back after this.
const LASTS: Duration = Duration::from_millis(1800);
/// The line's way across, seconds.
const SWEEP: f64 = 2.0;

/// Flashing: this long per flash, and dark for this long of it. Two a second: more than three can set off seizures.
const FLASH: f64 = 0.5;
const DARK: f64 = 0.17;

fn dark(time: f64) -> bool {
    time.rem_euclid(FLASH) >= FLASH - DARK
}

/// An output that shows it: its route, and the page's words for it (name, connection).
#[derive(Clone, PartialEq, Debug)]
pub struct Ask {
    pub route: Route,
    pub lines: [String; 2],
    /// it flashes (IDENTIFY: which one of these screens is it?)
    pub flash: bool,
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
    asked: Vec<Ask>,
    /// the frame rate in the pictures (a card in another mode has it only once it is open again)
    fps: f64,
    shown: Vec<Shown>,
    until: Option<Instant>,
}

impl Identify {
    /// These outputs of the ME show it now (none: all show their feeds again).
    pub fn set(&mut self, g: &Gl, asked: Vec<Ask>, (w, h): (i32, i32), fps: f64) -> Result<(), String> {
        self.until = Some(Instant::now() + LASTS);
        // (the same pictures: only which of them flash)
        let same = |a: &Ask, b: &Ask| (&a.route, &a.lines) == (&b.route, &b.lines);
        if asked.len() == self.asked.len() && asked.iter().zip(&self.asked).all(|(a, b)| same(a, b)) && fps == self.fps {
            for (s, a) in self.shown.iter_mut().zip(&asked) {
                s.flash = a.flash;
            }
            self.asked = asked;
            return Ok(());
        }
        self.clear(g);
        for a in &asked {
            let still = RenderTarget::new(g, w, h)?;
            let card = matches!(a.route.sink, Sink::DeckLink(_));
            let feed = format!("{} - {}", a.route.me, a.route.feed.name());
            let px = picture(w as usize, h as usize, &[&a.lines[0], &a.lines[1], &feed, &format!("{}x{}  {} FPS", w, h, (fps * 100.0).round() / 100.0)], !card);
            unsafe {
                (g.BindTexture)(gl::TEXTURE_2D, still.texture);
                (g.TexImage2D)(gl::TEXTURE_2D, 0, gl::RGBA8 as i32, w, h, 0, gl::RGBA, gl::UNSIGNED_BYTE, px.as_ptr() as *const _);
            }
            self.shown.push(Shown { sink: a.route.sink.clone(), flash: a.flash, still, target: RenderTarget::new(g, w, h)? });
        }
        (self.asked, self.fps) = (asked, fps);
        Ok(())
    }

    pub fn clear(&mut self, g: &Gl) {
        for s in self.shown.drain(..) {
            s.still.delete(g);
            s.target.delete(g);
        }
        self.asked.clear();
    }

    /// Draws this frame's (`time`: the show clock's). Leaves the scissor off and no framebuffer of its own bound (`back`).
    pub fn draw(&mut self, g: &Gl, (w, h): (i32, i32), time: f64, fps: f64, back: GLuint) {
        if self.shown.is_empty() {
            return;
        }
        if self.until.is_none_or(|t| Instant::now() > t) {
            return self.clear(g);
        }
        for s in &self.shown {
            unsafe {
                (g.Disable)(gl::SCISSOR_TEST);
                (g.ColorMask)(1, 1, 1, 1);
                if s.flash && dark(time) {
                    (g.BindFramebuffer)(gl::FRAMEBUFFER, s.target.fbo);
                    (g.ClearColor)(0.0, 0.0, 0.0, 0.0);
                    (g.Clear)(gl::COLOR_BUFFER_BIT);
                    continue;
                }
                (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, s.still.fbo);
                (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, s.target.fbo);
                (g.BlitFramebuffer)(0, 0, w, h, 0, 0, w, h, gl::COLOR_BUFFER_BIT, gl::NEAREST as _);
                (g.Enable)(gl::SCISSOR_TEST);
                (g.ClearColor)(1.0, 1.0, 1.0, 1.0);
                for (x, y, rw, rh) in moving(w, h, time, fps) {
                    (g.Scissor)(x, y, rw, rh);
                    (g.Clear)(gl::COLOR_BUFFER_BIT);
                }
            }
        }
        unsafe {
            (g.Disable)(gl::SCISSOR_TEST);
            (g.ClearColor)(0.0, 0.0, 0.0, 0.0);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, back);
        }
    }

    /// What this output shows instead of its feed.
    pub fn of(&self, sink: &Sink) -> Option<GLuint> {
        self.shown.iter().find(|s| s.sink == *sink).map(|s| s.target.fbo)
    }
}

/// The strip at the bottom, for what moves.
fn strip(h: i32) -> i32 {
    (h * 12 / 100).max(9)
}

/// The white rectangles of the moving part at `time` (x, y from the bottom, width, height).
fn moving(w: i32, h: i32, time: f64, fps: f64) -> Vec<(i32, i32, i32, i32)> {
    let mut out = vec![];
    let line = (w / 200).max(2);
    out.push((((time / SWEEP).rem_euclid(1.0) * w as f64) as i32, 0, line, h));
    let sh = strip(h);
    let second = time.rem_euclid(1.0);
    if second < 0.12 {
        // on each second
        out.push((sh / 4, sh / 4, sh, sh / 2));
    }
    let label = format!("{:02}:{:02}", time.rem_euclid(60.0) as u32, (second * fps + 1e-6) as u32);
    let scale = (sh / 9).max(1);
    let x0 = w - (label.len() as i32 * 6 + 2) * scale;
    for (i, c) in label.chars().enumerate() {
        for (row, bits) in glyph(c).iter().enumerate() {
            for (col, _) in bits.bytes().enumerate().filter(|(_, b)| *b == b'#') {
                out.push((x0 + (i as i32 * 6 + col as i32) * scale, (8 - row as i32) * scale, scale, scale));
            }
        }
    }
    out
}

/// The still part, rows from the bottom up as GL has them. `opaque`: else the alpha is made to be seen as a key.
fn picture(w: usize, h: usize, lines: &[&str], opaque: bool) -> Vec<u8> {
    // white, yellow, cyan, green, magenta, red, blue, black: 75 %
    const BARS: [[u8; 3]; 8] = [[191, 191, 191], [191, 191, 0], [0, 191, 191], [0, 191, 0], [191, 0, 191], [191, 0, 0], [0, 0, 191], [0, 0, 0]];
    let mut px = vec![0u8; w * h * 4];
    let bottom = h - strip(h as i32) as usize;
    let ramp = bottom - h * 12 / 100;
    let (bx, by, bw, bh) = (w * 14 / 100, h * 10 / 100, w * 72 / 100, h * 58 / 100);
    let edge = (h / 180).max(1);
    for y in 0..h {
        for x in 0..w {
            let boxed = (bx..bx + bw).contains(&x) && (by..by + bh).contains(&y);
            let c = if x < edge || y < edge || x >= w - edge || y >= h - edge {
                [255, 255, 255]
            } else if boxed {
                [12, 14, 40]
            } else if y < ramp {
                BARS[x * 8 / w]
            } else if y < bottom {
                // 0 to 100 % in 16 steps
                [((x * 16 / w) * 17) as u8; 3]
            } else {
                [0, 0, 0]
            };
            let luma = (c[0] as u32 * 54 + c[1] as u32 * 183 + c[2] as u32 * 19) / 256;
            let a = if opaque { 255 } else if boxed { 0 } else { luma as u8 };
            px[(y * w + x) * 4..][..4].copy_from_slice(&[c[0], c[1], c[2], a]);
        }
    }
    // the name large, the rest below it
    let (tx, tw) = (bx + bw * 3 / 100, bw * 94 / 100);
    let part = bh / 10;
    let mut y = by + part / 2;
    for (k, l) in lines.iter().enumerate() {
        let th = if k == 0 { part * 4 } else { part * 17 / 10 };
        text(&mut px, w, l, tx, y, tw, th, if k == 0 { [255, 255, 255, 255] } else { [255, 220, 60, 255] });
        y += th + part / 10;
    }
    let mut up = Vec::with_capacity(px.len());
    for row in px.chunks(w * 4).rev() {
        up.extend_from_slice(row);
    }
    up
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

    #[test]
    fn says_what_and_moves_with_the_clock() {
        let (w, h) = (768, 256);
        let px = picture(w, h, &["HDMI LED", "WALL", "LED - program", "768x256  50 FPS"], true);
        assert!(px.chunks(4).all(|p| p[3] == 255));
        assert_eq!(&px[..3], [255, 255, 255], "the frame is at the very edge");
        let key = picture(w, h, &["SDI 3", "", "", ""], false);
        let a = |x: usize, y: usize| key[((h - 1 - y) * w + x) * 4 + 3];
        assert_eq!((a(w / 2, h * 66 / 100), a(8, 8)), (0, 191), "the key: the box black, the white bar light grey");
        assert!(key.chunks(4).any(|p| p == [255, 255, 255, 255]), "and the text in it");
        let at = |t: f64| moving(768, 256, t, 50.0);
        assert_eq!((at(0.0)[0].0, at(1.0)[0].0, at(2.5)[0].0), (0, 384, 192));
        assert!(at(0.5).len() < at(0.5 + 0.48).len() + 60, "only white where a digit is");
        // every size a show may have
        for (w, h) in [(16, 16), (96, 32), (1080, 1920), (3840, 2160)] {
            assert_eq!(picture(w, h, &["DECKLINK 3", "DECKLINK DUO (4)", "STAGE - keys", "X"], false).len(), w * h * 4);
        }
    }

    /// LATERNA_PICTURE=<file.png> cargo test identify_png -- --ignored
    #[test]
    #[ignore]
    fn identify_png() {
        let (w, h) = (1920usize, 1080usize);
        let mut px = picture(w, h, &["DeckLink 3", "DeckLink Duo (4) - 1080p50 fill", "STAGE - program", "1920x1080  50 FPS"], true);
        for (x, y, rw, rh) in moving(w as i32, h as i32, 13.06, 50.0) {
            for yy in y..(y + rh).min(h as i32) {
                for xx in x..(x + rw).min(w as i32) {
                    px[(yy as usize * w + xx as usize) * 4..][..4].copy_from_slice(&[255; 4]);
                }
            }
        }
        let down: Vec<u8> = px.chunks(w * 4).rev().flatten().copied().collect();
        std::fs::write(std::env::var("LATERNA_PICTURE").unwrap(), laterna_base_media::png::encode_rgba(w as u32, h as u32, &down)).unwrap();
    }
}
