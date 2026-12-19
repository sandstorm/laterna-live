//! The GPU decoder's memory bound as textures without a copy: an IOSurface's planes on macOS (kept per surface, as
//! the decoder cycles through a few), dma-buf planes imported on Linux (deleted once the GPU is done with them).

use laterna_base_gl::external::ExternalTexture;
use laterna_base_gl::{self as gl, GLenum};

use super::Drawer;
use crate::video::hw::Surface;
#[cfg(target_os = "macos")]
use crate::video::hw::Retained;

/// An IOSurface's planes bound as textures, kept while the decoder may hand the surface out again
#[cfg(target_os = "macos")]
pub(super) struct Bound {
    id: u32,
    _surface: Retained,
    pub(super) textures: Vec<ExternalTexture>,
    /// per plane: texels wide and high, GL format and type
    shape: Vec<(i32, i32, u32, u32)>,
}

/// IOSurface textures kept per surface: the decoder cycles through a few
#[cfg(target_os = "macos")]
const BOUND_SURFACES: usize = 16;

impl Drawer {
    /// Binds the surface's planes to texture units 0.. ; the texture target, and textures to delete once the GPU is
    /// done (dma-buf). None: they cannot be bound.
    #[cfg(target_os = "macos")]
    pub(super) fn bind(&mut self, s: Surface) -> Option<(GLenum, Vec<ExternalTexture>)> {
        let Surface::IoSurface { surface, id, planes } = s;
        let target = self.external.iosurface_target()?;
        let g = self.gl;
        let at = self.bound.iter().position(|b| b.id == id && b.shape == planes);
        let entry = match at {
            Some(i) => self.bound.remove(i).unwrap(),
            None => {
                let mut textures = vec![];
                for (i, &(w, h, format, ty)) in planes.iter().enumerate() {
                    match unsafe { self.external.bind_iosurface(&g, surface, i as u32, w, h, format, ty) } {
                        Ok(t) => textures.push(t),
                        Err(e) => {
                            self.failed(&e);
                            textures.into_iter().for_each(|t: ExternalTexture| t.delete(&g));
                            return None;
                        }
                    }
                }
                Bound { id, _surface: Retained::new(surface), textures, shape: planes }
            }
        };
        unsafe {
            for (i, t) in entry.textures.iter().enumerate() {
                (g.ActiveTexture)(gl::TEXTURE0 + i as GLenum);
                (g.BindTexture)(t.target, t.tex);
            }
        }
        // most recently used last; the oldest goes
        self.bound.push_back(entry);
        while self.bound.len() > BOUND_SURFACES {
            let old = self.bound.pop_front().unwrap();
            old.textures.into_iter().for_each(|t| t.delete(&g));
        }
        Some((target, vec![]))
    }

    #[cfg(target_os = "linux")]
    pub(super) fn bind(&mut self, s: Surface) -> Option<(GLenum, Vec<ExternalTexture>)> {
        let Surface::DmaBuf(planes) = s;
        let g = self.gl;
        let mut textures = vec![];
        for p in &planes {
            match unsafe { self.external.import_dmabuf(&g, p) } {
                Ok(t) => textures.push(t),
                Err(e) => {
                    self.failed(&e);
                    textures.into_iter().for_each(|t: ExternalTexture| t.delete(&g));
                    return None;
                }
            }
        }
        unsafe {
            for (i, t) in textures.iter().enumerate() {
                (g.ActiveTexture)(gl::TEXTURE0 + i as GLenum);
                (g.BindTexture)(t.target, t.tex);
            }
        }
        Some((gl::TEXTURE_2D, textures))
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    pub(super) fn bind(&mut self, s: Surface) -> Option<(GLenum, Vec<ExternalTexture>)> {
        match s {}
    }

    pub(super) fn failed(&mut self, e: &str) {
        if !self.bind_failed {
            eprintln!("video: binding the decoder's memory failed, copying instead: {e}");
        }
        self.bind_failed = true;
    }
}
