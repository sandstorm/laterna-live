//! The show's scenes: one pool of patches in groups (a group is a folder of the show, its subfolders holding a
//! `patch.json`, a Shadertoy `image.glsl` or an ISF `*.fs`: source_thread::content_file), shared by every ME, and the operator page's layout of them.
//!
//! An entry's id is its folder relative to the show root ("video/03-lt-bar"; with `--folder` just the name).
//! Every patch can go on every row of every ME (PVW, PGM, KEY 1..n). The layout (`<root>/layout.json`, version 3,
//! written by the web page) holds, by id: the column order, restart on take, the frame rate cap, and which buttons
//! are visible: `"vis": {"<ME>" | "*": {"pvw" | "pgm" | "dskN": {id: bool}}}` (an ME's own setting, else "*", else
//! by name: `key-…` / `lt-…` patches on the key rows, the others on PVW / PGM).
//!
//! Earlier layouts are converted when read: version 2's background / key roles ("scenes" / "keys") (where they differ from the name) become
//! "*" visibility, its stars the visibility of that ME's rows; the per-folder layout.json files before that are
//! merged first.
//!
//! Restart on take: the patch waits at its first frame until it goes on air (a lower third animates in), and is
//! loaded again once it is off air. Set per patch; else its group's `restart`; else on for `key-…` / `lt-…`
//! patches, and for the others when the switcher runs with `--restart-at-take`.
//!
//! A patch can be capped ("cap": {id: {"fps": 2, "blend": true}}): it renders at most that often, crossfading (the
//! default) or holding in between (source_thread.rs). The page shows each patch's cost (CPU ms per frame, frames a second) as
//! the sources report it (`cost`).
//!
//! Controls (the page's SEL strip): a patch's params (its ISF inputs, its cables variables) take values the page
//! sets; they are kept in the layout (`"params": {id: {name: value}}`) and reach every running copy of the patch at
//! once and every new one from its first frame. 14 preset slots per patch (`"presets": {id: {"1".."14": {name:
//! value}}}`) store and recall all values; reset goes back to the defaults; randomize picks floats, colours and points
//! within their ranges. Values are saved half a second after the last change (`save_if_due`). An image control
//! chooses among the image files in the patch's folder and in the show's `images/` folder ("show:images/x.png",
//! where the page's uploads go; `image_choices`, `add_image`).
//!
//! Sources are shared: an ME asking for a patch that another ME of the same size already runs gets that one
//! (`source`), so it renders once per show tick. A saved patch file is a new source (the key holds its save time).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock, Weak};
use std::time::SystemTime;

use serde_json::{json, Map, Value};

use super::beat::{Follow, Beat, Ends};
use super::source_thread::AUDIO;
use super::me::Log;
use super::source_thread::{FrameRateCap, Kind, RenderScale, SourceThread};
use laterna_content::{Param, ParamKind};
use laterna_algo_frametime::Cost;
use laterna_base_gl::ShareGroup;

pub const LAYOUT: &str = "layout.json";

/// The patches an ME has on program and preview (ids; None: black).
pub type LastOn = (Option<String>, Option<String>);

/// Preset slots per patch.
pub const PRESETS: usize = 14;

/// The show's shared images (uploads from the page land here), and how a value names a file in the show's folder.
pub const IMAGES: &str = "images";
const SHOW_FILE: &str = "show:";
const IMAGE_EXTS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// The image files in `dir` (not the patches' screenshots), sorted.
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

#[derive(Clone, Debug)]
pub struct Group {
    pub name: String,
    pub folder: PathBuf,
    /// restart on take for its patches (None: by role)
    pub restart: Option<bool>,
}

/// A scene: an entry of the show, what the operator cues (a cables patch, an ISF shader or Shadertoy code; its
/// content renders it).
#[derive(Clone, Debug)]
pub struct Scene {
    /// the patch folder relative to the show root, '/'-separated
    pub id: String,
    /// the patch folder's name
    pub name: String,
    pub group: usize,
    /// the file it shows (patch.json, image.glsl or *.fs)
    pub file: PathBuf,
}

/// The group folders' patches: the groups in order, each sorted by name.
pub fn scan(root: &Path, groups: &[Group]) -> Result<Vec<Scene>, String> {
    let mut out = vec![];
    for (g, group) in groups.iter().enumerate() {
        let dir = std::fs::read_dir(&group.folder).map_err(|e| format!("{}: {}", group.folder.display(), e))?;
        let mut v: Vec<Scene> = dir
            .flatten()
            .map(|d| d.path())
            .filter_map(|p| {
                let file = super::source_thread::content_file(&p)?;
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                Some(Scene { id: rel_id(root, &p), name, group: g, file })
            })
            .collect();
        v.sort_by_key(|a| a.name.to_lowercase());
        out.extend(v);
    }
    Ok(out)
}

fn rel_id(root: &Path, p: &Path) -> String {
    let rel = p.strip_prefix(root).unwrap_or(p);
    rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

/// `key-…` and `lt-…` (after an optional number): shown on the key rows and restarting on take by default.
pub fn key_by_name(name: &str) -> bool {
    let n = name.trim_start_matches(|c: char| c.is_ascii_digit());
    let n = if n.len() < name.len() { n.strip_prefix('-').unwrap_or(n) } else { n };
    let n = n.to_ascii_lowercase();
    n.starts_with("key-") || n.starts_with("lt-")
}

/// A running source is shared by the patch file, its save time, the output size and the render scale.
type SourceKey = (PathBuf, Option<SystemTime>, (i32, i32), RenderScale);

/// What was found in the file system, by key, looked at again after LOOK: the pages and the controller ask for it many
/// times a second.
struct Cached<T>(Mutex<HashMap<String, (std::time::Instant, T)>>);

/// How old an answer about a file may be.
const LOOK: std::time::Duration = std::time::Duration::from_millis(500);

impl<T> Default for Cached<T> {
    fn default() -> Self {
        Cached(Default::default())
    }
}

impl<T: Clone> Cached<T> {
    fn get(&self, key: &str, look: impl FnOnce() -> T) -> T {
        if let Some((_, v)) = self.0.lock().unwrap().get(key).filter(|(t, _)| t.elapsed() < LOOK) {
            return v.clone();
        }
        // (not under the lock: a slow disk holds up this caller only)
        let v = look();
        self.0.lock().unwrap().insert(key.to_string(), (std::time::Instant::now(), v.clone()));
        v
    }
    fn forget(&self) {
        self.0.lock().unwrap().clear();
    }
}

pub struct Pool {
    pub root: PathBuf,
    pub groups: Vec<Group>,
    entries: RwLock<Arc<Vec<Scene>>>,
    /// per id: the last load error or unsupported ops
    notes: Mutex<HashMap<String, String>>,
    layout: Mutex<Value>,
    /// held while layout.json is written: one writer at a time, each writes the layout as it is by then. Not the
    /// layout's own lock, which the MEs take every frame
    writing: Mutex<()>,
    /// the layout's caps, by id
    caps: RwLock<HashMap<String, FrameRateCap>>,
    /// the layout's render scales, by id
    scales: RwLock<HashMap<String, RenderScale>>,
    /// per id: the last second's cost while it ran
    /// per patch: its last second's cost and when it was measured
    costs: Mutex<HashMap<String, (Cost, std::time::Instant)>>,
    /// --restart-at-take: backgrounds restart on take too
    restart_scenes: bool,
    sources: Mutex<HashMap<SourceKey, Weak<SourceThread>>>,
    /// every source made (shared or held), by id: control values reach them all
    all: Mutex<Vec<(String, Weak<SourceThread>)>>,
    /// per id: the controls its content offers (with the file's save time they were read for)
    defs: Mutex<HashMap<String, (Option<SystemTime>, Vec<Param>)>>,
    /// control values changed and not yet saved (since)
    dirty: Mutex<Option<std::time::Instant>>,
    rng: Mutex<u64>,
    /// per id and control: the colour as its fader set it
    hues: Mutex<HashMap<(String, String), super::hue::Set>>,
    /// shader folders as last looked at (changed_shaders), and when
    stamps: Mutex<(HashMap<String, Option<SystemTime>>, Option<std::time::Instant>)>,
    /// the SEL patch: whose controls the page's strip and the controller's faders show (one for all MEs)
    sel: Mutex<Option<String>>,
    /// the layer shown, per ME
    layer: Mutex<HashMap<String, usize>>,
    /// the show's beat and sound (beat.rs), which values can follow (`"follows"`)
    pub beat: Arc<Beat>,
    /// a measuring run (measure.rs): what was on air last is neither used nor changed
    pub measuring: std::sync::atomic::AtomicBool,
    /// by id: the patch file's save time, the thumbnail (extension, save time in s), the image choices
    saved: Cached<Option<SystemTime>>,
    screenshots: Cached<Option<(&'static str, u64)>>,
    choices: Cached<Vec<String>>,
}

impl Pool {
    /// `legacy`: (ME name, its folder) of shows from before the pool, whose layout.json files are merged.
    pub fn new(root: PathBuf, groups: Vec<Group>, restart_scenes: bool, legacy: &[(String, PathBuf)]) -> Result<Pool, String> {
        let entries = scan(&root, &groups)?;
        if entries.is_empty() {
            let folders: Vec<String> = groups.iter().map(|g| g.folder.display().to_string()).collect();
            return Err(format!("{}: no subfolders with a patch.json, image.glsl or *.fs", folders.join(", ")));
        }
        let layout = upgrade(load_layout(&root, legacy), &entries);
        let caps = RwLock::new(caps_of(&layout));
        let scales = RwLock::new(scales_of(&layout));
        let beat = Arc::new(Beat::new(super::beat::Settings::default().with(&layout["beat"])));
        let sel = layout["sel"].as_str().filter(|id| entries.iter().any(|e| e.id == *id)).map(String::from);
        Ok(Pool {
            caps,
            scales,
            costs: Default::default(),
            root,
            groups,
            entries: RwLock::new(Arc::new(entries)),
            notes: Default::default(),
            layout: Mutex::new(layout),
            writing: Default::default(),
            restart_scenes,
            sources: Default::default(),
            all: Default::default(),
            defs: Default::default(),
            dirty: Default::default(),
            hues: Default::default(),
            stamps: Default::default(),
            sel: Mutex::new(sel),
            layer: Default::default(),
            beat,
            measuring: Default::default(),
            saved: Default::default(),
            screenshots: Default::default(),
            choices: Default::default(),
            rng: Mutex::new(SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1),
        })
    }

    pub fn entries(&self) -> Arc<Vec<Scene>> {
        self.entries.read().unwrap().clone()
    }

    /// Reads the folders again (new or removed patches); the number of patches.
    pub fn rescan(&self) -> Result<usize, String> {
        let v = scan(&self.root, &self.groups)?;
        let n = v.len();
        *self.entries.write().unwrap() = Arc::new(v);
        self.saved.forget();
        self.screenshots.forget();
        self.choices.forget();
        Ok(n)
    }

    pub fn note(&self, id: &str) -> Option<String> {
        self.notes.lock().unwrap().get(id).cloned()
    }
    pub fn set_note(&self, id: &str, note: Option<String>) {
        let mut n = self.notes.lock().unwrap();
        match note {
            Some(s) => n.insert(id.to_string(), s),
            None => n.remove(id),
        };
    }

    pub fn layout(&self) -> Value {
        self.layout.lock().unwrap().clone()
    }

    /// A layout from the page (cleaned), in effect at once and saved (an error: in effect, but not saved). The control values and presets stay as
    /// they are (the page changes them one by one: set_param, preset, …).
    pub fn set_layout(&self, v: &Value) -> Result<(), String> {
        let mut l = clean_layout(v).ok_or("layout {order, restart, cap, vis} needed")?;
        let mut cur = self.layout.lock().unwrap();
        l["params"] = cur["params"].clone();
        l["presets"] = cur["presets"].clone();
        for k in ["brightness", "on", "sel", "anims", "animsOff", "presetAnims", "beat"] {
            l[k] = cur[k].clone();
        }
        *self.caps.write().unwrap() = caps_of(&l);
        *self.scales.write().unwrap() = scales_of(&l);
        *cur = l;
        drop(cur);
        self.save()
    }

    /// Writes layout.json, without holding the layout's lock during the write.
    fn save(&self) -> Result<(), String> {
        let _one = self.writing.lock().unwrap();
        let l = self.layout();
        write_layout(&self.root, &l)
    }

    /// The layer (layers.rs) an ME shows, on the control page and the controller alike.
    pub fn layer(&self, me: &str) -> usize {
        self.layer.lock().unwrap().get(me).copied().unwrap_or(0)
    }
    pub fn set_layer(&self, me: &str, n: usize) {
        self.layer.lock().unwrap().insert(me.to_string(), n.min(super::layers::LAYERS - 1));
    }

    /// The SEL patch (the page's and the controller's).
    pub fn sel(&self) -> Option<String> {
        self.sel.lock().unwrap().clone()
    }
    pub fn set_sel(&self, id: Option<String>) {
        let mut sel = self.sel.lock().unwrap();
        if *sel == id {
            return;
        }
        *sel = id.clone();
        drop(sel);
        self.layout.lock().unwrap()["sel"] = json!(id);
        self.touched();
    }

    /// What an ME had on program and preview when the show last ran (None: nothing known).
    pub fn last_on(&self, me: &str) -> Option<LastOn> {
        if self.measuring.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        let l = self.layout.lock().unwrap();
        let o = l["on"][me].as_object()?;
        let id = |k: &str| o.get(k).and_then(|v| v.as_str()).map(String::from);
        Some((id("pgm"), id("pvw")))
    }

    /// Keeps what an ME has on program and preview, for the next start (saved with the control values).
    pub fn set_last_on(&self, me: &str, (pgm, pvw): LastOn) {
        if self.measuring.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let new = json!({"pgm": pgm, "pvw": pvw});
        let mut l = self.layout.lock().unwrap();
        if l["on"][me] == new {
            return;
        }
        if !l["on"].is_object() {
            l["on"] = json!({});
        }
        l["on"][me] = new;
        drop(l);
        self.touched();
    }

    /// These MEs (old name, new name) keep their layers, buttons, brightness and what was on them.
    pub fn rename_mes(&self, renamed: &[(String, String)]) {
        let mut l = self.layout.lock().unwrap();
        for k in ["layers", "vis", "brightness", "on"] {
            let Some(o) = l[k].as_object_mut() else { continue };
            let moved: Vec<(String, Value)> = renamed.iter().filter_map(|(old, new)| Some((new.clone(), o.remove(old)?))).collect();
            o.extend(moved);
        }
        drop(l);
        self.touched();
    }

    /// --no-restore: starts with black programs and nothing selected, as if the show never ran.
    pub fn forget_last(&self) {
        self.layout.lock().unwrap()["on"] = json!({});
        self.set_sel(None);
    }

    /// Saves what is not saved yet (quitting).
    pub fn save_now(&self) {
        if self.dirty.lock().unwrap().take().is_some() {
            if let Err(e) = self.save() {
                eprintln!("{}", e);
            }
        }
    }

    /// An ME's brightness 0..1 as last set (1 if never).
    pub fn brightness(&self, me: &str) -> f64 {
        self.layout.lock().unwrap()["brightness"][me].as_f64().unwrap_or(1.0).clamp(0.0, 1.0)
    }

    /// Keeps an ME's brightness (saved with the control values).
    pub fn set_brightness(&self, me: &str, v: f64) {
        let mut l = self.layout.lock().unwrap();
        if !l["brightness"].is_object() {
            l["brightness"] = json!({});
        }
        l["brightness"][me] = json!((v.clamp(0.0, 1.0) * 1000.0).round() / 1000.0);
        drop(l);
        self.touched();
    }

    /// Saves the layout when control values changed at least half a second ago.
    pub fn save_if_due(&self) {
        let mut d = self.dirty.lock().unwrap();
        if d.is_some_and(|t| t.elapsed().as_secs_f32() >= 0.5) {
            *d = None;
            drop(d);
            if let Err(e) = self.save() {
                eprintln!("{}", e);
            }
        }
    }

    /// A value as the content takes it: an image of the show's folder ("show:images/x.png") as its full path.
    fn for_content(&self, v: Value) -> Value {
        match v.as_str().and_then(|s| s.strip_prefix(SHOW_FILE)) {
            Some(rest) => Value::String(self.root.join(rest).to_string_lossy().into_owned()),
            None => v,
        }
    }

    /// The images to choose from for the patch `id`: those in its folder (names as a patch has them), then those in
    /// the show's images/ folder ("show:images/<name>").
    pub fn image_choices(&self, id: &str) -> Vec<String> {
        self.choices.get(id, || self.find_images(id))
    }

    fn find_images(&self, id: &str) -> Vec<String> {
        let mut out = vec![];
        if let Some(dir) = self.entries().iter().find(|e| e.id == id).and_then(|e| e.file.parent().map(Path::to_path_buf)) {
            out.extend(image_files(&dir));
        }
        out.extend(image_files(&self.root.join(IMAGES)).into_iter().map(|n| format!("{}{}/{}", SHOW_FILE, IMAGES, n)));
        out
    }

    /// The file of an image choice of `id` (for the page's thumbnails): only names `image_choices` lists.
    pub fn image_file(&self, id: &str, choice: &str) -> Option<PathBuf> {
        if !self.image_choices(id).iter().any(|c| c == choice) {
            return None;
        }
        Some(match choice.strip_prefix(SHOW_FILE) {
            Some(rest) => self.root.join(rest),
            None => self.entries().iter().find(|e| e.id == id)?.file.parent()?.join(choice),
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
        let dir = self.root.join(IMAGES);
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

    /// The patch's thumbnail in `root`, <id>/screenshot.*: its extension and save time (s).
    pub fn screenshot(&self, root: &Path, id: &str) -> Option<(&'static str, u64)> {
        self.screenshots.get(id, || {
            ["png", "jpg", "webp"].into_iter().find_map(|x| {
                let f = root.join(id).join(format!("screenshot.{}", x));
                let t = f.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
                Some((x, t))
            })
        })
    }

    fn touched(&self) {
        *self.dirty.lock().unwrap() = Some(std::time::Instant::now());
    }

    /// The controls of the patch `id`: what its running content offers, an ISF file's inputs, else none known yet
    /// (a cables patch's variables show once it ran).
    /// Its controls: first, for every patch, how strongly the sound moves it.
    pub fn param_defs(&self, id: &str) -> Vec<Param> {
        let audio = Param { name: AUDIO.into(), label: "audio".into(), kind: ParamKind::Float { min: Some(0.0), max: Some(2.0) }, default: json!(1.0) };
        std::iter::once(audio).chain(self.own_params(id)).collect()
    }

    /// The patch's own controls (empty while they are not known).
    pub fn own_params(&self, id: &str) -> Vec<Param> {
        let Some(e) = self.entries().iter().find(|e| e.id == id).cloned() else { return vec![] };
        let mtime = self.saved.get(id, || super::source_thread::stamp(&e.file));
        if let Some((t, d)) = self.defs.lock().unwrap().get(id) {
            if *t == mtime {
                return d.clone();
            }
        }
        // a copy that has loaded knows (none is an answer too)
        let running = self.running(id).into_iter().find(|s| s.status() == super::source_thread::Status::Ready).map(|s| s.params());
        let d = match running {
            Some(p) => p,
            None if Kind::of(&e.file) == Kind::Isf => laterna_content_isf::file_params(&e.file).unwrap_or_default(),
            None => return vec![],
        };
        self.defs.lock().unwrap().insert(id.to_string(), (mtime, d.clone()));
        d
    }

    /// Whether the controls of `id` are known (an ISF file's, or its content loaded once): none known means none.
    pub fn params_known(&self, id: &str) -> bool {
        self.defs.lock().unwrap().contains_key(id)
    }

    fn running(&self, id: &str) -> Vec<Arc<SourceThread>> {
        let mut all = self.all.lock().unwrap();
        all.retain(|(_, w)| w.strong_count() > 0);
        all.iter().filter(|(i, _)| i == id).filter_map(|(_, w)| w.upgrade()).collect()
    }

    /// The values set for the patch `id` ({name: value}; the rest are at their defaults).
    pub fn values(&self, id: &str) -> Map<String, Value> {
        self.layout.lock().unwrap()["params"][id].as_object().cloned().unwrap_or_default()
    }

    /// Which preset slots of `id` hold something.
    pub fn presets(&self, id: &str) -> [bool; PRESETS] {
        let l = self.layout.lock().unwrap();
        std::array::from_fn(|k| l["presets"][id][(k + 1).to_string()].is_object())
    }

    /// What the values of `id` follow: {name: `Follow`'s JSON} (the others are fixed).
    pub fn follows(&self, id: &str) -> Map<String, Value> {
        self.layout.lock().unwrap()["anims"][id].as_object().cloned().unwrap_or_default()
    }

    /// The same for a source; only of controls that are numbers or colours, with ends of their kind.
    fn follows_of(&self, id: &str) -> super::source_thread::Follows {
        let defs = self.param_defs(id);
        let fits = |n: &str, a: &Follow| defs.iter().find(|p| p.name == n).is_none_or(|p| matches!((&p.kind, a.ends), (ParamKind::Float { .. }, Ends::Numbers(..)) | (ParamKind::Color, Ends::Colors(..))));
        Arc::new(self.follows(id).iter().filter_map(|(n, v)| Some((n.clone(), Follow::parse(v)?))).filter(|(n, a)| fits(n, a)).collect())
    }

    /// The animated values of `id` as they are now.
    pub fn follow_values(&self, id: &str) -> Map<String, Value> {
        let now = self.beat.now(self.beat.time());
        let level = self.values(id).get(AUDIO).and_then(|v| v.as_f64()).unwrap_or(1.0);
        self.follows_of(id).iter().map(|(n, a)| (n.clone(), a.value(n, &now, level))).collect()
    }

    fn set_follows(&self, id: &str, follows: Map<String, Value>) {
        let mut l = self.layout.lock().unwrap();
        if !l["anims"].is_object() {
            l["anims"] = json!({});
        }
        let m = l["anims"].as_object_mut().unwrap();
        if follows.is_empty() {
            m.remove(id);
        } else {
            m.insert(id.to_string(), Value::Object(follows));
        }
        drop(l);
        self.touched();
        let a = self.follows_of(id);
        for s in self.running(id) {
            s.set_follows(&self.beat, a.clone());
        }
    }

    /// The value `name` follows this from now on (null: fixed again, at what it was set to).
    pub fn set_follow(&self, id: &str, name: &str, v: &Value) -> Result<(), String> {
        let mut all = self.follows(id);
        if !v.is_null() {
            Follow::parse(v).ok_or("anim {mode: beat | audio, curve, beats | band, each, soft, from, to}")?;
        }
        // what it followed is kept, one per mode, for `next_anim`
        if let Some(old) = all.remove(name).filter(|old| old["mode"] != v["mode"]) {
            let mut kept = self.kept_follows(id, name);
            kept.insert(old["mode"].as_str().unwrap_or_default().to_string(), old);
            let mut l = self.layout.lock().unwrap();
            if !l["animsOff"].is_object() {
                l["animsOff"] = json!({});
            }
            if !l["animsOff"][id].is_object() {
                l["animsOff"][id] = json!({});
            }
            l["animsOff"][id][name] = Value::Object(kept);
        }
        if !v.is_null() {
            all.insert(name.to_string(), v.clone());
        }
        self.set_follows(id, all);
        if v.is_null() {
            let fixed = self.values(id).get(name).cloned().or_else(|| self.param_defs(id).iter().find(|p| p.name == name).map(|p| p.default.clone()));
            if let Some(v) = fixed {
                for s in self.running(id) {
                    s.set_param(name, self.for_content(v.clone()));
                }
            }
        }
        Ok(())
    }

    /// What `name` followed last, per mode ({"beat": …, "audio": …}).
    fn kept_follows(&self, id: &str, name: &str) -> Map<String, Value> {
        let l = self.layout.lock().unwrap();
        let kept = &l["animsOff"][id][name];
        // (layouts from before: the last one only)
        match kept["mode"].as_str() {
            Some(m) => Map::from_iter([(m.to_string(), kept.clone())]),
            None => kept.as_object().cloned().unwrap_or_default(),
        }
    }

    /// The button over a fader: fixed, then with the beat, then with the sound, then fixed again. Beat and sound as they
    /// were last for this value, else: a number goes up and down over 4 beats, or with the level of the bass, between its
    /// value and the farther end of its range; a colour is another one on each beat, or at each hit of the bass.
    pub fn next_anim(&self, id: &str, name: &str) {
        let now = self.follows(id).get(name).cloned();
        let mode = match now.as_ref().and_then(|a| a["mode"].as_str()) {
            None => "beat",
            Some("beat") => "audio",
            Some(_) => return self.follow(id, name, &Value::Null),
        };
        if let Some(last) = self.kept_follows(id, name).get(mode).filter(|a| Follow::parse(a).is_some()) {
            return self.follow(id, name, last);
        }
        let Some(p) = self.own_params(id).into_iter().find(|p| p.name == name) else { return };
        let value = self.values(id).get(name).cloned().unwrap_or_else(|| p.default.clone());
        let color = p.kind == ParamKind::Color;
        let (from, to) = match (now, &p.kind) {
            // the ends it has
            (Some(a), _) => (a["from"].clone(), a["to"].clone()),
            (None, ParamKind::Color) => {
                let Some(c) = super::hue::color_of(&value) else { return };
                (json!(c), json!([1.0 - c[0], 1.0 - c[1], 1.0 - c[2], c[3]]))
            }
            (None, ParamKind::Float { min: Some(min), max: Some(max) }) => {
                let v = value.as_f64().unwrap_or(*min);
                (json!(v), json!(if max - v >= v - min { max } else { min }))
            }
            _ => return,
        };
        let a = match (mode, color) {
            ("beat", false) => json!({"mode": "beat", "curve": "sine", "beats": 4, "from": from, "to": to}),
            ("beat", true) => json!({"mode": "beat", "curve": "randomColor", "beats": 1, "from": from, "to": to}),
            (_, false) => json!({"mode": "audio", "band": "bass", "each": "level", "from": from, "to": to}),
            (_, true) => json!({"mode": "audio", "band": "bass", "each": "randomColor", "from": from, "to": to}),
        };
        self.follow(id, name, &a);
    }

    fn follow(&self, id: &str, name: &str, to: &Value) {
        if let Err(e) = self.set_follow(id, name, to) {
            eprintln!("{} {}: {}", id, name, e);
        }
    }

    /// A message to the beat; its settings are kept.
    pub fn beat_message(&self, v: &Value) {
        if let Some(s) = self.beat.message(v) {
            self.layout.lock().unwrap()["beat"] = s.to_json();
            self.touched();
        }
    }

    /// Sets a control of the patch `id` (live wherever it runs). An event fires once and is not kept.
    pub fn set_param(&self, id: &str, name: &str, v: Value) {
        let event = self.param_defs(id).iter().any(|p| p.name == name && p.kind == ParamKind::Event);
        if !event {
            let mut l = self.layout.lock().unwrap();
            if !l["params"].is_object() {
                l["params"] = json!({});
            }
            if !l["params"][id].is_object() {
                l["params"][id] = json!({});
            }
            l["params"][id][name] = v.clone();
            drop(l);
            self.touched();
        }
        for s in self.running(id) {
            s.set_param(name, self.for_content(v.clone()));
        }
    }

    /// Where the fader of each colour of `id` is (hue.rs), as it is now: {name: 0..1}.
    pub fn hues(&self, id: &str) -> Map<String, Value> {
        let defs = self.own_params(id);
        if !defs.iter().any(|p| p.kind == ParamKind::Color) {
            return Map::new();
        }
        let (values, follows) = (self.values(id), self.follow_values(id));
        let set = self.hues.lock().unwrap();
        let pos = |p: &Param| {
            let now = super::hue::color_of(follows.get(&p.name).or(values.get(&p.name)).unwrap_or(&p.default))?;
            Some((p.name.clone(), json!(super::hue::pos(now, set.get(&(id.to_string(), p.name.clone()))))))
        };
        defs.iter().filter(|p| p.kind == ParamKind::Color).filter_map(pos).collect()
    }

    /// Moves the fader of the colour `name` to `pos` (0..1).
    pub fn set_hue(&self, id: &str, name: &str, pos: f64) {
        let Some(p) = self.own_params(id).into_iter().find(|p| p.name == name && p.kind == ParamKind::Color) else { return };
        let Some(now) = super::hue::color_of(self.values(id).get(name).unwrap_or(&p.default)) else { return };
        let key = (id.to_string(), name.to_string());
        let set = {
            let mut hues = self.hues.lock().unwrap();
            let set = super::hue::moved(now, hues.get(&key), pos);
            hues.insert(key, set);
            set
        };
        self.set_param(id, name, set.value());
    }

    /// Sets all controls of `id` to `values`, the ones missing there to their defaults.
    fn set_all(&self, id: &str, values: Map<String, Value>) {
        let defs = self.param_defs(id);
        let running = self.running(id);
        for p in defs.iter().filter(|p| p.kind != ParamKind::Event) {
            let v = values.get(&p.name).cloned().unwrap_or_else(|| p.default.clone());
            for s in &running {
                s.set_param(&p.name, self.for_content(v.clone()));
            }
        }
        let mut l = self.layout.lock().unwrap();
        if !l["params"].is_object() {
            l["params"] = json!({});
        }
        let m = l["params"].as_object_mut().unwrap();
        if values.is_empty() {
            m.remove(id);
        } else {
            m.insert(id.to_string(), Value::Object(values));
        }
        drop(l);
        self.touched();
    }

    /// Back to the defaults, nothing animated.
    pub fn reset(&self, id: &str) {
        self.set_follows(id, Map::new());
        self.set_all(id, Map::new());
    }

    /// Stores the current values, and what they follow, in slot `k` (1..=14).
    pub fn store_preset(&self, id: &str, k: usize) {
        if !(1..=PRESETS).contains(&k) {
            return;
        }
        let mut snap = Map::new();
        let values = self.values(id);
        for p in self.param_defs(id).iter().filter(|p| p.kind != ParamKind::Event) {
            snap.insert(p.name.clone(), values.get(&p.name).cloned().unwrap_or_else(|| p.default.clone()));
        }
        let mut l = self.layout.lock().unwrap();
        if !l["presets"].is_object() {
            l["presets"] = json!({});
        }
        if !l["presets"][id].is_object() {
            l["presets"][id] = json!({});
        }
        l["presets"][id][k.to_string()] = Value::Object(snap);
        let follow = l["anims"][id].clone();
        if !l["presetAnims"].is_object() {
            l["presetAnims"] = json!({});
        }
        if !l["presetAnims"][id].is_object() {
            l["presetAnims"][id] = json!({});
        }
        l["presetAnims"][id][k.to_string()] = follow;
        drop(l);
        self.touched();
    }

    /// Recalls slot `k` (an empty slot does nothing).
    pub fn recall_preset(&self, id: &str, k: usize) {
        let (p, follow) = {
            let l = self.layout.lock().unwrap();
            (l["presets"][id][k.to_string()].as_object().cloned(), l["presetAnims"][id][k.to_string()].as_object().cloned())
        };
        if let Some(values) = p {
            self.set_follows(id, follow.unwrap_or_default());
            self.set_all(id, values);
        }
    }

    /// New values for the floats (with a range), colours (alpha kept) and points (with a range).
    pub fn randomize(&self, id: &str) {
        let mut values = self.values(id);
        let rnd = || {
            let mut r = self.rng.lock().unwrap();
            *r ^= *r << 13;
            *r ^= *r >> 7;
            *r ^= *r << 17;
            (*r >> 11) as f64 / (1u64 << 53) as f64
        };
        for p in self.own_params(id) {
            let v = match &p.kind {
                ParamKind::Float { min: Some(a), max: Some(b) } => json!(a + (b - a) * rnd()),
                ParamKind::Color => {
                    let cur = values.get(&p.name).unwrap_or(&p.default);
                    let alpha = cur.get(3).and_then(|a| a.as_f64()).unwrap_or(1.0);
                    json!([rnd(), rnd(), rnd(), alpha])
                }
                ParamKind::Point { min: Some(a), max: Some(b) } => json!([a[0] + (b[0] - a[0]) * rnd(), a[1] + (b[1] - a[1]) * rnd()]),
                _ => continue,
            };
            values.insert(p.name.clone(), v);
        }
        self.set_all(id, values);
    }

    /// How often the patch `id` renders.
    /// The size the patch renders at (a change: the MEs load it again at that size).
    pub fn scale(&self, id: &str) -> RenderScale {
        self.scales.read().unwrap().get(id).copied().unwrap_or_default()
    }

    pub fn cap(&self, id: &str) -> FrameRateCap {
        self.caps.read().unwrap().get(id).copied().unwrap_or_default()
    }

    pub fn set_cost(&self, id: &str, c: Cost) {
        self.costs.lock().unwrap().insert(id.to_string(), (c, std::time::Instant::now()));
    }
    /// The patch's cost when it last ran, and whether it runs now (measured in the last 2.5 s).
    pub fn cost(&self, id: &str) -> Option<(Cost, bool)> {
        self.costs.lock().unwrap().get(id).map(|(c, t)| (*c, t.elapsed().as_secs_f32() < 2.5))
    }

    /// The patch waits at its first frame until it goes on air.
    pub fn restart(&self, e: &Scene) -> bool {
        let l = self.layout.lock().unwrap();
        if let Some(b) = l["restart"].get(&e.id).and_then(|b| b.as_bool()) {
            return b;
        }
        if let Some(b) = self.groups.get(e.group).and_then(|g| g.restart) {
            return b;
        }
        key_by_name(&e.name) || self.restart_scenes
    }

    /// The source for `e` at `size`: the one an ME of this size already runs (unless `fresh`: a new one, e.g. to
    /// wait at its first frame again), else a new one (`held`: waiting at its first frame).
    #[allow(clippy::too_many_arguments)]
    pub fn source(&self, e: &Scene, size: (i32, i32), fresh: bool, held: bool, group: ShareGroup, log: Log, tag: String) -> Result<Arc<SourceThread>, String> {
        let mtime = super::source_thread::stamp(&e.file);
        let scale = self.scale(&e.id);
        let key = (e.file.clone(), mtime, size, scale);
        let mut map = self.sources.lock().unwrap();
        map.retain(|_, w| w.strong_count() > 0);
        if !fresh {
            if let Some(s) = map.get(&key).and_then(|w| w.upgrade()).filter(|s| s.healthy()) {
                return Ok(s);
            }
        }
        let s = Arc::new(SourceThread::spawn(e.id.clone(), e.file.to_string_lossy().into_owned(), group, size, scale, held, log, tag)?);
        // the values set on the page, from its first frame
        for (n, v) in self.values(&e.id) {
            s.set_param(&n, self.for_content(v));
        }
        s.set_follows(&self.beat, self.follows_of(&e.id));
        self.all.lock().unwrap().push((e.id.clone(), Arc::downgrade(&s)));
        // a copy waiting at its first frame is its ME's own (another ME would get it frozen)
        if !held {
            map.insert(key, Arc::downgrade(&s));
        }
        Ok(s)
    }

    /// Shader folders (ISF, Shadertoy) whose files changed since the last call (looked at every half second at
    /// most); the first call only takes note. Cables patches are saved through the editor, which says so itself.
    pub fn changed_shaders(&self) -> Vec<String> {
        let mut st = self.stamps.lock().unwrap();
        if st.1.is_some_and(|t| t.elapsed().as_secs_f32() < 0.5) {
            return vec![];
        }
        let first = st.1.is_none();
        st.1 = Some(std::time::Instant::now());
        let mut out = vec![];
        for e in self.entries().iter().filter(|e| super::source_thread::Kind::of(&e.file) != super::source_thread::Kind::Cables) {
            let now = super::source_thread::stamp(&e.file);
            let before = st.0.insert(e.id.clone(), now);
            if !first && before.is_some_and(|b| b != now) {
                out.push(e.id.clone());
            }
        }
        out
    }

    /// Running sources of the patch `id` (all sizes, all save times).
    #[cfg(test)]
    pub fn live_sources(&self, id: &str) -> usize {
        let e = self.entries().iter().find(|e| e.id == id).cloned();
        let map = self.sources.lock().unwrap();
        map.iter().filter(|(k, w)| e.as_ref().is_some_and(|e| k.0 == e.file) && w.strong_count() > 0).count()
    }
}

fn scales_of(l: &Value) -> HashMap<String, RenderScale> {
    let mut m = HashMap::new();
    for (id, c) in l["scale"].as_object().into_iter().flatten() {
        if let Some(div @ (2 | 4)) = c["div"].as_u64() {
            m.insert(id.clone(), RenderScale { div: div as u8, dither: c["dither"].as_bool().unwrap_or(false) });
        }
    }
    m
}

fn caps_of(l: &Value) -> HashMap<String, FrameRateCap> {
    let mut m = HashMap::new();
    for (id, c) in l["cap"].as_object().into_iter().flatten() {
        let fps = c["fps"].as_f64().unwrap_or(0.0) as f32;
        if fps > 0.0 {
            m.insert(id.clone(), FrameRateCap { fps, blend: c["blend"].as_bool().unwrap_or(true) });
        }
    }
    m
}

fn strings(v: &Value) -> Option<Vec<String>> {
    v.as_array()?.iter().map(|x| x.as_str().map(String::from)).collect()
}

/// A row name: "pvw", "pgm", "dsk1".."dsk8".
fn row_name(k: &str) -> bool {
    k == "pvw" || k == "pgm" || k.strip_prefix("dsk").and_then(|n| n.parse::<usize>().ok()).is_some_and(|n| (1..=super::me::MAX_KEYS).contains(&n))
}

/// Keeps what the layout holds: {order: [ids], restart: {id: bool}, cap: {id: {fps, blend}},
/// vis: {ME | "*": {row: {id: bool}}}}.
pub fn clean_layout(v: &Value) -> Option<Value> {
    let mut restart = Map::new();
    for (id, b) in v.get("restart").and_then(|r| r.as_object()).into_iter().flatten() {
        restart.insert(id.clone(), json!(b.as_bool()?));
    }
    let mut cap = Map::new();
    for (id, c) in v.get("cap").and_then(|r| r.as_object()).into_iter().flatten() {
        let fps = c.get("fps")?.as_f64()?;
        if fps > 0.0 {
            cap.insert(id.clone(), json!({"fps": fps.min(240.0), "blend": c.get("blend").and_then(|b| b.as_bool()).unwrap_or(true)}));
        }
    }
    let mut scale = Map::new();
    for (id, c) in v.get("scale").and_then(|r| r.as_object()).into_iter().flatten() {
        let div = c.get("div")?.as_u64()?;
        if div == 2 || div == 4 {
            scale.insert(id.clone(), json!({"div": div, "dither": c.get("dither").and_then(|b| b.as_bool()).unwrap_or(false)}));
        }
    }
    let mut vis = Map::new();
    for (me, rows) in v.get("vis").and_then(|r| r.as_object()).into_iter().flatten() {
        let mut m = Map::new();
        for (row, ids) in rows.as_object()? {
            if !row_name(row) {
                continue;
            }
            let mut r = Map::new();
            for (id, b) in ids.as_object()? {
                r.insert(id.clone(), json!(b.as_bool()?));
            }
            m.insert(row.clone(), Value::Object(r));
        }
        vis.insert(me.clone(), Value::Object(m));
    }
    let objects = |k: &str| -> Map<String, Value> { v.get(k).and_then(|r| r.as_object()).into_iter().flatten().filter(|(_, x)| x.is_object()).map(|(a, b)| (a.clone(), b.clone())).collect() };
    // the MEs' brightness (0..1)
    let brightness: Map<String, Value> = v.get("brightness").and_then(|r| r.as_object()).into_iter().flatten().filter_map(|(me, b)| Some((me.clone(), json!(b.as_f64()?.clamp(0.0, 1.0))))).collect();
    let layers = super::layers::clean(&v["layers"]);
    // what the page calls a patch instead of its folder's name
    let names: Map<String, Value> = v["names"].as_object().into_iter().flatten().filter_map(|(id, n)| Some((id.clone(), json!(super::layers::name(n)?)))).collect();
    Some(json!({"version": 3, "layers": layers, "names": names, "order": strings(v.get("order")?)?, "restart": restart, "cap": cap, "scale": scale, "vis": vis, "params": objects("params"), "presets": objects("presets"), "brightness": brightness,
        // what was on program / preview per ME, and the SEL patch: they come back at the next start
        "on": objects("on"), "anims": objects("anims"), "animsOff": objects("animsOff"), "presetAnims": objects("presetAnims"), "beat": v.get("beat").filter(|b| b.is_object()), "sel": v.get("sel").and_then(|s| s.as_str())}))
}

/// A version 2 layout (or the per-folder ones merged into that shape) as version 3, for these patches: roles that
/// differ from the name become "*" visibility (and restart, which followed the role), an ME's stars the
/// visibility of its rows (a row without stars showed all of its section).
fn upgrade(l: Value, entries: &[Scene]) -> Value {
    if l["version"] == 3 {
        return clean_layout(&l).unwrap_or_else(|| json!({"version": 3, "order": [], "restart": {}, "cap": {}, "vis": {}}));
    }
    let has = |k: &str, id: &str| l[k].as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some(id)));
    let key = |e: &Scene| if has("keys", &e.id) { true } else if has("scenes", &e.id) { false } else { key_by_name(&e.name) };
    let rows: Vec<String> = ["pvw", "pgm"].iter().map(|r| r.to_string()).chain((1..=super::me::MAX_KEYS).map(|k| format!("dsk{}", k))).collect();
    let on_row = |row: &str, k: bool| if row.starts_with("dsk") { k } else { !k };
    let mut restart = l["restart"].as_object().cloned().unwrap_or_default();
    let mut all = Map::new();
    for e in entries.iter().filter(|e| key(e) != key_by_name(&e.name)) {
        for row in &rows {
            all.entry(row.clone()).or_insert_with(|| json!({}))[&e.id] = json!(on_row(row, key(e)));
        }
        restart.entry(e.id.clone()).or_insert(json!(key(e)));
    }
    let mut vis = Map::new();
    vis.insert("*".into(), Value::Object(all));
    for (me, st) in l["stars"].as_object().into_iter().flatten() {
        let mut m = Map::new();
        for row in &rows {
            let star = if row.starts_with("dsk") { row.as_str() } else { "scene" };
            let starred = strings(&st[star]).unwrap_or_default();
            if starred.is_empty() {
                continue;
            }
            // starred: visible; the rest of that section hidden; the other section stays hidden by its role
            let r: Map<String, Value> = entries.iter().map(|e| (e.id.clone(), json!(starred.contains(&e.id)))).collect();
            m.insert(row.clone(), Value::Object(r));
        }
        vis.insert(me.clone(), Value::Object(m));
    }
    let order = l["order"].clone();
    clean_layout(&json!({"order": if order.is_array() { order } else { json!([]) }, "restart": restart, "cap": l["cap"].clone(), "vis": vis}))
        .unwrap_or_else(|| json!({"version": 3, "order": [], "restart": {}, "cap": {}, "vis": {}}))
}

fn write_layout(root: &Path, l: &Value) -> Result<(), String> {
    write_json(&root.join(LAYOUT), l)
}

/// Writes a JSON file in one step (a new file beside it, then renamed over it): whoever reads it, also after a
/// crash in the middle, finds the old or the new one, never a half.
pub fn write_json(file: &Path, v: &Value) -> Result<(), String> {
    // a link stays a link: the file it names is replaced
    let file = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    let mut tmp = file.clone().into_os_string();
    tmp.push(".tmp");
    let text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())? + "\n";
    std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &file)).map_err(|e| format!("{}: {}", file.display(), e))
}

/// A layout.json that is no JSON object (cut off, a typo) is kept as layout.json.broken: the next save would
/// overwrite it.
fn keep_broken(file: &Path) {
    let Ok(text) = std::fs::read_to_string(file) else { return };
    if serde_json::from_str::<Value>(&text).is_ok_and(|v| v.is_object()) {
        return;
    }
    let mut to = file.to_path_buf().into_os_string();
    to.push(".broken");
    match std::fs::copy(file, &to) {
        Ok(_) => eprintln!("{}: not readable as a layout, starting without it; kept as {}", file.display(), Path::new(&to).display()),
        Err(e) => eprintln!("{}: not readable as a layout, starting without it ({})", file.display(), e),
    }
}

/// `<root>/layout.json`, or the earlier per-folder ones merged (`legacy`: ME name and its folder; with
/// `--folder` that folder is the root).
fn load_layout(root: &Path, legacy: &[(String, PathBuf)]) -> Value {
    let read = |f: &Path| std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(|v| v.is_object());
    if let Some(v) = read(&root.join(LAYOUT)).filter(|v| v["version"] == 2 || v["version"] == 3) {
        return v;
    }
    keep_broken(&root.join(LAYOUT));
    let (mut order, mut keys, mut backgrounds) = (vec![], vec![], vec![]);
    let mut stars = Map::new();
    let mut seen: Vec<&PathBuf> = vec![];
    for (_, folder) in legacy {
        if seen.contains(&folder) {
            continue;
        }
        seen.push(folder);
        let Some(l) = read(&folder.join(LAYOUT)) else { continue };
        let id = |n: &str| rel_id(root, &folder.join(n));
        let ids = |v: &Value| strings(v).unwrap_or_default().iter().map(|n| id(n)).collect::<Vec<_>>();
        order.extend(ids(&l["order"]));
        let mut st = Map::new();
        if l.get("sections").is_some() || l.get("stars").is_some() {
            keys.extend(ids(&l["sections"]["keys"]));
            backgrounds.extend(ids(&l["sections"]["scenes"]));
            for (k, list) in l["stars"].as_object().into_iter().flatten() {
                st.insert(k.clone(), json!(ids(list)));
            }
        } else {
            // {order, scene, key}: "scene" starred backgrounds, "key" a patch for every key row
            let (bg, ky) = (ids(&l["scene"]), ids(&l["key"]));
            keys.extend(ky.iter().filter(|n| !bg.contains(n)).cloned());
            backgrounds.extend(bg.clone());
            st.insert("scene".into(), json!(bg));
            st.insert("dsk1".into(), json!(ky));
            st.insert("dsk2".into(), json!(ky));
        }
        for (me, _) in legacy.iter().filter(|(_, f)| f == folder) {
            stars.insert(me.clone(), Value::Object(st.clone()));
        }
    }
    json!({"version": 2, "order": order, "keys": keys, "scenes": backgrounds, "restart": {}, "stars": stars})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_by_name() {
        assert!(key_by_name("lt-bar"));
        assert!(key_by_name("03-lt-bar"));
        assert!(key_by_name("Key-logo"));
        assert!(!key_by_name("bg-lt-x"));
        assert!(!key_by_name("12-shader"));
    }

    #[test]
    fn pool_of_groups_with_layout_and_restart() {
        let root = std::env::temp_dir().join(format!("cn-pool-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for p in ["bg/01-a", "bg/02-b", "lt/03-lt-x", "lt/04-y"] {
            std::fs::create_dir_all(root.join(p)).unwrap();
            std::fs::write(root.join(p).join("patch.json"), "{}").unwrap();
        }
        // an earlier per-folder layout: 04-y is a key there, starred on key 2
        std::fs::write(root.join("lt").join(LAYOUT), r#"{"order": ["04-y", "03-lt-x"], "sections": {"scenes": [], "keys": ["04-y"]}, "stars": {"scene": [], "dsk2": ["04-y"]}}"#).unwrap();
        let groups = vec![
            Group { name: "Backgrounds".into(), folder: root.join("bg"), restart: None },
            Group { name: "Lower thirds".into(), folder: root.join("lt"), restart: Some(true) },
        ];
        let legacy = vec![("VIDEO".to_string(), root.join("lt"))];
        let pool = Pool::new(root.clone(), groups, false, &legacy).unwrap();
        let e = pool.entries();
        assert_eq!(e.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["bg/01-a", "bg/02-b", "lt/03-lt-x", "lt/04-y"]);
        assert_eq!(e[3].group, 1);
        assert!(!pool.restart(&e[0]), "not a key by name, no --restart-at-take");
        assert!(pool.restart(&e[3]), "its group restarts");
        let l = pool.layout();
        assert_eq!(l["version"], 3);
        assert_eq!(l["order"], json!(["lt/04-y", "lt/03-lt-x"]));
        // 04-y was a key by the old layout (not by name): on the key rows, off PVW, for every ME
        assert_eq!(l["vis"]["*"]["dsk1"]["lt/04-y"], true);
        assert_eq!(l["vis"]["*"]["pvw"]["lt/04-y"], false);
        assert_eq!(l["restart"]["lt/04-y"], true, "it restarted as a key");
        // VIDEO starred it alone on key 2: visible there, the others hidden
        assert_eq!(l["vis"]["VIDEO"]["dsk2"]["lt/04-y"], true);
        assert_eq!(l["vis"]["VIDEO"]["dsk2"]["lt/03-lt-x"], false);
        assert!(l["vis"]["VIDEO"].get("dsk1").is_none(), "no stars on key 1: by role");
        // the page sets restart for one patch; saved as <root>/layout.json, version 2
        let mut l2 = l.clone();
        l2["restart"] = json!({"bg/01-a": true});
        l2["cap"] = json!({"bg/02-b": {"fps": 2, "blend": true}, "bg/01-a": {"fps": 0}});
        pool.set_layout(&l2).unwrap();
        assert!(pool.restart(&e[0]));
        assert_eq!(pool.cap("bg/02-b"), FrameRateCap { fps: 2.0, blend: true });
        assert_eq!(pool.cap("bg/01-a"), FrameRateCap::default(), "fps 0: not capped");
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(root.join(LAYOUT)).unwrap()).unwrap();
        assert_eq!(saved["version"], 3);
        assert_eq!(saved["restart"]["bg/01-a"], true);
        assert!(clean_layout(&json!({"order": [1]})).is_none());
        let v = clean_layout(&json!({"order": [], "vis": {"A": {"pvw": {"x": true}, "evil": {"y": true}}}, "cap": {"x": {"fps": 2}}})).unwrap();
        assert_eq!(v["vis"]["A"], json!({"pvw": {"x": true}}));
        assert_eq!(v["cap"]["x"]["blend"], true, "crossfade by default");
        let v = clean_layout(&json!({"order": [], "scale": {"x": {"div": 4, "dither": true}, "y": {"div": 3}}})).unwrap();
        assert_eq!(v["scale"], json!({"x": {"div": 4, "dither": true}}), "half or quarter only");
        assert_eq!(scales_of(&v)["x"], RenderScale { div: 4, dither: true });
        // read again: version 3 as saved
        let pool2 = Pool::new(root.clone(), vec![Group { name: "Backgrounds".into(), folder: root.join("bg"), restart: None }], false, &[]).unwrap();
        assert_eq!(pool2.layout()["vis"]["VIDEO"]["dsk2"]["lt/04-y"], true);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Controls of an ISF patch: a value set reaches a running copy and a new one, is saved; presets, reset,
    /// randomize within the ranges.
    #[test]
    fn controls_values_presets() {
        let _gl = laterna_base_gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("cn-params-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sh/glow")).unwrap();
        std::fs::write(root.join("sh/glow/glow.fs"), r#"/*{"ISFVSN": "2", "INPUTS": [
            {"NAME": "level", "TYPE": "float", "DEFAULT": 0.0, "MIN": 0.0, "MAX": 1.0},
            {"NAME": "tint", "TYPE": "color", "DEFAULT": [0, 0, 1, 0.5]},
            {"NAME": "on", "TYPE": "bool", "DEFAULT": true}]}*/
void main() { gl_FragColor = vec4(level, tint.b, 0.0, 1.0); }"#).unwrap();
        let groups = vec![Group { name: "sh".into(), folder: root.join("sh"), restart: None }];
        let pool = Pool::new(root.clone(), groups, false, &[]).unwrap();
        let e = pool.entries()[0].clone();
        assert_eq!(pool.param_defs("sh/glow").iter().map(|p| p.name.as_str()).collect::<Vec<_>>()[..1], [AUDIO], "first, for every patch");
        assert_eq!(pool.own_params("sh/glow").len(), 3, "read from the file before it runs");

        let gl = laterna_base_gl::Context::new(8, 8).unwrap();
        let red = |s: &SourceThread| {
            let t = std::time::Instant::now();
            loop {
                std::thread::sleep(std::time::Duration::from_millis(30));
                if let Some(tex) = s.acquire(&gl.gl, 0) {
                    let g = &gl.gl;
                    let mut px = [0u8; 4];
                    unsafe {
                        let mut fbo = 0;
                        (g.GenFramebuffers)(1, &mut fbo);
                        (g.BindFramebuffer)(laterna_base_gl::FRAMEBUFFER, fbo);
                        (g.FramebufferTexture2D)(laterna_base_gl::FRAMEBUFFER, laterna_base_gl::COLOR_ATTACHMENT0, laterna_base_gl::TEXTURE_2D, tex, 0);
                        (g.ReadPixels)(4, 4, 1, 1, laterna_base_gl::RGBA, laterna_base_gl::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
                        (g.BindFramebuffer)(laterna_base_gl::FRAMEBUFFER, 0);
                        (g.DeleteFramebuffers)(1, &fbo);
                    }
                    s.release(&gl.gl, 0);
                    if px[0] > 0 || t.elapsed().as_secs() > 5 {
                        return px[0];
                    }
                } else if t.elapsed().as_secs() > 5 {
                    return 0;
                }
            }
        };
        let a = pool.source(&e, (8, 8), false, false, gl.share_group(), Default::default(), String::new()).unwrap();
        pool.set_param("sh/glow", "level", json!(1.0));
        assert_eq!(red(&a), 255, "live on the running copy");
        let b = pool.source(&e, (8, 8), true, false, gl.share_group(), Default::default(), String::new()).unwrap();
        assert_eq!(red(&b), 255, "a new copy starts with it");
        drop((a, b));

        pool.store_preset("sh/glow", 3);
        assert_eq!(pool.presets("sh/glow"), std::array::from_fn(|k| k == 2));
        pool.reset("sh/glow");
        assert!(pool.values("sh/glow").is_empty());
        pool.recall_preset("sh/glow", 3);
        assert_eq!(pool.values("sh/glow")["level"], json!(1.0));
        assert_eq!(pool.values("sh/glow")["on"], json!(true), "a preset holds every value");

        // a value that follows the beat: on a running copy and a new one, kept by presets, fixed again with null
        let up = json!({"mode": "audio", "band": "all", "from": 0.5, "to": 1.0});
        pool.set_follow("sh/glow", "level", &up).unwrap();
        assert!(pool.set_follow("sh/glow", "level", &json!({"mode": "nope"})).is_err());
        let c = pool.source(&e, (8, 8), true, false, gl.share_group(), Default::default(), String::new()).unwrap();
        assert!((127..=128).contains(&red(&c)), "silence: where it starts");
        assert_eq!(pool.follow_values("sh/glow")["level"], json!(0.5));
        drop(c);
        pool.store_preset("sh/glow", 4);
        pool.recall_preset("sh/glow", 3);
        assert!(pool.follows("sh/glow").is_empty(), "stored before it was animated");
        pool.recall_preset("sh/glow", 4);
        assert_eq!(pool.follows("sh/glow")["level"], up);
        pool.beat_message(&json!({"attack": 0.5}));
        pool.set_layout(&json!({"order": [], "restart": {}, "cap": {}, "vis": {}})).unwrap();
        assert_eq!(pool.layout()["beat"]["attack"], json!(0.5));
        assert_eq!(pool.follows("sh/glow")["level"], up, "a layout from the page keeps it");
        pool.set_follow("sh/glow", "level", &Value::Null).unwrap();
        assert!(pool.follows("sh/glow").is_empty());
        // the button over the fader: fixed, beat, sound, fixed; each as it was last
        let next = |n: &str| {
            pool.next_anim("sh/glow", n);
            pool.follows("sh/glow").get(n).cloned().unwrap_or(Value::Null)
        };
        assert_eq!(next("level")["curve"], "sine", "never followed the beat: a first choice");
        let beat = json!({"mode": "beat", "curve": "up", "beats": 2, "from": 0.2, "to": 0.4});
        pool.set_follow("sh/glow", "level", &beat).unwrap();
        assert_eq!(next("level"), up, "the sound as it was set");
        assert_eq!(next("level"), Value::Null);
        assert_eq!(next("level"), beat);
        next("level");
        next("level");
        assert_eq!(next("tint")["curve"], "randomColor");
        let a = next("tint");
        assert_eq!((&a["mode"], &a["band"], &a["each"]), (&json!("audio"), &json!("bass"), &json!("randomColor")));
        assert_eq!(next("tint"), Value::Null);
        pool.layout.lock().unwrap()["animsOff"] = json!({"sh/glow": {"level": up}});
        assert_eq!(next("level")["mode"], "beat");
        assert_eq!(next("level"), up, "kept by an earlier version");
        next("level");
        // a colour's fader: blue is two thirds around, the top is white, the bottom black
        assert!((pool.hues("sh/glow")["tint"].as_f64().unwrap() - (0.1 + 0.8 * 2.0 / 3.0)).abs() < 1e-9);
        pool.set_hue("sh/glow", "tint", 1.0);
        assert_eq!(pool.values("sh/glow")["tint"], json!([1.0, 1.0, 1.0, 0.5]));
        pool.set_hue("sh/glow", "tint", 0.0);
        assert_eq!(pool.values("sh/glow")["tint"], json!([0.0, 0.0, 0.0, 0.5]));
        pool.set_hue("sh/glow", "tint", 0.97);
        assert_eq!(pool.hues("sh/glow")["tint"], json!(0.97), "where it was put");

        pool.randomize("sh/glow");
        let v = pool.values("sh/glow");
        let level = v["level"].as_f64().unwrap();
        assert!((0.0..=1.0).contains(&level));
        assert_eq!(v["tint"][3], json!(0.5), "alpha kept");
        assert_eq!(v["on"], json!(true), "bools stay");

        // saved half a second after the last change; a layout from the page keeps them
        pool.set_layout(&json!({"order": [], "restart": {}, "cap": {}, "vis": {}})).unwrap();
        pool.set_param("sh/glow", "level", json!(0.25));
        pool.save_if_due();
        let saved = || serde_json::from_str::<Value>(&std::fs::read_to_string(root.join(LAYOUT)).unwrap()).unwrap();
        assert_ne!(saved()["params"]["sh/glow"]["level"], json!(0.25), "not yet");
        std::thread::sleep(std::time::Duration::from_millis(550));
        pool.save_if_due();
        assert_eq!(saved()["params"]["sh/glow"]["level"], json!(0.25));
        assert!(saved()["presets"]["sh/glow"]["3"].is_object());

        // an ME's brightness: kept like the values, through a layout from the page and a restart
        assert_eq!(pool.brightness("LED"), 1.0, "full until set");
        pool.set_brightness("LED", 0.42);
        pool.set_layout(&json!({"order": [], "restart": {}, "cap": {}, "vis": {}})).unwrap();
        assert_eq!(pool.brightness("LED"), 0.42);
        // program, preview and SEL too; a SEL patch that is gone is none
        assert_eq!(pool.last_on("LED"), None);
        let one: LastOn = (Some("sh/glow".into()), None);
        pool.set_last_on("A", one.clone());
        pool.rename_mes(&[("A".into(), "B".into()), ("B".into(), "A".into())]);
        assert_eq!((pool.last_on("A"), pool.last_on("B")), (None, Some(one)), "renamed, also crosswise");
        let on = (Some("sh/glow".to_string()), None);
        pool.set_last_on("LED", on.clone());
        pool.set_sel(Some("sh/glow".into()));
        pool.set_layout(&json!({"order": [], "restart": {}, "cap": {}, "vis": {}})).unwrap();
        let again = Pool::new(root.clone(), vec![Group { name: "sh".into(), folder: root.join("sh"), restart: None }], false, &[]).unwrap();
        assert_eq!(again.brightness("LED"), 0.42, "after a restart");
        assert_eq!((again.last_on("LED"), again.sel().as_deref()), (Some(on), Some("sh/glow")));
        again.set_sel(Some("sh/gone".into()));
        again.save_now();
        let again = Pool::new(root.clone(), vec![Group { name: "sh".into(), folder: root.join("sh"), restart: None }], false, &[]).unwrap();
        assert_eq!(again.sel(), None);
        again.forget_last();
        assert_eq!(again.last_on("LED"), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Several threads save at once: the file is whole and holds the last state, no temporary file stays. A
    /// layout.json cut in half is kept aside.
    #[test]
    fn layout_is_saved_whole() {
        let root = std::env::temp_dir().join(format!("cn-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("g/a")).unwrap();
        std::fs::write(root.join("g/a/patch.json"), "{}").unwrap();
        let open = || Pool::new(root.clone(), vec![Group { name: "g".into(), folder: root.join("g"), restart: None }], false, &[]).unwrap();
        let pool = open();
        let file = root.join(LAYOUT);
        std::thread::scope(|s| {
            for t in 0..4 {
                let (pool, file) = (&pool, &file);
                s.spawn(move || {
                    for k in 0..50 {
                        pool.set_layout(&json!({"order": [format!("{}-{}", t, k)]})).unwrap();
                        serde_json::from_str::<Value>(&std::fs::read_to_string(file).unwrap()).expect("whole at any time");
                    }
                });
            }
        });
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(saved["order"], pool.layout()["order"], "the last one in effect is the one saved");
        assert!(!root.join("layout.json.tmp").exists());
        std::fs::write(&file, r#"{"version": 3, "ord"#).unwrap();
        assert_eq!(open().layout()["order"], json!([]));
        assert_eq!(std::fs::read_to_string(root.join("layout.json.broken")).unwrap(), r#"{"version": 3, "ord"#);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A shader folder whose files change (the .fs, a picture) is reported once; cables patches are not watched.
    /// Image controls: the patch folder's images and the show's images/, uploads into images/ (safe names, no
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
        let pool = Pool::new(root.clone(), vec![Group { name: "g".into(), folder: root.join("g"), restart: None }], false, &[]).unwrap();
        assert_eq!(pool.image_choices("g/logo"), ["a.png"]);
        assert_eq!(pool.add_image("../My Logo.PNG", &png(2)), Ok("show:images/My-Logo.png".to_string()));
        assert_eq!(pool.add_image("My Logo.png", &png(2)), Ok("show:images/My-Logo.png".to_string()), "the same file again: the same name");
        assert_eq!(pool.add_image("My Logo.png", &png(3)), Ok("show:images/My-Logo-2.png".to_string()), "another file: a new name");
        assert!(pool.add_image("x.txt", b"hello").is_err());
        assert!(pool.add_image("x.png", b"not a png").is_err());
        assert_eq!(pool.image_choices("g/logo"), ["a.png", "show:images/My-Logo-2.png", "show:images/My-Logo.png"]);
        assert_eq!(pool.image_file("g/logo", "a.png"), Some(root.join("g/logo/a.png")));
        assert_eq!(pool.image_file("g/logo", "show:images/My-Logo.png"), Some(root.join("images/My-Logo.png")));
        assert_eq!(pool.image_file("g/logo", "../../etc/passwd"), None);
        assert_eq!(pool.image_file("g/logo", "notes.txt"), None);
        assert_eq!(pool.for_content(json!("show:images/My-Logo.png")), json!(root.join("images/My-Logo.png").to_string_lossy()));
        assert_eq!(pool.for_content(json!("a.png")), json!("a.png"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn shader_folders_are_watched() {
        let root = std::env::temp_dir().join(format!("cn-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["g/a", "g/b"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(root.join("g/a/a.fs"), "/*{}*/").unwrap();
        std::fs::write(root.join("g/b/patch.json"), "{}").unwrap();
        let pool = Pool::new(root.clone(), vec![Group { name: "g".into(), folder: root.join("g"), restart: None }], false, &[]).unwrap();
        assert!(pool.changed_shaders().is_empty(), "the first look only takes note");
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        let touch = |p: &str| std::fs::File::options().write(true).create(true).open(root.join(p)).unwrap().set_modified(later).unwrap();
        touch("g/a/logo.png");
        touch("g/b/patch.json");
        assert!(pool.changed_shaders().is_empty(), "not again within half a second");
        std::thread::sleep(std::time::Duration::from_millis(520));
        assert_eq!(pool.changed_shaders(), ["g/a"]);
        std::thread::sleep(std::time::Duration::from_millis(520));
        assert!(pool.changed_shaders().is_empty(), "once");
        let _ = std::fs::remove_dir_all(&root);
    }
}
