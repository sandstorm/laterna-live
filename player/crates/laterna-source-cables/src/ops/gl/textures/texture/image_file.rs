//! Image files as textures: the file a patch names, decoded and uploaded as CGL.Texture does.

use std::path::PathBuf;
use crate::engine::Engine;
use crate::texture::{Filter, PixelFormat, Texture, Wrap};

/// patch.getFilePath + the engine's assets directory.
/// An absolute path to an existing file is taken as it is (an image outside the patch's folder).
pub fn resolve_asset(e: &Engine, name: &str) -> Option<PathBuf> {
    let base = e.assets_dir.as_ref()?;
    let abs = std::path::Path::new(name);
    if abs.is_absolute() && abs.is_file() {
        return Some(abs.to_path_buf());
    }
    let clean = name.split('?').next().unwrap_or(name).trim_start_matches('/');
    let mut candidates = vec![base.join(clean)];
    // "/assets/<project>/x.png" with the assets directory the folder served as /assets/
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
