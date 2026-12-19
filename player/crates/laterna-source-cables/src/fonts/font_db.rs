//! `FontDb`: CSS family names (and the browser's substitutes) to fonts, plus the fonts a patch registers.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use super::faces::system_faces;
use super::loaded_font::LoadedFont;

/// Families the browser would substitute (CSS generic names, metric-compatible clones).
const ALIASES: &[(&str, &[&str])] = &[
    ("arial", &["arial", "liberation sans", "arimo", "helvetica", "dejavu sans"]),
    ("helvetica", &["helvetica", "arial", "liberation sans", "arimo", "dejavu sans"]),
    ("sans-serif", &["arial", "helvetica", "liberation sans", "dejavu sans", "inter"]),
    ("times new roman", &["times new roman", "liberation serif", "tinos", "dejavu serif"]),
    ("serif", &["times new roman", "times", "liberation serif", "dejavu serif"]),
    ("courier new", &["courier new", "liberation mono", "cousine", "dejavu sans mono"]),
    ("monospace", &["courier new", "liberation mono", "dejavu sans mono", "menlo"]),
];

#[derive(Default)]
pub struct FontDb {
    /// what `get_weight` found, by (family list, weight)
    loaded: RefCell<HashMap<(String, u16), Option<Arc<LoadedFont>>>>,
    // --- text ---
    /// document.fonts FontFace entries added by Ops.Html.FontFile: (css family, lowercase) -> font.
    /// They win over system fonts of the same name.
    registered: Vec<(String, Arc<LoadedFont>)>,
    /// bumped whenever a FontFace is added or removed (the "fontLoaded" patch event)
    version: u64,
}

/// CSS font-weight keyword or number
pub fn css_weight(w: &str) -> u16 {
    match w.trim() {
        "bold" | "bolder" => 700,
        "lighter" => 300,
        s => s.parse::<u16>().unwrap_or(400),
    }
}

impl FontDb {
    /// Resolves a CSS font family list at a weight (regular = 400), with fallbacks.
    pub fn get_weight(&self, css_family: &str, weight: u16) -> Option<Arc<LoadedFont>> {
        let key = (css_family.to_string(), weight);
        if let Some(f) = self.loaded.borrow().get(&key) {
            return f.clone();
        }
        let mut candidates: Vec<String> = vec![];
        for fam in css_family.split(',').map(|s| s.trim().trim_matches(|c| c == '"' || c == '\'').to_lowercase()) {
            candidates.push(fam.clone());
            if let Some((_, alts)) = ALIASES.iter().find(|(k, _)| *k == fam) {
                candidates.extend(alts.iter().map(|s| s.to_string()));
            }
        }
        candidates.extend(ALIASES[2].1.iter().map(|s| s.to_string())); // sans-serif as last resort
        // --- text --- FontFace entries (document.fonts) before system fonts
        if let Some((_, f)) = candidates.iter().find_map(|c| self.registered.iter().find(|(n, _)| n == c)) {
            let font = Some(f.clone());
            self.loaded.borrow_mut().insert(key, font.clone());
            return font;
        }
        // (reads files)
        let faces = laterna_base_gl::without_turn(system_faces);
        let face = candidates.iter().find_map(|c| {
            faces
                .iter()
                .filter(|f| &f.family == c)
                .min_by_key(|f| (f.italic, (f.weight as i32 - weight as i32).abs()))
        });
        let font = face.and_then(|f| laterna_base_gl::without_turn(|| LoadedFont::load(&f.path)).ok());
        self.loaded.borrow_mut().insert(key, font.clone());
        font
    }

    pub fn get(&self, css_family: &str) -> Option<Arc<LoadedFont>> {
        self.get_weight(css_family, 400)
    }

    /// Changes whenever a FontFace is added or removed (the "fontLoaded" patch event).
    pub fn version(&self) -> u64 {
        self.version
    }

    // --- text ---
    /// document.fonts.add(new FontFace(family, url)): the file (.ttf/.otf/.woff) becomes
    /// available under `family`, whatever names the font itself carries.
    pub fn register(&mut self, family: &str, path: &Path) -> Result<(), String> {
        let font = laterna_base_gl::without_turn(|| LoadedFont::load(path))?;
        let fam = family.trim().to_lowercase();
        self.registered.retain(|(n, _)| *n != fam);
        self.registered.push((fam, font));
        self.loaded.get_mut().clear();
        self.version += 1;
        Ok(())
    }

    /// document.fonts.delete(fontFace)
    pub fn unregister(&mut self, family: &str) {
        let fam = family.trim().to_lowercase();
        let n = self.registered.len();
        self.registered.retain(|(f, _)| *f != fam);
        if self.registered.len() != n {
            self.loaded.get_mut().clear();
            self.version += 1;
        }
    }
}
