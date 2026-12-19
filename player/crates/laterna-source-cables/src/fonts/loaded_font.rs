//! A font file loaded once per process and shared by every engine that uses it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;
use ab_glyph::FontVec;
use parking_lot::Mutex;
use super::font_file::decode_font_file;

/// A loaded font with the vertical metrics Chrome's canvas uses.
pub struct LoadedFont {
    pub font: FontVec,
    pub upem: f32,
    /// hhea ascender / descender (positive down), font units
    pub ascent: f32,
    pub descent: f32,
    /// OS/2 sTypoAscender / -sTypoDescender, font units (hhea when there is no OS/2 table)
    pub typo_ascent: f32,
    pub typo_descent: f32,
}

impl std::ops::Deref for LoadedFont {
    type Target = FontVec;
    fn deref(&self) -> &FontVec {
        &self.font
    }
}

impl LoadedFont {
    /// The font file `path` (.ttf, .otf, .ttc, .woff), read once per process as long as it does not change.
    pub(super) fn load(path: &Path) -> Result<Arc<LoadedFont>, String> {
        static FILES: Mutex<Vec<(PathBuf, Option<SystemTime>, Arc<LoadedFont>)>> = Mutex::new(Vec::new());
        let at = |e: std::io::Error| format!("{}: {}", path.display(), e);
        let time = std::fs::metadata(path).map_err(at)?.modified().ok();
        let known = |files: &Vec<(PathBuf, Option<SystemTime>, Arc<LoadedFont>)>| files.iter().find(|(p, t, _)| p == path && *t == time).map(|x| x.2.clone());
        if let Some(f) = known(&FILES.lock()) {
            return Ok(f);
        }
        // read outside the lock: another source may need a font that is there
        let data = std::fs::read(path).map_err(at)?;
        let data = if data.starts_with(b"wOF") { decode_font_file(&data)? } else { data };
        let font = Arc::new(LoadedFont::from_data(data).ok_or_else(|| format!("{}: not a font", path.display()))?);
        let mut files = FILES.lock();
        if let Some(f) = known(&files) {
            return Ok(f);
        }
        files.retain(|(p, ..)| p != path);
        files.push((path.to_path_buf(), time, font.clone()));
        Ok(font)
    }

    fn from_data(data: Vec<u8>) -> Option<LoadedFont> {
        let face = ttf_parser::Face::parse(&data, 0).ok()?;
        let (ascent, descent) = (face.ascender() as f32, -(face.descender() as f32));
        let typo_ascent = face.typographic_ascender().map(|v| v as f32).unwrap_or(ascent);
        let typo_descent = face.typographic_descender().map(|v| -(v as f32)).unwrap_or(descent);
        let upem = face.units_per_em() as f32;
        let font = FontVec::try_from_vec(data).ok()?;
        Some(LoadedFont { font, upem, ascent, descent, typo_ascent, typo_descent })
    }

    /// Chrome's canvas textBaseline "top": the em box top, typo ascent normalized to 1em,
    /// in 26.6 fixed point. Returns the distance from the top baseline down to the alphabetic one.
    pub fn top_baseline(&self, font_size: f32) -> f32 {
        let em_ascent = font_size * self.typo_ascent / (self.typo_ascent + self.typo_descent);
        (em_ascent * 64.0).round() / 64.0
    }

    /// (rounded ascent, rounded descent) in px, as Chrome's FontMetrics::Ascent()/Descent().
    pub fn ascent_descent(&self, font_size: f32) -> (f32, f32) {
        let s = font_size / self.upem;
        ((self.ascent * s).round(), (self.descent * s).round())
    }
}
