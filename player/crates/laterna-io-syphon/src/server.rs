//! `SyphonServer`: every frame published to Syphon clients, as laterna-core's `Output`.

use laterna_base_gl::{OffscreenGlContext, Picture, Rows};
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

    fn present(&mut self, ctx: &OffscreenGlContext, picture: &Picture, _index: u64) -> Result<(), OutputError> {
        // nobody watching: no copy, no wait for the GPU (a client that connects gets the next frame)
        if !self.has_clients() {
            return Ok(());
        }
        let (width, height) = picture.size();
        let resized = self.bound.as_ref().is_none_or(|b| (b.width, b.height) != (width, height));
        if resized {
            self.close(ctx);
            let surface = self.server.surface(width as usize, height as usize);
            let surface = surface.ok_or_else(|| OutputError::Reopen("Syphon: could not create the IOSurface".into()))?;
            self.bound = Some(BoundSurface::new(ctx, surface).map_err(OutputError::Reopen)?);
        }
        let bound = self.bound.as_ref().unwrap();
        ctx.gl.show_picture(picture, bound.fbo, (width, height), Rows::TopDown);
        ctx.bind_default();
        // the picture must have landed in the IOSurface before clients are told about the frame
        unsafe { (ctx.gl.Finish)() };
        self.server.publish();
        Ok(())
    }
}
