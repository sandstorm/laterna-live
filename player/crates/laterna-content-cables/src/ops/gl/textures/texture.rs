//! Image file textures: Ops.Gl.Texture_v3 (current), Ops.Gl.Texture_v2, Ops.Gl.ValidTexture, and the
//! helpers that find, decode and upload image files.
//! Files load synchronously when the File port changes; the browser loads asynchronously,
//! but the conformance protocol waits for loading to finish before the first frame.
//! Live (`Engine::background_loading`), a file set while the patch runs is read and decoded on a thread; the last
//! texture stays until it is there.

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::texture::{Filter, PixelFormat, Texture, Wrap};
use std::path::PathBuf;

struct TextureFile {
    file: PortId,
    filter: PortId,
    wrap: PortId,
    flip: PortId,
    premultiply: PortId,
    active: PortId,
    out: PortId,
    width: PortId,
    height: PortId,
    ratio: PortId,
    loaded: PortId,
    loaded_name: Option<String>,
    /// set once the patch finished loading; before that, changes just mark the file dirty
    ready: bool,
    v2: bool,
    /// the file being read in the background
    pending: Option<Pending>,
    /// the ports changed since `pending` started: load again once it is done (one at a time, so that a port that
    /// changes every frame still shows something)
    again: bool,
}

struct Pending {
    name: String,
    filter: Filter,
    wrap: Wrap,
    image: std::sync::mpsc::Receiver<Result<laterna_base_media::image::Rgba, String>>,
}

pub fn texture_v3(b: &mut Builder) -> Box<dyn Op> {
    let file = b.in_string("File", "");
    let filter = b.in_string("Filter", "mipmap");
    let wrap = b.in_string("Wrap", "repeat");
    b.in_string("Anisotropic", "0");
    b.in_string("Data Format", "RGBA");
    let flip = b.in_bool("Flip", false);
    let premultiply = b.in_bool("Pre Multiplied Alpha", false);
    let active = b.in_bool("Active", true);
    let out = b.out_texture("Texture");
    b.in_bool("Add Cachebuster", false);
    b.in_trigger("Reload");
    let op = TextureFile {
        file, filter, wrap, flip, premultiply, active, out,
        width: b.out_number("Width"),
        height: b.out_number("Height"),
        ratio: b.out_number("Aspect Ratio"),
        loaded: b.out_number("Loaded"),
        loaded_name: None,
        ready: false,
        v2: false,
        pending: None,
        again: false,
    };
    let empty = b.e.cgl.empty_texture();
    b.e.set_texture(op.out, Some(empty));
    b.before_frame();
    Box::new(op)
}

pub fn texture_v2(b: &mut Builder) -> Box<dyn Op> {
    let file = b.in_string("File", "");
    let filter = b.in_string("Filter", "mipmap");
    let wrap = b.in_string("Wrap", "repeat");
    b.in_string("Anisotropic", "0");
    let flip = b.in_bool("Flip", false);
    let premultiply = b.in_bool("Pre Multiplied Alpha", false);
    let active = b.in_bool("Active", true);
    let out = b.out_texture("Texture");
    let op = TextureFile {
        file, filter, wrap, flip, premultiply, active, out,
        width: b.out_number("Width"),
        height: b.out_number("Height"),
        ratio: b.out_number("Aspect Ratio"),
        loaded: b.out_number("Loaded"),
        loaded_name: None,
        ready: false,
        v2: true,
        pending: None,
        again: false,
    };
    let empty = b.e.cgl.empty_texture();
    b.e.set_texture(op.out, Some(empty));
    b.before_frame();
    Box::new(op)
}

/// patch.getFilePath + the player's --assets directory.
/// An absolute path to an existing file is taken as it is (the switcher's images from the show folder).
pub fn resolve_asset(e: &Engine, name: &str) -> Option<PathBuf> {
    let base = e.assets_dir.as_ref()?;
    let abs = std::path::Path::new(name);
    if abs.is_absolute() && abs.is_file() {
        return Some(abs.to_path_buf());
    }
    let clean = name.split('?').next().unwrap_or(name).trim_start_matches('/');
    let mut candidates = vec![base.join(clean)];
    // "/assets/<project>/x.png" with --assets pointing at the folder served as /assets/
    if let Some(rest) = clean.strip_prefix("assets/") {
        candidates.push(base.join(rest));
    }
    if let Some(file) = std::path::Path::new(clean).file_name() {
        candidates.push(base.join("assets").join(file));
        candidates.push(base.join(file));
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// An encoded image (PNG, JPEG, WebP) as the rows and colours CGL.Texture.initTexture uploads: GL's first row is the
/// bottom one, so images are flipped unless `flip` (UNPACK_FLIP_Y_WEBGL when !flip), colours premultiplied with
/// `premultiply` (UNPACK_PREMULTIPLY_ALPHA_WEBGL).
pub(crate) fn decode(bytes: &[u8], flip: bool, premultiply: bool) -> Result<laterna_base_media::image::Rgba, String> {
    let mut img = laterna_base_media::image::decode(bytes)?;
    let (w, h) = (img.width as usize, img.height as usize);
    if !flip {
        let row = w * 4;
        let mut flipped = vec![0u8; img.data.len()];
        for y in 0..h {
            flipped[y * row..(y + 1) * row].copy_from_slice(&img.data[(h - 1 - y) * row..(h - y) * row]);
        }
        img.data = flipped;
    }
    if premultiply {
        for px in img.data.chunks_mut(4) {
            let a = px[3] as u32;
            for c in &mut px[..3] {
                *c = ((*c as u32 * a + 127) / 255) as u8;
            }
        }
    }
    Ok(img)
}

pub(crate) fn upload(e: &mut Engine, img: &laterna_base_media::image::Rgba, filter: Filter, wrap: Wrap) -> std::rc::Rc<Texture> {
    let tex = Texture::new(&e.cgl.gl, img.width as i32, img.height as i32, filter, wrap, PixelFormat::Rgba8, Some(&img.data));
    e.cgl.state.vao = 0;
    tex
}

impl TextureFile {
    fn load(&mut self, e: &mut Engine) {
        let name = e.get(self.file).as_str();
        if !e.bool(self.active) || name.len() <= 1 {
            return;
        }
        let Some(path) = resolve_asset(e, &name) else {
            e.log.push(format!("texture: file not found: {}", name));
            return;
        };
        let filter = match e.get(self.filter).as_str().as_str() { "nearest" => Filter::Nearest, "linear" => Filter::Linear, _ => Filter::Mipmap };
        let wrap = match e.get(self.wrap).as_str().as_str() { "clamp to edge" => Wrap::ClampToEdge, "mirrored repeat" => Wrap::MirroredRepeat, _ => Wrap::Repeat };
        // Texture_v3 uploads an ImageBitmap (premultiplyAlpha "none"); WebGL ignores
        // UNPACK_PREMULTIPLY_ALPHA for ImageBitmaps, so only the v2 image path premultiplies.
        let premultiply = e.bool(self.premultiply) && self.v2;
        let flip = e.bool(self.flip);
        let read = move || std::fs::read(&path).map_err(|err| err.to_string()).and_then(|b| decode(&b, flip, premultiply));
        if !e.background_loading {
            let img = laterna_base_gl::without_turn(read);
            return self.show(e, name, filter, wrap, img);
        }
        if self.pending.is_some() {
            self.again = true;
            return;
        }
        let (tx, image) = std::sync::mpsc::channel();
        let thread = std::thread::Builder::new().name("image".into()).spawn(move || {
            let _ = tx.send(read());
        });
        match thread {
            Ok(_) => self.pending = Some(Pending { name, filter, wrap, image }),
            Err(err) => e.log.push(format!("texture {}: {}", name, err)),
        }
    }

    /// The decoded file `name` on the outputs.
    fn show(&mut self, e: &mut Engine, name: String, filter: Filter, wrap: Wrap, img: Result<laterna_base_media::image::Rgba, String>) {
        let img = match img {
            Ok(i) => i,
            Err(err) => {
                e.log.push(format!("texture {}: {}", name, err));
                return;
            }
        };
        let tex = upload(e, &img, filter, wrap);
        let (w, h) = (img.width as f64, img.height as f64);
        e.set_num(self.width, w);
        e.set_num(self.height, h);
        e.set_num(self.ratio, w / h);
        e.set_texture(self.out, Some(tex));
        e.set_num(self.loaded, 1.0);
        self.loaded_name = Some(name);
    }
}

impl Op for TextureFile {
    fn before_frame(&mut self, e: &mut Engine, _now: f64) {
        use std::sync::mpsc::TryRecvError;
        let Some(p) = &self.pending else { return };
        let img = match p.image.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(i) => i,
            Err(TryRecvError::Disconnected) => Err("decoding crashed".into()),
        };
        let p = self.pending.take().unwrap();
        // switched off meanwhile: loaded when it is switched on again
        if e.bool(self.active) {
            self.show(e, p.name, p.filter, p.wrap, img);
        }
        if std::mem::take(&mut self.again) {
            self.load(e);
        }
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        self.ready = true;
        self.load(e);
    }
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if !self.ready {
            return;
        }
        if p == self.file || p == self.flip || p == self.premultiply || p == self.filter || p == self.wrap {
            self.load(e);
        } else if p == self.active {
            if e.bool(self.active) {
                if self.loaded_name.as_deref() != Some(&e.get(self.file).as_str()) {
                    self.load(e);
                }
            } else {
                let empty = e.cgl.empty_texture();
                e.set_texture(self.out, Some(empty));
            }
        }
    }
}

// Ops.Gl.ValidTexture --------------------------------------------------------------------------------

struct ValidTexture {
    tex: PortId,
    which: PortId,
    out: PortId,
    valid: PortId,
    stripes: bool,
}

pub fn valid_texture(b: &mut Builder) -> Box<dyn Op> {
    let tex = b.in_texture("Texture");
    let which = b.in_string("Default", "Empty");
    let out = b.out_texture("Result");
    let valid = b.out_number("Is Valid");
    Box::new(ValidTexture { tex, which, out, valid, stripes: false })
}

impl ValidTexture {
    fn update(&mut self, e: &mut Engine) {
        let t = match e.texture(self.tex) {
            Some(t) => {
                e.set_num(self.valid, 1.0);
                t
            }
            None => {
                e.set_num(self.valid, 0.0);
                if self.stripes { e.temp_texture() } else { e.cgl.empty_texture() }
            }
        };
        e.set_texture(self.out, Some(t));
    }
}

impl Op for ValidTexture {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.which {
            self.stripes = e.get(self.which).as_str() != "Empty";
        }
        self.update(e);
    }
}

pub(crate) fn filter_of(s: &str, current: Filter) -> Filter {
    match s {
        "nearest" => Filter::Nearest,
        "linear" => Filter::Linear,
        "mipmap" => Filter::Mipmap,
        _ => current,
    }
}

pub(crate) fn wrap_of(s: &str, current: Wrap) -> Wrap {
    match s {
        "repeat" => Wrap::Repeat,
        "mirrored repeat" => Wrap::MirroredRepeat,
        "clamp to edge" => Wrap::ClampToEdge,
        _ => current,
    }
}

pub(crate) fn hdr_format(hdr: bool) -> PixelFormat {
    // isFloatingPointTexture: PFORMATSTR_RGBA32F
    if hdr { PixelFormat::Rgba32F } else { PixelFormat::Rgba8 }
}

/// Writing a JavaScript number into a Uint8Array (ToUint8: truncate, modulo 256).
pub(crate) fn to_u8(x: f64) -> u8 {
    if !x.is_finite() {
        return 0;
    }
    (x.trunc().rem_euclid(256.0)) as u8
}

/// texture.initFromData with flip on (the CGL.Texture default): UNPACK_FLIP_Y_WEBGL reverses rows.
pub(crate) fn flip_rows<T: Copy>(data: &[T], row: usize) -> Vec<T> {
    data.chunks(row).rev().flatten().copied().collect()
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Texture_v2", texture_v2);
    r.insert("Ops.Gl.Texture_v3", texture_v3);
    r.insert("Ops.Gl.ValidTexture", valid_texture);
}
