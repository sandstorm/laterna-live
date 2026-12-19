use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use super::*;
use super::faces::font_files;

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
