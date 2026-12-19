//! Font lookup and glyph rasterization for the text ops (ttf-parser for names, ab_glyph for
//! outlines). Stands in for the browser's canvas 2D text: `measure` is ctx.measureText().width,
//! `fill_text` is ctx.fillText() with textAlign "left" and textBaseline "alphabetic".
//!
//! The system's fonts are looked at once per process (`system_faces`: the few tables with names and weights, not the
//! whole files), and a loaded font file is shared by all engines of the process (a patch loaded again reuses it). A font
//! installed later is found after a restart.

use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use parking_lot::Mutex;
use std::time::SystemTime;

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

const FONT_DIRS: &[&str] = &["/usr/share/fonts", "/usr/local/share/fonts", "/System/Library/Fonts", "/Library/Fonts", "C:\\Windows\\Fonts"];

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
    fn load(path: &Path) -> Result<Arc<LoadedFont>, String> {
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

/// The faces of the system's font folders, sorted by path (read at the first use, then kept).
pub fn system_faces() -> &'static [FaceEntry] {
    static FACES: OnceLock<Vec<FaceEntry>> = OnceLock::new();
    FACES.get_or_init(|| font_files().into_iter().filter_map(FaceEntry::read).collect())
}

/// The font files in the system's font folders, sorted by path.
fn font_files() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = FONT_DIRS.iter().map(PathBuf::from).collect();
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(Path::new(&home).join(".fonts"));
        dirs.push(Path::new(&home).join(".local/share/fonts"));
        dirs.push(Path::new(&home).join("Library/Fonts"));
    }
    let mut files = vec![];
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for p in rd.flatten().map(|e| e.path()) {
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["ttf", "otf", "ttc"].contains(&e.to_ascii_lowercase().as_str())) {
                files.push(p);
            }
        }
    }
    // deterministic choice between duplicates
    files.sort();
    files
}

impl FaceEntry {
    /// The (first) face of a font file, from its tables with names and weights only.
    fn read(path: PathBuf) -> Option<FaceEntry> {
        let mut f = std::fs::File::open(&path).ok()?;
        let size = f.metadata().ok()?.len();
        let mut part = |at: u64, len: u64| -> Option<Vec<u8>> {
            if at.checked_add(len)? > size {
                return None;
            }
            let mut b = vec![0; len as usize];
            f.seek(SeekFrom::Start(at)).ok()?;
            f.read_exact(&mut b).ok()?;
            Some(b)
        };
        let be32 = |b: &[u8], o: usize| u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as u64;
        let mut start = 0;
        let mut head = part(0, 16)?;
        if head.starts_with(b"ttcf") {
            start = be32(&head, 12);
            head = part(start, 12)?;
        }
        let count = u16::from_be_bytes([head[4], head[5]]) as u64;
        let dir = part(start + 12, count * 16)?;
        let mut table = |tag: &[u8; 4]| dir.chunks_exact(16).find(|r| r.starts_with(tag)).and_then(|r| part(be32(r, 8), be32(r, 12)));
        let (head, hhea, maxp) = (table(b"head")?, table(b"hhea")?, table(b"maxp")?);
        let (name, os2, post) = (table(b"name"), table(b"OS/2"), table(b"post"));
        let raw = ttf_parser::RawFaceTables { head: &head, hhea: &hhea, maxp: &maxp, name: name.as_deref(), os2: os2.as_deref(), post: post.as_deref(), ..Default::default() };
        Self::of(path, &ttf_parser::Face::from_raw_tables(raw).ok()?)
    }

    fn of(path: PathBuf, face: &ttf_parser::Face) -> Option<FaceEntry> {
        let mut family = None;
        for n in face.names() {
            if !n.is_unicode() {
                continue;
            }
            match n.name_id {
                ttf_parser::name_id::FAMILY if family.is_none() => family = n.to_string(),
                ttf_parser::name_id::TYPOGRAPHIC_FAMILY => family = n.to_string(),
                _ => {}
            }
        }
        Some(FaceEntry { family: family?.to_lowercase(), path, weight: face.weight().to_number(), italic: face.is_italic() })
    }
}

#[derive(Debug, PartialEq)]
pub struct FaceEntry {
    family: String,
    path: PathBuf,
    weight: u16,
    italic: bool,
}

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

// --- text ---
/// A font file as the browser's FontFace accepts it, as plain sfnt (TrueType/OpenType) data.
/// WOFF 1 is unpacked (zlib per table); WOFF 2 needs Brotli plus the glyf/loca transforms and
/// is not supported.
pub fn decode_font_file(b: &[u8]) -> Result<Vec<u8>, String> {
    let be32 = |o: usize| -> Result<u32, String> {
        b.get(o..o + 4).map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]])).ok_or_else(|| "truncated font file".to_string())
    };
    match b.get(0..4) {
        Some(b"wOFF") => {}
        Some(b"wOF2") => return Err("WOFF2 fonts are not supported".into()),
        Some(_) => return Ok(b.to_vec()),
        None => return Err("empty font file".into()),
    }
    let flavor = be32(4)?;
    let num = (be32(12)? >> 16) as usize;
    let mut tables = vec![];
    for i in 0..num {
        let d = 44 + i * 20;
        let (tag, off, comp, orig, sum) = (be32(d)?, be32(d + 4)? as usize, be32(d + 8)? as usize, be32(d + 12)? as usize, be32(d + 16)?);
        let src = b.get(off..off + comp).ok_or("truncated WOFF table")?;
        let data = if comp < orig {
            zune_inflate::DeflateDecoder::new(src).decode_zlib().map_err(|e| format!("WOFF table: {:?}", e))?
        } else {
            src.to_vec()
        };
        if data.len() != orig {
            return Err("WOFF table has the wrong size".into());
        }
        tables.push((tag, sum, data));
    }
    // sfnt offset table + table records, tables 4-byte aligned
    let mut sel = 0u16;
    while (2u32 << sel) <= num as u32 {
        sel += 1;
    }
    let range = (1u16 << sel) * 16;
    let mut out = Vec::new();
    out.extend(flavor.to_be_bytes());
    out.extend((num as u16).to_be_bytes());
    out.extend(range.to_be_bytes());
    out.extend(sel.to_be_bytes());
    out.extend(((num as u16) * 16 - range).to_be_bytes());
    let mut off = 12 + 16 * num;
    for (tag, sum, data) in &tables {
        out.extend(tag.to_be_bytes());
        out.extend(sum.to_be_bytes());
        out.extend((off as u32).to_be_bytes());
        out.extend((data.len() as u32).to_be_bytes());
        off += data.len().div_ceil(4) * 4;
    }
    for (_, _, data) in &tables {
        out.extend(data);
        out.resize(out.len().div_ceil(4) * 4, 0);
    }
    Ok(out)
}

/// Ink extent of `text` (union of the glyph outline boxes) as (above, below) the alphabetic
/// baseline in px: TextMetrics actualBoundingBoxAscent/Descent with textBaseline "alphabetic".
/// (0, 0) when no glyph has an outline.
pub fn ink_extent(f: &LoadedFont, font_size: f32, text: &str) -> (f32, f32) {
    let s = font_size / f.upem;
    let (mut top, mut bottom) = (f32::NEG_INFINITY, f32::INFINITY);
    for c in text.chars() {
        if let Some(o) = f.font.outline(f.font.glyph_id(c)) {
            // ab_glyph keeps the font-unit box with min.y = yMax, max.y = yMin
            top = top.max(o.bounds.min.y);
            bottom = bottom.min(o.bounds.max.y);
        }
    }
    if top == f32::NEG_INFINITY {
        return (0.0, 0.0);
    }
    (top * s, -bottom * s)
}

/// CSS font-size (em) to ab_glyph's scale (ascent - descent height).
pub fn css_px_scale(font: &FontVec, font_size: f32) -> PxScale {
    let upem = font.units_per_em().unwrap_or(1000.0);
    PxScale::from(font_size * font.height_unscaled() / upem)
}

/// ctx.measureText(text).width (ctx.letterSpacing is added after every character)
pub fn measure(font: &FontVec, font_size: f32, text: &str) -> f32 {
    measure_spaced(font, font_size, text, 0.0)
}

pub fn measure_spaced(font: &FontVec, font_size: f32, text: &str, letter_spacing: f32) -> f32 {
    let sf = font.as_scaled(css_px_scale(font, font_size));
    text.chars().map(|c| sf.h_advance(font.glyph_id(c)) + letter_spacing).sum()
}

/// ctx.fillText(text, x, y) onto a single-channel coverage buffer, y being the alphabetic baseline.
pub fn fill_text(font: &FontVec, font_size: f32, text: &str, x: f32, y: f32, buf: &mut [f32], w: usize, h: usize) {
    fill_text_spaced(font, font_size, text, 0.0, x, y, buf, w, h)
}

#[allow(clippy::too_many_arguments)]
pub fn fill_text_spaced(font: &FontVec, font_size: f32, text: &str, letter_spacing: f32, x: f32, y: f32, buf: &mut [f32], w: usize, h: usize) {
    let scale = css_px_scale(font, font_size);
    let sf = font.as_scaled(scale);
    let mut pen = x;
    for c in text.chars() {
        let id = font.glyph_id(c);
        // Chrome on Linux renders canvas text without subpixel positioning: origins snap to pixels
        let glyph = id.with_scale_and_position(scale, ab_glyph::point(pen.round(), y.round()));
        pen += sf.h_advance(id) + letter_spacing;
        if let Some(og) = font.outline_glyph(glyph) {
            let b = og.px_bounds();
            og.draw(|gx, gy, cov| {
                let (px, py) = (b.min.x as i64 + gx as i64, b.min.y as i64 + gy as i64);
                if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                    let i = py as usize * w + px as usize;
                    buf[i] = (buf[i] + cov).min(1.0);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- text ---
    #[test]
    fn woff_decodes_to_a_parsable_sfnt() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../conformance/cases/assets/OpenSans-Regular.woff");
        let sfnt = decode_font_file(&std::fs::read(&p).unwrap()).unwrap();
        let face = ttf_parser::Face::parse(&sfnt, 0).unwrap();
        let names: Vec<String> = face.names().into_iter().filter(|n| n.is_unicode()).filter_map(|n| n.to_string().map(|s| format!("{}: {}", n.name_id, s))).collect();
        println!("{}", names.join("\n"));
        assert!(names.iter().any(|n| n.contains("Open Sans")));
        assert!(face.glyph_index('A').is_some());
        assert!(decode_font_file(b"wOF2....").is_err());

        let mut db = FontDb::default();
        db.register("My Font", &p).unwrap();
        assert_eq!(db.version(), 1);
        let f = db.get("\"My Font\"").unwrap();
        assert!(measure(&f, 100.0, "cables") > 100.0);
        db.unregister("my font");
        assert_eq!(db.version(), 2);

        // another engine gets the same font, not a copy
        let mut other = FontDb::default();
        other.register("Theirs", &p).unwrap();
        assert!(Arc::ptr_eq(&other.get("Theirs").unwrap(), &f));
    }

    /// A face read from its tables is the one read from the whole file: on a few of the system's fonts of each kind.
    #[test]
    fn faces_from_their_tables() {
        let mut seen = HashMap::new();
        for e in system_faces() {
            let kind = (e.path.extension().map(|x| x.to_ascii_lowercase()), e.italic, e.weight);
            let n = seen.entry(kind).or_insert(0);
            *n += 1;
            if *n <= 3 && std::fs::metadata(&e.path).is_ok_and(|m| m.len() < 5_000_000) {
                let data = std::fs::read(&e.path).unwrap();
                assert_eq!(FaceEntry::of(e.path.clone(), &ttf_parser::Face::parse(&data, 0).unwrap()).as_ref(), Some(e));
            }
        }
        // two engines share a system font
        let (a, b) = (FontDb::default().get("sans-serif"), FontDb::default().get("sans-serif"));
        if let (Some(a), Some(b)) = (a, b) {
            assert!(Arc::ptr_eq(&a, &b));
        }
    }

    /// All of them against the whole files, with the time both take.
    #[test]
    #[ignore]
    fn all_system_faces() {
        let t = std::time::Instant::now();
        let faces = system_faces();
        println!("{} faces from their tables: {:?}", faces.len(), t.elapsed());
        let t = std::time::Instant::now();
        let whole: Vec<FaceEntry> = font_files().into_iter().filter_map(|p| {
            let data = std::fs::read(&p).unwrap();
            FaceEntry::of(p, &ttf_parser::Face::parse(&data, 0).ok()?)
        }).collect();
        assert_eq!(faces, whole);
        println!("from the whole files: {:?}", t.elapsed());
    }
}
