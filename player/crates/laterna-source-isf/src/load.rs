//! Loading a shader: its document parsed, the program linked, every sampler given a texture unit, the images read
//! and the audio input opened when an input wants it (live only).

use std::collections::HashMap;
use std::path::Path;

use laterna_base_gl::{self as gl, OffscreenGlContext};
use laterna_source::Env;

use crate::doc::{self, Doc, Kind};
use crate::glsl;
use crate::params::default_of;
use crate::texture::{find_image, image_file, texture, Tex};
use crate::Isf;

impl Isf {
    /// Loads `<dir>/<name>.fs` (and `<name>.vs` next to it) for the current context of `ctx`, rendering at its size; it
    /// hears the audio input only when `env` is live.
    pub fn load(ctx: &OffscreenGlContext, fs_path: &Path, env: Env) -> Result<Isf, String> {
        let src = std::fs::read_to_string(fs_path).map_err(|e| format!("{}: {}", fs_path.display(), e))?;
        let vs = std::fs::read_to_string(fs_path.with_extension("vs")).ok();
        let dir = fs_path.parent().unwrap_or(Path::new("."));
        Isf::from_source(ctx, &src, vs.as_deref(), dir, env)
    }

    /// From the shader's text; images resolve against `dir`.
    pub fn from_source(ctx: &OffscreenGlContext, src: &str, vs: Option<&str>, dir: &Path, env: Env) -> Result<Isf, String> {
        let g = ctx.gl;
        let doc = doc::parse(src)?;
        let mut log = vec![];
        let names = sampler_names(&doc);
        let program = g.program(&glsl::vertex(&doc, &names, vs), &glsl::fragment(&doc, &names))?;
        let mut images = HashMap::new();
        for (name, file) in &doc.imported {
            let image = if file.is_empty() { Tex::black(&g) } else { image_file(&g, &dir.join(file), &mut log) };
            images.insert(name.clone(), image);
        }
        let mut audio_wanted = false;
        for input in doc.inputs.iter().filter(|i| i.is_image()) {
            let image = match input.kind {
                Kind::Image => match find_image(dir, &input.name) {
                    Some(path) => image_file(&g, &path, &mut log),
                    None => Tex::black(&g),
                },
                _ => {
                    audio_wanted = true;
                    let default_samples = if input.kind == Kind::Audio { 512 } else { 256 };
                    let n = input.samples.unwrap_or(default_samples).clamp(16, 4096) as i32;
                    Tex { tex: texture(&g, n, 1, false, None), w: n }
                }
            };
            images.insert(input.name.clone(), image);
        }
        let units: HashMap<String, i32> = names.iter().enumerate().map(|(k, n)| (n.clone(), k as i32)).collect();
        let mut vao = 0;
        unsafe { (g.GenVertexArrays)(1, &mut vao) };
        let values = doc.inputs.iter().filter(|i| !i.is_image()).map(|i| (i.name.clone(), default_of(i))).collect();
        // opening the audio input takes a while: not while holding the GL turn
        let audio = if audio_wanted && env.sound_inputs { gl::without_turn(|| laterna_base_media::audio::input("Default")) } else { None };
        let note = (audio_wanted && audio.is_none()).then(|| "no audio input: audio inputs are silent".to_string());
        Ok(Isf {
            g,
            w: ctx.width,
            h: ctx.height,
            doc,
            program,
            vao,
            locs: HashMap::new(),
            units,
            values,
            fired: vec![],
            images,
            targets: vec![],
            frame_index: 0,
            last_time: None,
            audio,
            level: 1.0,
            analyser: Default::default(),
            followers: Default::default(),
            sound_follow: None,
            now: 0.0,
            log,
            note,
        })
    }
}

/// Every sampler, in the order of their texture units: image / audio inputs, imported images, pass targets.
fn sampler_names(doc: &Doc) -> Vec<String> {
    let mut names: Vec<String> = doc.inputs.iter().filter(|i| i.is_image()).map(|i| i.name.clone()).collect();
    names.extend(doc.imported.iter().map(|(n, _)| n.clone()));
    for pass in &doc.passes {
        if let Some(target) = &pass.target {
            if !names.contains(target) {
                names.push(target.clone());
            }
        }
    }
    names
}
