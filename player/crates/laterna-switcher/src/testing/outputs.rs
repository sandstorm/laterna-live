//! Outputs that keep every frame they get in memory, by the Syphon name or the DeckLink spec of their route.

use std::collections::HashMap;

use laterna_base_gl::{self as gl, Area, FixedSize, OffscreenGlContext, Picture};
use laterna_core::ports::{Output, OutputError};
use laterna_core::show::routing::route::{Route, Sink};
use parking_lot::Mutex;

/// The one size a recording DeckLink output takes, as a card's video mode has one.
pub const CARD_SIZE: (i32, i32) = (64, 36);

/// Frames the recording outputs got, by the name in their route: frame index, RGBA rows (the bottom one first).
static RECORDED: Mutex<Option<HashMap<String, Vec<(u64, Vec<u8>)>>>> = Mutex::new(None);

/// Keeps the frames of a route in memory (`recorded`).
struct Recorder {
    name: String,
    /// a card: every picture is scaled to CARD_SIZE
    card: Option<FixedSize>,
}

impl Output for Recorder {
    fn present(&mut self, ctx: &OffscreenGlContext, picture: &Picture, index: u64) -> Result<(), OutputError> {
        let g = &ctx.gl;
        let sent = match &mut self.card {
            Some(scaler) => Picture::whole(scaler.fbo(g, picture, CARD_SIZE)?, CARD_SIZE),
            None => *picture,
        };
        let Area { x, y, width, height } = sent.area;
        unsafe { (g.BindFramebuffer)(gl::FRAMEBUFFER, sent.fbo) };
        let rgba = g.read_pixels([x, y, width, height]);
        unsafe { (g.BindFramebuffer)(gl::FRAMEBUFFER, ctx.fbo) };
        RECORDED.lock().get_or_insert_default().entry(self.name.clone()).or_default().push((index, rgba));
        Ok(())
    }

    fn close(&mut self, ctx: &OffscreenGlContext) {
        if let Some(scaler) = &mut self.card {
            scaler.delete(&ctx.gl);
        }
    }

    fn size(&self) -> Option<(i32, i32)> {
        self.card.is_some().then_some(CARD_SIZE)
    }
}

/// Opens Syphon and DeckLink routes as outputs that keep their frames in memory; windows do not open.
pub fn recording_outputs(routes: &[Route]) -> Result<Vec<Box<dyn Output>>, OutputError> {
    let open = |route: &Route| match &route.sink {
        Sink::Syphon(name) => Ok(Box::new(Recorder { name: name.0.clone(), card: None }) as Box<dyn Output>),
        Sink::DeckLink(spec) => Ok(Box::new(Recorder { name: spec.to_string(), card: Some(FixedSize::default()) }) as Box<dyn Output>),
        Sink::Window(_) => Err(OutputError::GiveUp("test: a window is not an output of this factory".into())),
    };
    routes.iter().map(open).collect()
}

/// The frames recorded under `name` so far: index, RGBA rows.
pub fn recorded(name: &str) -> Vec<(u64, Vec<u8>)> {
    RECORDED.lock().as_ref().and_then(|recorded| recorded.get(name).cloned()).unwrap_or_default()
}
