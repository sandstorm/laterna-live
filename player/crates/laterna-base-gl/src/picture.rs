//! `Picture`: a finished frame on its way to an output, as a rectangle of a framebuffer. `Gl::show_picture` is the one
//! place that puts one onto a target of any size (a window, a card's frame, a shared surface).

use crate::{Gl, GLenum, GLuint, RenderTarget, COLOR_BUFFER_BIT, DRAW_FRAMEBUFFER, LINEAR, NEAREST, READ_FRAMEBUFFER};

/// A rectangle of a framebuffer, in pixels from the bottom left.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// What an output shows: this area of this framebuffer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Picture {
    pub fbo: GLuint,
    pub area: Area,
}

impl Picture {
    /// All of a framebuffer of `width` x `height`.
    pub fn whole(fbo: GLuint, (width, height): (i32, i32)) -> Picture {
        Picture { fbo, area: Area { x: 0, y: 0, width, height } }
    }

    pub fn size(&self) -> (i32, i32) {
        (self.area.width, self.area.height)
    }
}

/// Which row of the target is the first: GL's bottom one, or the top one (surfaces of other systems).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rows {
    BottomUp,
    TopDown,
}

/// Where a picture of `from` goes in a target of `into`: as large as it gets, centred, its aspect kept.
fn letterbox(from: (i32, i32), into: (i32, i32)) -> Area {
    let (from_width, from_height) = (from.0.max(1) as f64, from.1.max(1) as f64);
    let scale = (into.0 as f64 / from_width).min(into.1 as f64 / from_height);
    let (width, height) = ((from_width * scale).round() as i32, (from_height * scale).round() as i32);
    Area { x: (into.0 - width) / 2, y: (into.1 - height) / 2, width, height }
}

impl Gl {
    /// Puts `picture` into framebuffer `target` of `size`: scaled to fit, its aspect kept, black bars around it. The
    /// scissor has to be off; `target` stays bound for drawing.
    pub fn show_picture(&self, picture: &Picture, target: GLuint, size: (i32, i32), rows: Rows) {
        let Area { x, y, width, height } = picture.area;
        let to = letterbox(picture.size(), size);
        let (bottom, top) = match rows {
            Rows::BottomUp => (to.y, to.y + to.height),
            Rows::TopDown => (to.y + to.height, to.y),
        };
        let filter = if (to.width, to.height) == (width, height) { NEAREST } else { LINEAR };
        unsafe {
            (self.BindFramebuffer)(DRAW_FRAMEBUFFER, target);
            (self.Viewport)(0, 0, size.0, size.1);
            (self.ClearColor)(0.0, 0.0, 0.0, 1.0);
            (self.Clear)(COLOR_BUFFER_BIT);
            (self.BindFramebuffer)(READ_FRAMEBUFFER, picture.fbo);
            (self.BlitFramebuffer)(x, y, x + width, y + height, to.x, bottom, to.x + to.width, top, COLOR_BUFFER_BIT, filter as GLenum);
        }
    }
}

/// Pictures at the one size an output takes (a card's video mode). One that has it already is not copied.
#[derive(Default)]
pub struct FixedSize {
    /// the picture scaled to this size, made when the first one needs it
    scaled: Option<(RenderTarget, (i32, i32))>,
}

impl FixedSize {
    /// A framebuffer of `size` that shows `picture`.
    pub fn fbo(&mut self, g: &Gl, picture: &Picture, size: (i32, i32)) -> Result<GLuint, String> {
        if picture.area == Picture::whole(picture.fbo, size).area {
            return Ok(picture.fbo);
        }
        if self.scaled.as_ref().is_none_or(|(_, is)| *is != size) {
            self.delete(g);
            self.scaled = Some((RenderTarget::new(g, size.0, size.1)?, size));
        }
        let fbo = self.scaled.as_ref().map_or(0, |(target, _)| target.fbo);
        g.show_picture(picture, fbo, size, Rows::BottomUp);
        Ok(fbo)
    }

    pub fn delete(&mut self, g: &Gl) {
        if let Some((target, _)) = self.scaled.take() {
            target.delete(g);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{OffscreenGlContext, FRAMEBUFFER, SCISSOR_TEST, TEST_LOCK};

    #[test]
    fn a_picture_keeps_its_aspect() {
        assert_eq!(letterbox((1920, 1080), (1920, 1080)), Area { x: 0, y: 0, width: 1920, height: 1080 });
        assert_eq!(letterbox((100, 100), (1920, 1080)), Area { x: 420, y: 0, width: 1080, height: 1080 });
        assert_eq!(letterbox((1332, 1116), (640, 1000)), Area { x: 0, y: 232, width: 640, height: 536 });
    }

    /// The left half of a framebuffer (red, the right one green) into a wide target: red between black bars. The whole
    /// at its own size is not copied.
    #[test]
    fn an_area_goes_to_a_target_of_another_size() {
        let _gl = TEST_LOCK.lock();
        let ctx = OffscreenGlContext::new(16, 16).unwrap();
        let g = &ctx.gl;
        let from = RenderTarget::new(g, 8, 4).unwrap();
        unsafe {
            (g.BindFramebuffer)(FRAMEBUFFER, from.fbo);
            (g.Enable)(SCISSOR_TEST);
            for (x, colour) in [(0, [1.0, 0.0]), (4, [0.0, 1.0])] {
                (g.Scissor)(x, 0, 4, 4);
                (g.ClearColor)(colour[0], colour[1], 0.0, 1.0);
                (g.Clear)(COLOR_BUFFER_BIT);
            }
            (g.Disable)(SCISSOR_TEST);
        }
        let mut fixed = FixedSize::default();
        let whole = Picture::whole(from.fbo, (8, 4));
        assert_eq!(fixed.fbo(g, &whole, (8, 4)).unwrap(), from.fbo);
        let left = Picture { area: Area { width: 4, ..whole.area }, ..whole };
        let fbo = fixed.fbo(g, &left, (16, 8)).unwrap();
        unsafe { (g.BindFramebuffer)(FRAMEBUFFER, fbo) };
        let row: Vec<[u8; 4]> = g.read_pixels([0, 4, 16, 1]).chunks(4).map(|pixel| pixel.try_into().unwrap()).collect();
        assert_eq!((row[1], row[8], row[14]), ([0, 0, 0, 255], [255, 0, 0, 255], [0, 0, 0, 255]));
        fixed.delete(g);
        from.delete(g);
    }
}
