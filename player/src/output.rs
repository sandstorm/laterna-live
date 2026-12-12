//! Where finished frames go. Every output gets a framebuffer of the context after each frame (`Headless::fbo`, or
//! in the switcher the feed it is routed to; GL rows bottom-up): GPU outputs (Syphon) copy it on the GPU, the rest
//! read pixels back.
//!
//! Implemented: PNG sequence (conformance), Syphon server (macOS, syphon.rs), DeckLink playout (decklink.rs).
//! Planned (see README "Live outputs"): fill + key on two windows/displays (colour on one, alpha as grey on the
//! other).

use crate::gl::{GLuint, Headless};
use crate::png;

pub trait Output {
    /// Sends the frame in framebuffer `src` (of `gl`'s context, `gl`'s size); `index` counts frames from 1.
    fn present(&mut self, gl: &Headless, src: GLuint, index: u64) -> Result<(), String>;
    /// Releases GL resources; called once while the context is still current.
    fn close(&mut self, _gl: &Headless) {}
    /// Outputs with their own clock (DeckLink) pace the render loop: present() blocks at this rate.
    fn frame_rate(&self) -> Option<f64> {
        None
    }
    /// Outputs that need a fixed frame size (a DeckLink video mode).
    fn size(&self) -> Option<(i32, i32)> {
        None
    }
}

/// Sends the frame to every output; the first error stops it.
pub fn present_all(outputs: &mut [Box<dyn Output>], gl: &Headless, src: GLuint, index: u64) -> Result<(), String> {
    outputs.iter_mut().try_for_each(|o| o.present(gl, src, index))
}

/// Writes frame_NNNN.png files for selected frame numbers.
pub struct PngSequence {
    pub dir: String,
    pub frames: Vec<u64>,
}

impl Output for PngSequence {
    fn present(&mut self, gl: &Headless, src: GLuint, index: u64) -> Result<(), String> {
        if !self.frames.contains(&index) {
            return Ok(());
        }
        let file = format!("{}/frame_{:04}.png", self.dir, index);
        let rgba = gl.read_rgba_from(src);
        std::fs::write(&file, png::encode_rgba(gl.width as u32, gl.height as u32, &rgba)).map_err(|e| format!("{}: {}", file, e))
    }
}
