//! The client side: the servers on this machine, and one server's current frame read back (diagnostics).

use crate::ffi::{self, Client};

/// Servers on this machine: (app name, server name, uuid).
pub fn list() -> Vec<(String, String, String)> {
    ffi::list()
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            Some((fields.next()?.to_string(), fields.next()?.to_string(), fields.next()?.to_string()))
        })
        .collect()
}

/// A connection to a Syphon server ("server name" or "app name/server name"; "" = the first one).
pub struct SyphonClient {
    client: Client,
}

impl SyphonClient {
    pub fn connect(name: &str) -> Option<SyphonClient> {
        Client::connect(name).map(|client| SyphonClient { client })
    }

    pub fn has_new_frame(&self) -> bool {
        self.client.has_new_frame()
    }

    /// The current frame read back on the CPU as RGBA, top row first (diagnostics; input will bind
    /// the surface as a texture instead).
    pub fn read_rgba(&self) -> Option<(u32, u32, Vec<u8>)> {
        let surface = self.client.surface()?;
        let (w, h) = (surface.width(), surface.height());
        let rgba = surface.read_locked(|bytes, stride| {
            let mut out = Vec::with_capacity(w * h * 4);
            for y in 0..h {
                let row = &bytes[y * stride..y * stride + w * 4];
                out.extend(row.chunks(4).flat_map(|bgra| [bgra[2], bgra[1], bgra[0], bgra[3]]));
            }
            out
        });
        surface.release();
        Some((w as u32, h as u32, rgba))
    }
}
