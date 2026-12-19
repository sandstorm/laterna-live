//! Textures the shader samples: made empty, from an image file (bottom row first, as ISF samples it), or black.

use std::path::{Path, PathBuf};

use laterna_base_gl::{self as gl, GLuint, Gl};

/// A texture the shader samples.
pub(crate) struct Tex {
    pub(crate) tex: GLuint,
    pub(crate) w: i32,
}

impl Tex {
    /// One black pixel: what an image input without a file shows.
    pub(crate) fn black(g: &Gl) -> Tex {
        Tex { tex: texture(g, 1, 1, false, Some(&[0, 0, 0, 255])), w: 1 }
    }
}

/// A texture with linear filtering, edges clamped; `data` RGBA8 bottom row first (or None).
pub(crate) fn texture(g: &Gl, w: i32, h: i32, float: bool, data: Option<&[u8]>) -> GLuint {
    let parameters = [
        (gl::TEXTURE_MIN_FILTER, gl::LINEAR),
        (gl::TEXTURE_MAG_FILTER, gl::LINEAR),
        (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE),
        (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE),
    ];
    unsafe {
        let mut t = 0;
        (g.GenTextures)(1, &mut t);
        (g.BindTexture)(gl::TEXTURE_2D, t);
        if float {
            (g.TexImage2D)(gl::TEXTURE_2D, 0, gl::RGBA16F as i32, w, h, 0, gl::RGBA, gl::HALF_FLOAT, std::ptr::null());
        } else {
            let p = data.map_or(std::ptr::null(), |d| d.as_ptr() as *const _);
            (g.TexImage2D)(gl::TEXTURE_2D, 0, gl::RGBA8 as i32, w, h, 0, gl::RGBA, gl::UNSIGNED_BYTE, p);
        }
        for (p, v) in parameters {
            (g.TexParameteri)(gl::TEXTURE_2D, p, v);
        }
        t
    }
}

/// An image file as a texture (bottom row first, as ISF samples it); a missing or unreadable file: black, logged.
pub(crate) fn image_file(g: &Gl, path: &Path, log: &mut Vec<String>) -> Tex {
    // decoding takes a while: not while holding the GL turn
    let decoded = gl::without_turn(|| {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        laterna_base_media::image::decode(&bytes)
    });
    match decoded {
        Ok(i) => {
            let row = i.width as usize * 4;
            let mut flipped = Vec::with_capacity(i.data.len());
            for r in (0..i.height as usize).rev() {
                flipped.extend_from_slice(&i.data[r * row..(r + 1) * row]);
            }
            Tex { tex: texture(g, i.width as i32, i.height as i32, false, Some(&flipped)), w: i.width as i32 }
        }
        Err(e) => {
            log.push(format!("{}: {} (black instead)", path.display(), e));
            Tex::black(g)
        }
    }
}

/// A file in `dir` named `name` with an image extension.
pub(crate) fn find_image(dir: &Path, name: &str) -> Option<PathBuf> {
    ["png", "jpg", "jpeg", "webp"].iter().map(|x| dir.join(format!("{}.{}", name, x))).find(|p| p.is_file())
}
