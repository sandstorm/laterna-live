//! Outputs that keep every frame they get in memory, by their route's Syphon name.

use std::collections::HashMap;

use laterna_base_gl::{GLuint, OffscreenGlContext};
use laterna_core::ports::{Output, OutputError};
use laterna_core::show::route::{Route, Sink};
use parking_lot::Mutex;

/// Frames the recording outputs got, by the Syphon name in their route: frame index, RGBA rows.
static RECORDED: Mutex<Option<HashMap<String, Vec<(u64, Vec<u8>)>>>> = Mutex::new(None);

/// Keeps the frames of a `Sink::Syphon` route in memory (`recorded`).
struct Recorder {
    name: String,
}

impl Output for Recorder {
    fn present(&mut self, gl: &OffscreenGlContext, src: GLuint, index: u64) -> Result<(), OutputError> {
        let rgba = gl.read_rgba_from(src);
        RECORDED.lock().get_or_insert_default().entry(self.name.clone()).or_default().push((index, rgba));
        Ok(())
    }
}

/// Opens `Sink::Syphon` routes as outputs that keep their frames in memory; other sinks do not open.
pub fn recording_outputs(routes: &[Route]) -> Result<Vec<Box<dyn Output>>, OutputError> {
    let open = |route: &Route| match &route.sink {
        Sink::Syphon(name) => Ok(Box::new(Recorder { name: name.clone() }) as Box<dyn Output>),
        _ => Err(OutputError::GiveUp("test: recording outputs only".into())),
    };
    routes.iter().map(open).collect()
}

/// The frames recorded under `name` so far: index, RGBA rows.
pub fn recorded(name: &str) -> Vec<(u64, Vec<u8>)> {
    RECORDED.lock().as_ref().and_then(|recorded| recorded.get(name).cloned()).unwrap_or_default()
}
