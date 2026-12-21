//! `Isf`: one loaded shader with its GL objects, the inputs' values and the passes' buffers; freed when dropped.

use std::collections::HashMap;
use std::sync::Arc;

use laterna_base_gl::{GLint, GLuint, Gl};
use laterna_base_media::audio::AudioIn;
use laterna_source::ParamValue;

use crate::doc::Doc;
use crate::target::Target;
use crate::texture::Tex;

/// An ISF shader as a `Source` (load.rs makes it, frame.rs draws it).
pub struct Isf {
    pub(crate) g: Gl,
    /// the render size (the context's)
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) doc: Doc,
    pub(crate) program: GLuint,
    pub(crate) vao: GLuint,
    /// uniform locations by name, looked up once
    pub(crate) locs: HashMap<String, GLint>,
    /// sampler name -> texture unit
    pub(crate) units: HashMap<String, i32>,
    /// the inputs' values
    pub(crate) values: HashMap<String, ParamValue>,
    /// events fired, true for the next frame
    pub(crate) fired: Vec<String>,
    pub(crate) images: HashMap<String, Tex>,
    pub(crate) targets: Vec<Target>,
    pub(crate) frame_index: i32,
    pub(crate) last_time: Option<f64>,
    pub(crate) audio: Option<Arc<AudioIn>>,
    /// how strongly the audio input is heard (1: as it is)
    pub(crate) level: f32,
    pub(crate) analyser: laterna_algo_audio_spectrum::Analyser,
    /// live: each spectrum as the show's attack and release follow it, by its input's name
    pub(crate) followers: std::collections::HashMap<String, laterna_algo_audio_spectrum::Follower>,
    pub(crate) sound_follow: Option<laterna_source::SoundFollow>,
    /// seconds of the frame being drawn
    pub(crate) now: f64,
    pub(crate) log: Vec<String>,
    pub(crate) note: Option<String>,
}

impl Isf {
    /// Frees the program, the vertex array, the images and the targets.
    fn delete(&mut self) {
        let g = &self.g;
        unsafe {
            (g.DeleteProgram)(self.program);
            (g.DeleteVertexArrays)(1, &self.vao);
            for t in self.images.values() {
                (g.DeleteTextures)(1, &t.tex);
            }
        }
        for target in self.targets.drain(..) {
            target.delete(g);
        }
        self.images.clear();
    }
}

impl Drop for Isf {
    fn drop(&mut self) {
        self.delete();
    }
}
