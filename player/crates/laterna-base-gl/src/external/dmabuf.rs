//! Linux: a plane of a dma-buf as a texture (EGL_EXT_image_dma_buf_import: an EGLImage on the buffer, bound to a
//! texture).

use std::ffi::{c_int, c_uint, c_void};

use super::{function, new_texture, Binding, Dpy, External, ExternalTexture, EGL_HEIGHT, EGL_NONE, EGL_WIDTH};
use crate::{GLenum, Gl};

const EGL_LINUX_DMA_BUF_EXT: c_uint = 0x3270;
const EGL_LINUX_DRM_FOURCC_EXT: c_int = 0x3271;
const EGL_DMA_BUF_PLANE0_FD_EXT: c_int = 0x3272;
const EGL_DMA_BUF_PLANE0_OFFSET_EXT: c_int = 0x3273;
const EGL_DMA_BUF_PLANE0_PITCH_EXT: c_int = 0x3274;
const EGL_DMA_BUF_PLANE0_MODIFIER_LO_EXT: c_int = 0x3443;
const EGL_DMA_BUF_PLANE0_MODIFIER_HI_EXT: c_int = 0x3444;

type CreateImage = unsafe extern "C" fn(Dpy, *mut c_void, c_uint, *mut c_void, *const c_int) -> *mut c_void;
type DestroyImage = unsafe extern "C" fn(Dpy, *mut c_void) -> c_uint;
type ImageTargetTexture = unsafe extern "C" fn(GLenum, *mut c_void);

/// One plane of a dma-buf, as a DRM PRIME export describes it.
#[derive(Clone, Copy, Debug)]
pub struct DmaBufPlane {
    pub fd: i32,
    /// DRM fourcc of this plane alone (R8, GR88, R16, GR1616, …)
    pub fourcc: u32,
    pub width: i32,
    pub height: i32,
    pub offset: u32,
    pub pitch: u32,
    /// the buffer's layout modifier; None: linear or not known
    pub modifier: Option<u64>,
}

/// The EGL functions to import dma-bufs.
#[derive(Clone, Copy)]
pub(super) struct DmaBufFns {
    create: CreateImage,
    pub(super) destroy: DestroyImage,
    target_texture: ImageTargetTexture,
    /// the display takes layout modifiers
    modifiers: bool,
}

pub(super) unsafe fn dmabuf_fns(modifiers: bool) -> Option<DmaBufFns> {
    Some(DmaBufFns {
        create: function("eglCreateImageKHR")?,
        destroy: function("eglDestroyImageKHR")?,
        target_texture: function("glEGLImageTargetTexture2DOES")?,
        modifiers,
    })
}

impl External {
    /// dma-buf planes can be imported
    pub fn dmabuf(&self) -> bool {
        self.dmabuf.is_some()
    }

    /// One plane of a dma-buf as a TEXTURE_2D.
    ///
    /// # Safety
    /// `plane.fd` stays open while the texture exists; a context of this display is current.
    pub unsafe fn import_dmabuf(&self, g: &Gl, plane: &DmaBufPlane) -> Result<ExternalTexture, String> {
        let fns = self.dmabuf.ok_or("EGL_EXT_image_dma_buf_import is missing")?;
        let mut attrs = vec![
            EGL_WIDTH, plane.width,
            EGL_HEIGHT, plane.height,
            EGL_LINUX_DRM_FOURCC_EXT, plane.fourcc as c_int,
            EGL_DMA_BUF_PLANE0_FD_EXT, plane.fd,
            EGL_DMA_BUF_PLANE0_OFFSET_EXT, plane.offset as c_int,
            EGL_DMA_BUF_PLANE0_PITCH_EXT, plane.pitch as c_int,
        ];
        if let (Some(m), true) = (plane.modifier, fns.modifiers) {
            let (low, high) = ((m & 0xffff_ffff) as u32 as c_int, (m >> 32) as u32 as c_int);
            attrs.extend([EGL_DMA_BUF_PLANE0_MODIFIER_LO_EXT, low, EGL_DMA_BUF_PLANE0_MODIFIER_HI_EXT, high]);
        }
        attrs.push(EGL_NONE);
        let image = (fns.create)(self.dpy, std::ptr::null_mut(), EGL_LINUX_DMA_BUF_EXT, std::ptr::null_mut(), attrs.as_ptr());
        if image.is_null() {
            return Err(format!("eglCreateImageKHR (dma-buf {:?}) failed ({})", fourcc_name(plane.fourcc), self.egl_error()));
        }
        let tex = new_texture(g, crate::TEXTURE_2D);
        for _ in 0..16 {
            if (g.GetError)() == 0 {
                break;
            }
        }
        (fns.target_texture)(crate::TEXTURE_2D, image);
        (g.BindTexture)(crate::TEXTURE_2D, 0);
        if (g.GetError)() != 0 {
            (g.DeleteTextures)(1, &tex);
            (fns.destroy)(self.dpy, image);
            return Err("glEGLImageTargetTexture2DOES failed".into());
        }
        Ok(ExternalTexture { tex, target: crate::TEXTURE_2D, binding: Binding::Image(image), egl: *self })
    }
}

/// "R8  ", "GR88": a fourcc as its four characters.
fn fourcc_name(f: u32) -> String {
    f.to_le_bytes().iter().map(|&b| b as char).collect()
}
