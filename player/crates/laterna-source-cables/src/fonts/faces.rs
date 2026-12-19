//! The system's font faces: family, weight and style read from a few tables of each file, once per process.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const FONT_DIRS: &[&str] = &["/usr/share/fonts", "/usr/local/share/fonts", "/System/Library/Fonts", "/Library/Fonts", "C:\\Windows\\Fonts"];

/// The faces of the system's font folders, sorted by path (read at the first use, then kept).
pub fn system_faces() -> &'static [FaceEntry] {
    static FACES: OnceLock<Vec<FaceEntry>> = OnceLock::new();
    FACES.get_or_init(|| font_files().into_iter().filter_map(FaceEntry::read).collect())
}

/// The font files in the system's font folders, sorted by path.
pub(super) fn font_files() -> Vec<PathBuf> {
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

    pub(super) fn of(path: PathBuf, face: &ttf_parser::Face) -> Option<FaceEntry> {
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
    pub(super) family: String,
    pub(super) path: PathBuf,
    pub(super) weight: u16,
    pub(super) italic: bool,
}
