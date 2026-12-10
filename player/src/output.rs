//! Where finished frames go. Every output gets the frame in the context's offscreen framebuffer
//! (`Headless::fbo`, GL rows bottom-up) after each frame: GPU outputs (Syphon) copy it on the GPU,
//! the rest read pixels back.
//!
//! Implemented: PNG sequence (conformance), Syphon server (macOS, syphon.rs), DeckLink playout (decklink.rs).
//! Planned (see README "Live outputs"): fill + key on two windows/displays (colour on one, alpha as grey on the
//! other).

use crate::gl::Headless;
use crate::png;

pub trait Output {
    /// `index` counts frames from 1.
    fn present(&mut self, gl: &Headless, index: u64) -> Result<(), String>;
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

/// Writes frame_NNNN.png files for selected frame numbers.
pub struct PngSequence {
    pub dir: String,
    pub frames: Vec<u64>,
}

impl Output for PngSequence {
    fn present(&mut self, gl: &Headless, index: u64) -> Result<(), String> {
        if !self.frames.contains(&index) {
            return Ok(());
        }
        let file = format!("{}/frame_{:04}.png", self.dir, index);
        let rgba = gl.read_rgba();
        std::fs::write(&file, png::encode_rgba(gl.width as u32, gl.height as u32, &rgba)).map_err(|e| format!("{}: {}", file, e))
    }
}
