//! `SyphonServer`: every frame published to Syphon clients, as laterna-core's `Output`.

use laterna_base_gl::{self as gl, GLenum, GLuint, OffscreenGlContext};
use laterna_core::ports::{Output, OutputError};

use crate::bound_surface::BoundSurface;
use crate::ffi::Server;

/// Publishes every frame as a Syphon server of the given name.
pub struct SyphonServer {
    server: Server,
    /// the surface clients read, made at the frame's size on the first frame someone watches
    bound: Option<BoundSurface>,
}

impl SyphonServer {
    pub fn new(name: &str) -> Result<SyphonServer, String> {
        if name.contains('\0') {
            return Err("bad Syphon server name".into());
        }
        let server = Server::new(name).ok_or_else(|| format!("could not start Syphon server \"{}\"", name))?;
        Ok(SyphonServer { server, bound: None })
    }

    pub fn has_clients(&self) -> bool {
        self.server.has_clients()
    }
}

impl Output for SyphonServer {
    fn close(&mut self, ctx: &OffscreenGlContext) {
        if let Some(bound) = self.bound.take() {
            bound.release(ctx);
        }
    }

    fn present(&mut self, ctx: &OffscreenGlContext, src: GLuint, _index: u64) -> Result<(), OutputError> {
        // nobody watching: no copy, no wait for the GPU (a client that connects gets the next frame)
        if !self.has_clients() {
            return Ok(());
        }
        let resized = self.bound.as_ref().is_none_or(|b| b.width != ctx.width || b.height != ctx.height);
        if resized {
            self.close(ctx);
            let surface = self.server.surface(ctx.width as usize, ctx.height as usize);
            let surface = surface.ok_or_else(|| OutputError::Reopen("Syphon: could not create the IOSurface".into()))?;
            self.bound = Some(BoundSurface::new(ctx, surface).map_err(OutputError::Reopen)?);
        }
        let bound = self.bound.as_ref().unwrap();
        let (w, h) = (ctx.width, ctx.height);
        unsafe {
            let g = &ctx.gl;
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, src);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, bound.fbo);
            // flipped: GL's rows go bottom up, the IOSurface's top down
            (g.BlitFramebuffer)(0, 0, w, h, 0, h, w, 0, gl::COLOR_BUFFER_BIT, gl::NEAREST as GLenum);
            ctx.bind_default();
            // the blit must have landed in the IOSurface before clients are told about the frame
            (g.Finish)();
        }
        self.server.publish();
        Ok(())
    }
}
