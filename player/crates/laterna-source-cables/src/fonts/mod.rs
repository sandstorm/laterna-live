//! Font lookup and glyph rasterization for the text ops (ttf-parser for names, ab_glyph for
//! outlines). Stands in for the browser's canvas 2D text: `measure` is ctx.measureText().width,
//! `fill_text` is ctx.fillText() with textAlign "left" and textBaseline "alphabetic".
//!
//! The system's fonts are looked at once per process (`system_faces`: the few tables with names and weights, not the
//! whole files), and a loaded font file is shared by all engines of the process (a patch loaded again reuses it). A font
//! installed later is found after a restart.

mod faces;
mod font_db;
mod font_file;
mod loaded_font;
mod text;

#[cfg(test)]
mod tests;

pub use faces::{FaceEntry, system_faces};
pub use font_db::{FontDb, css_weight};
pub use font_file::decode_font_file;
pub use loaded_font::LoadedFont;
pub use text::{css_px_scale, fill_text, fill_text_spaced, ink_extent, measure, measure_spaced};

