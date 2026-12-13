//! Image file textures: Ops.Gl.Texture_v3 (current) and Ops.Gl.Texture_v2.
//! Files load synchronously when the File port changes; the browser loads asynchronously,
//! but the conformance protocol waits for loading to finish before the first frame.

use crate::engine::{Builder, Engine, Op, PortId};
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
    };
    let empty = b.e.cgl.empty_texture();
    b.e.set_texture(op.out, Some(empty));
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
    };
    let empty = b.e.cgl.empty_texture();
    b.e.set_texture(op.out, Some(empty));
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

/// An encoded image (PNG, JPEG, WebP) as an RGBA8 texture, uploaded like CGL.Texture.initTexture: GL's
/// first row is the bottom one, so images are flipped unless `flip` (UNPACK_FLIP_Y_WEBGL when !flip),
/// colours premultiplied with `premultiply` (UNPACK_PREMULTIPLY_ALPHA_WEBGL). Returns (texture, w, h).
pub fn image_texture(e: &mut Engine, bytes: &[u8], filter: Filter, wrap: Wrap, flip: bool, premultiply: bool) -> Result<(std::rc::Rc<Texture>, usize, usize), String> {
    let img = crate::image::decode(bytes)?;
    let (w, h) = (img.width as usize, img.height as usize);
    let mut data = img.data;
    if !flip {
        let row = w * 4;
        let mut flipped = vec![0u8; data.len()];
        for y in 0..h {
            flipped[y * row..(y + 1) * row].copy_from_slice(&data[(h - 1 - y) * row..(h - y) * row]);
        }
        data = flipped;
    }
    if premultiply {
        for px in data.chunks_mut(4) {
            let a = px[3] as u32;
            for c in &mut px[..3] {
                *c = ((*c as u32 * a + 127) / 255) as u8;
            }
        }
    }
    let tex = Texture::new(&e.cgl.gl, w as i32, h as i32, filter, wrap, PixelFormat::Rgba8, Some(&data));
    e.cgl.state.vao = 0;
    Ok((tex, w, h))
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
        let loaded = std::fs::read(&path).map_err(|err| err.to_string()).and_then(|b| image_texture(e, &b, filter, wrap, e.bool(self.flip), premultiply));
        let (tex, w, h) = match loaded {
            Ok(t) => t,
            Err(err) => {
                e.log.push(format!("texture {}: {}", name, err));
                return;
            }
        };
        e.set_num(self.width, w as f64);
        e.set_num(self.height, h as f64);
        e.set_num(self.ratio, w as f64 / h as f64);
        e.set_texture(self.out, Some(tex));
        e.set_num(self.loaded, 1.0);
        self.loaded_name = Some(name);
    }
}

impl Op for TextureFile {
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
