use crate::engine::{Builder, Engine, Op, PortId};
use crate::texture::{Filter, Wrap};
use super::image_file::{decode, resolve_asset, upload};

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
