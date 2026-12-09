//! Where finished frames go. The mixer hands every output the composited frame; outputs that
//! can take a GPU texture directly (window, Syphon) should, the rest read pixels back.
//!
//! Implemented: PNG sequence (headless, used by the conformance suite).
//! Planned (need hardware / platform SDKs, see README "Outputs"):
//!   - Window:   borderless fullscreen on a chosen display (HDMI/DP), vsync, own present thread
//!   - FillKey:  two windows/displays, colour on one and alpha as grey on the other
//!   - Syphon:   macOS texture sharing (zero-copy needs the Metal backend: ANGLE-Metal or wgpu)
//!   - DeckLink: Blackmagic SDI/HDMI playout, async PBO readback, scheduled playback;
//!               either one channel fill-only (no alpha) or two channels fill + key (alpha),
//!               which needs the patch rendered with a transparent MainLoop

use crate::png;

pub struct Frame<'a> {
    pub index: u64,
    pub width: u32,
    pub height: u32,
    /// RGBA, top row first, straight (not premultiplied) alpha
    pub rgba: &'a [u8],
}

pub trait Output {
    fn present(&mut self, frame: &Frame) -> Result<(), String>;
}

/// Writes frame_NNNN.png files for selected frame numbers.
pub struct PngSequence {
    pub dir: String,
    pub frames: Vec<u64>,
}

impl Output for PngSequence {
    fn present(&mut self, f: &Frame) -> Result<(), String> {
        if !self.frames.contains(&f.index) {
            return Ok(());
        }
        let file = format!("{}/frame_{:04}.png", self.dir, f.index);
        std::fs::write(&file, png::encode_rgba(f.width, f.height, f.rgba)).map_err(|e| format!("{}: {}", file, e))
    }
}
