//! What the page shows of the files in the show's folder: the images an image control can choose (those in the
//! scene's folder, and those in the show's `images/` folder: "show:images/x.png", where the page's uploads go), and
//! the scenes' thumbnails (`<id>/screenshot.*`). The pages and the controller ask many times a second, so what was
//! found is kept for half a second (and forgotten at a rescan).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_core::catalog::Catalog;
use parking_lot::Mutex;

/// The show's shared images (uploads from the page land here), and how a value names a file in the show's folder.
pub const IMAGES: &str = "images";
pub const SHOW_FILE: &str = "show:";
const IMAGE_EXTS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// How old an answer about a file may be.
const LOOK: Duration = Duration::from_millis(500);

/// What was found in the file system, by key, looked at again after LOOK.
pub struct Cached<T>(Mutex<HashMap<String, (Instant, T)>>);

impl<T> Default for Cached<T> {
    fn default() -> Self {
        Cached(Default::default())
    }
}

impl<T: Clone> Cached<T> {
    pub fn get(&self, key: &str, look: impl FnOnce() -> T) -> T {
        if let Some((_, v)) = self.0.lock().get(key).filter(|(t, _)| t.elapsed() < LOOK) {
            return v.clone();
        }
        // (not under the lock: a slow disk holds up this caller only)
        let v = look();
        self.0.lock().insert(key.to_string(), (Instant::now(), v.clone()));
        v
    }
    pub fn forget(&self) {
        self.0.lock().clear();
    }
}

/// The image files in `dir` (not the scenes' screenshots), sorted.
fn image_files(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|d| d.ok())
                .filter(|d| d.path().is_file())
                .filter_map(|d| d.file_name().into_string().ok())
                .filter(|n| !n.starts_with('.') && !n.starts_with("screenshot."))
                .filter(|n| n.rsplit_once('.').is_some_and(|(_, x)| IMAGE_EXTS.contains(&x.to_lowercase().as_str())))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

pub struct ImageLibrary {
    catalog: Arc<Catalog>,
    /// the catalog's generation the caches are of
    seen: AtomicU64,
    screenshots: Cached<Option<(&'static str, u64)>>,
    choices: Cached<Vec<String>>,
}

impl ImageLibrary {
    pub fn new(catalog: Arc<Catalog>) -> ImageLibrary {
        ImageLibrary { seen: AtomicU64::new(catalog.generation()), catalog, screenshots: Default::default(), choices: Default::default() }
    }

    /// After a rescan: everything looked at again.
    fn fresh(&self) {
        let g = self.catalog.generation();
        if self.seen.swap(g, Ordering::Relaxed) != g {
            self.screenshots.forget();
            self.choices.forget();
        }
    }

    /// The images to choose from for the scene `id`: those in its folder (names as a patch has them), then those in
    /// the show's images/ folder ("show:images/<name>").
    pub fn image_choices(&self, id: &str) -> Vec<String> {
        self.fresh();
        self.choices.get(id, || {
            let mut out = vec![];
            if let Some(dir) = self.catalog.find(id).and_then(|e| e.file.parent().map(Path::to_path_buf)) {
                out.extend(image_files(&dir));
            }
            out.extend(image_files(&self.catalog.root().join(IMAGES)).into_iter().map(|n| format!("{}{}/{}", SHOW_FILE, IMAGES, n)));
            out
        })
    }

    /// The file of an image choice of `id` (for the page's thumbnails): only names `image_choices` lists.
    pub fn image_file(&self, id: &str, choice: &str) -> Option<PathBuf> {
        if !self.image_choices(id).iter().any(|c| c == choice) {
            return None;
        }
        Some(match choice.strip_prefix(SHOW_FILE) {
            Some(rest) => self.catalog.root().join(rest),
            None => self.catalog.find(id)?.file.parent()?.join(choice),
        })
    }

    /// Stores an uploaded image in the show's images/ folder (the name made safe; an existing name gets a number);
    /// returns its value ("show:images/<name>").
    pub fn add_image(&self, name: &str, bytes: &[u8]) -> Result<String, String> {
        let clean: String = name.rsplit(['/', '\\']).next().unwrap_or("").chars().map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '-' }).collect();
        let clean = clean.trim_start_matches('.');
        let (stem, ext) = clean.rsplit_once('.').unwrap_or((clean, ""));
        let ext = ext.to_lowercase();
        if !IMAGE_EXTS.contains(&ext.as_str()) || stem.is_empty() {
            return Err(format!("{}: not a PNG, JPEG or WebP file", name));
        }
        laterna_base_media::image::decode(bytes).map_err(|e| format!("{}: {}", name, e))?;
        let dir = self.catalog.root().join(IMAGES);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
        let mut file = format!("{}.{}", stem, ext);
        let mut k = 2;
        while dir.join(&file).exists() {
            if std::fs::read(dir.join(&file)).map(|b| b == bytes).unwrap_or(false) {
                break;
            }
            file = format!("{}-{}.{}", stem, k, ext);
            k += 1;
        }
        std::fs::write(dir.join(&file), bytes).map_err(|e| format!("{}: {}", file, e))?;
        self.choices.forget();
        Ok(format!("{}{}/{}", SHOW_FILE, IMAGES, file))
    }

    /// The scene's thumbnail in `root`, <id>/screenshot.*: its extension and save time (s).
    pub fn screenshot(&self, root: &Path, id: &str) -> Option<(&'static str, u64)> {
        self.fresh();
        self.screenshots.get(id, || {
            ["png", "jpg", "webp"].into_iter().find_map(|x| {
                let f = root.join(id).join(format!("screenshot.{}", x));
                let t = f.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
                Some((x, t))
            })
        })
    }
}

/// A value as the content takes it: an image of the show's folder ("show:images/x.png") as its full path.
pub fn for_content(root: &Path, v: serde_json::Value) -> serde_json::Value {
    match v.as_str().and_then(|s| s.strip_prefix(SHOW_FILE)) {
        Some(rest) => serde_json::Value::String(root.join(rest).to_string_lossy().into_owned()),
        None => v,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::show_config::Group;
    use serde_json::json;

    /// Image controls: the scene folder's images and the show's images/, uploads into images/ (safe names, no
    /// overwriting, only images), thumbnails only for listed choices, "show:" values as full paths for the content.
    #[test]
    fn images_to_choose_and_upload() {
        let root = std::env::temp_dir().join(format!("cn-images-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("g/logo")).unwrap();
        std::fs::write(root.join("g/logo/patch.json"), "{}").unwrap();
        // three different PNGs: the NeosCon show's logos
        let logos = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shows/neoscon");
        let png = |k: u32| std::fs::read(logos.join(["26-key-logo-neoscon/neoscon.png", "27-key-logo-sandstorm/sandstorm.png", "28-key-logo-passcreator/passcreator.png"][k as usize - 1])).unwrap();
        std::fs::write(root.join("g/logo/a.png"), png(1)).unwrap();
        std::fs::write(root.join("g/logo/screenshot.png"), png(1)).unwrap();
        std::fs::write(root.join("g/logo/notes.txt"), "x").unwrap();
        let groups = vec![Group { name: "g".into(), folder: root.join("g"), restart: None }];
        let scenes = vec![laterna_core::catalog::Scene { id: "g/logo".into(), name: "logo".into(), group: 0, file: root.join("g/logo/patch.json") }];
        let lib = ImageLibrary::new(Arc::new(Catalog::fixed(root.clone(), groups, scenes)));
        assert_eq!(lib.image_choices("g/logo"), ["a.png"]);
        assert_eq!(lib.add_image("../My Logo.PNG", &png(2)), Ok("show:images/My-Logo.png".to_string()));
        assert_eq!(lib.add_image("My Logo.png", &png(2)), Ok("show:images/My-Logo.png".to_string()), "the same file again: the same name");
        assert_eq!(lib.add_image("My Logo.png", &png(3)), Ok("show:images/My-Logo-2.png".to_string()), "another file: a new name");
        assert!(lib.add_image("x.txt", b"hello").is_err());
        assert!(lib.add_image("x.png", b"not a png").is_err());
        assert_eq!(lib.image_choices("g/logo"), ["a.png", "show:images/My-Logo-2.png", "show:images/My-Logo.png"]);
        assert_eq!(lib.image_file("g/logo", "a.png"), Some(root.join("g/logo/a.png")));
        assert_eq!(lib.image_file("g/logo", "show:images/My-Logo.png"), Some(root.join("images/My-Logo.png")));
        assert_eq!(lib.image_file("g/logo", "../../etc/passwd"), None);
        assert_eq!(lib.image_file("g/logo", "notes.txt"), None);
        assert_eq!(lib.screenshot(&root, "g/logo").map(|s| s.0), Some("png"));
        assert_eq!(for_content(&root, json!("show:images/My-Logo.png")), json!(root.join("images/My-Logo.png").to_string_lossy()));
        assert_eq!(for_content(&root, json!("a.png")), json!("a.png"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
