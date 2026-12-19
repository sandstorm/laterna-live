//! Frames of an ME as numbered PNG files (conformance of the switcher, `--png` in tests).

use laterna_base_gl::{OffscreenGlContext, GLuint};
use laterna_base_media::png;
use laterna_core::output::{Output, OutputError};

/// Writes frame_NNNN.png files for selected frame numbers.
pub struct PngSequence {
    pub dir: String,
    pub frames: Vec<u64>,
}

impl Output for PngSequence {
    fn present(&mut self, gl: &OffscreenGlContext, src: GLuint, index: u64) -> Result<(), OutputError> {
        if !self.frames.contains(&index) {
            return Ok(());
        }
        let file = format!("{}/frame_{:04}.png", self.dir, index);
        let rgba = gl.read_rgba_from(src);
        std::fs::write(&file, png::encode_rgba(gl.width as u32, gl.height as u32, &rgba)).map_err(|e| OutputError::Retry(format!("{}: {}", file, e)))
    }
}
