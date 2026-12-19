//! Ops.Gl.GLTF.GltfTexture

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::js::parse_float;
use super::current_scene::{Scene, current_scene};
use super::image_texture::image_texture;

/// An image of the current scene's BIN chunk (by image name, or bufferView index), loaded with
/// CGL.Texture.load: flipped unless "Flip", premultiplied with "Pre Multiplied Alpha". The browser
/// decodes it asynchronously (the reference renders load frames meanwhile); here it is synchronous.
struct GltfTexture {
    name: PortId,
    filter: PortId,
    wrap: PortId,
    flip: PortId,
    unpack_alpha: PortId,
    out: PortId,
    width: PortId,
    height: PortId,
    ty: PortId,
    found: PortId,
    /// cgl_wrap: WRAP_REPEAT (0) until the Wrap port changes; a saved default "clamp to edge" stays repeat
    wrap_mode: crate::texture::Wrap,
    has_tex: bool,
    scene: Option<Scene>,
}

pub fn gltf_texture(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let name = b.in_string("Name", "");
    let filter = b.in_string("Filter", "mipmap");
    let wrap = b.in_string("Wrap", "clamp to edge");
    b.in_string("Anisotropic", "0");
    let flip = b.in_bool("Flip", false);
    let unpack_alpha = b.in_bool("Pre Multiplied Alpha", false);
    Box::new(GltfTexture {
        name,
        filter,
        wrap,
        flip,
        unpack_alpha,
        out: b.out_texture("Texture"),
        width: b.out_number("Width"),
        height: b.out_number("Height"),
        ty: b.out_string("Type"),
        found: b.out_number("Found"),
        wrap_mode: crate::texture::Wrap::Repeat,
        has_tex: false,
        scene: None,
    })
}

impl Op for GltfTexture {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        use crate::texture::Wrap;
        if p == self.wrap {
            match &*e.get(self.wrap).as_str() {
                "repeat" => self.wrap_mode = Wrap::Repeat,
                "mirrored repeat" => self.wrap_mode = Wrap::MirroredRepeat,
                "clamp to edge" => self.wrap_mode = Wrap::ClampToEdge,
                _ => {}
            }
        }
        if p == self.wrap || p == self.filter || p == self.name || p == self.flip || p == self.unpack_alpha {
            self.has_tex = false;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        use crate::texture::Filter;
        let scene = current_scene();
        let same = match (&scene, &self.scene) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.has_tex = false;
        }
        if self.has_tex {
            return;
        }
        let Some(scene) = scene else { return };
        let g = scene.borrow();
        let Some(bin) = g.bin.clone() else { return };
        let Some(images) = g.raw_json.get("images").and_then(|v| v.as_array()) else { return };
        self.scene = Some(scene.clone());
        let name = e.get(self.name).as_str();
        let num: f64 = parse_float(&name);
        let img = images
            .iter()
            .filter(|im| im.get("name").and_then(|n| n.as_str()) == Some(&*name) || im.get("bufferView").and_then(|v| v.as_f64()) == Some(num))
            .last()
            .cloned();
        let Some(img) = img else {
            drop(g);
            let empty = e.cgl.empty_texture();
            self.has_tex = true;
            e.set_num(self.found, 0.0);
            e.set_num(self.width, empty.width as f64);
            e.set_num(self.height, empty.height as f64);
            e.set_texture(self.out, Some(empty));
            return;
        };
        let view = img.get("bufferView").and_then(|v| v.as_u64()).and_then(|i| g.raw_json.get("bufferViews")?.get(i as usize).cloned());
        drop(g);
        let Some(view) = view else { return };
        let off = view.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let len = view.get("byteLength").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let Some(bytes) = bin.get(off..off + len) else { return };
        let filter = match &*e.get(self.filter).as_str() {
            "nearest" => Filter::Nearest,
            "linear" => Filter::Linear,
            _ => Filter::Mipmap,
        };
        let (flip, premul) = (e.bool(self.flip), e.bool(self.unpack_alpha));
        match image_texture(e, bytes, filter, self.wrap_mode, flip, premul) {
            Ok((tex, w, h)) => {
                e.set_num(self.width, w as f64);
                e.set_num(self.height, h as f64);
                e.set(self.ty, Value::Str(img.get("mimeType").and_then(|m| m.as_str()).unwrap_or("").into()));
                e.set_texture(self.out, Some(tex));
                e.set_num(self.found, 1.0);
            }
            Err(err) => e.log.push(format!("GltfTexture {}: {}", name, err)),
        }
        self.has_tex = true;
    }
}

// Ops.Gl.GLTF.GltfTexture_v2
/// A texture the current (v5) scene loaded for its materials, by image name. `oldScene` is never set in
/// the JavaScript, so the lookup runs on every trigger.
struct GltfTextureV2 {
    name: PortId,
    out: PortId,
    found: PortId,
}

pub fn gltf_texture_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let name = b.in_string("Name", "");
    Box::new(GltfTextureV2 { name, out: b.out_texture("Texture"), found: b.out_number("Found") })
}

impl Op for GltfTextureV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(scene) = current_scene() else { return };
        let name = e.get(self.name).as_str();
        let hit = {
            let g = scene.borrow();
            let images = g.raw_json.get("images").and_then(|a| a.as_array());
            (0..g.textures.len()).find_map(|i| {
                let n = images.and_then(|a| a.get(i)).and_then(|im| im.get("name")).and_then(|n| n.as_str());
                if n == Some(&*name) { g.textures[i].clone() } else { None }
            })
        };
        match hit {
            Some(t) => {
                e.set_num(self.found, 1.0);
                e.set_texture(self.out, Some(t));
            }
            None => {
                e.set_num(self.found, 0.0);
                let empty = e.cgl.empty_texture();
                e.set_texture(self.out, Some(empty));
            }
        }
    }
}
