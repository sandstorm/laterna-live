//! What each output of an ME gets: a feed (program, clean, the keys, one key), with or without FTB, at a trim. Outputs
//! with the same feed, FTB and trim share one framebuffer; the program with FTB, untrimmed, is the context's own. Every
//! feed is composed from the same layers: program = PGM * (1 - mix) + PVW * mix, the keys over it, then FTB (where the
//! feed has it), then the ME's brightness times the output's trim.

use std::collections::HashMap;

use laterna_base_gl::{GLuint, Gl, RenderTarget};
use laterna_core::show::routing::route::{Feed, Route, Shown};
use laterna_core::show::settings::FadesWithFtb;

use crate::render::mixer::Mixer;

/// A feed as outputs take it: what (feed), whether it fades with FTB, its trim in TRIM_STEPS.
pub type FeedKey = (Feed, FadesWithFtb, u16);

/// A picture over the program at `level` (0..1), in the place of DSK `dsk`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct KeyLayer {
    pub dsk: usize,
    pub texture: GLuint,
    pub level: f32,
}

/// trim steps: 1/1000
const TRIM_STEPS: u16 = 1000;

/// The feed an output of an ME takes.
pub fn feed_key(r: &Route) -> FeedKey {
    let (feed, ftb) = match &r.shows {
        Shown::Me { feed, ftb, .. } => (*feed, *ftb),
        // (an ME has no such output: it is the multiview thread's)
        Shown::Multiview => (Feed::Program, FadesWithFtb(true)),
    };
    (feed, ftb, (r.trim.get() * f32::from(TRIM_STEPS)).round() as u16)
}

/// The program feed with FTB, untrimmed: it lives in the context's framebuffer (and in one here when an output shows a
/// section of it: only a texture can be cut).
pub const PROGRAM: FeedKey = (Feed::Program, FadesWithFtb(true), TRIM_STEPS);

/// `r` takes a feed that is composed here.
fn needs_target(r: &Route) -> bool {
    feed_key(r) != PROGRAM || r.section.is_some()
}

/// The feeds besides the context's, made when an output needs one.
#[derive(Default)]
pub struct Feeds {
    targets: HashMap<FeedKey, RenderTarget>,
}

impl Feeds {
    /// The framebuffers of the feeds `routes` take, made when first taken.
    pub fn make<'a>(&mut self, g: &Gl, routes: impl Iterator<Item = &'a Route>, (w, h): (i32, i32)) -> Result<(), String> {
        for k in routes.filter(|route| needs_target(route)).map(feed_key) {
            if !self.targets.contains_key(&k) {
                self.targets.insert(k, RenderTarget::new(g, w, h)?);
            }
        }
        Ok(())
    }

    /// Lets go of the framebuffers of the feeds none of `routes` takes any more.
    pub fn drop_unused<'a>(&mut self, g: &Gl, routes: impl Iterator<Item = &'a Route>) {
        let used: Vec<FeedKey> = routes.filter(|route| needs_target(route)).map(feed_key).collect();
        for k in self.targets.keys().copied().filter(|k| !used.contains(k)).collect::<Vec<_>>() {
            if let Some(t) = self.targets.remove(&k) {
                t.delete(g);
            }
        }
    }

    /// The framebuffer that holds a feed (`program`: the context's).
    pub fn fbo(&self, k: FeedKey, program: GLuint) -> GLuint {
        if k == PROGRAM {
            program
        } else {
            self.targets.get(&k).map(|t| t.fbo).unwrap_or(program)
        }
    }

    /// The feed `route` takes, as a texture (none: it is only the context's framebuffer).
    pub fn texture(&self, route: &Route) -> Option<GLuint> {
        self.targets.get(&feed_key(route)).map(|target| target.texture)
    }

    /// The program feed into `fbo`, before the brightness. `mix`: the PGM/PVW layers, `keys`: the layers
    /// over them, both before FTB; `keep` = 1 - FTB.
    #[allow(clippy::too_many_arguments)]
    pub fn compose_program(&self, mixer: &Mixer, g: &Gl, fbo: GLuint, size: (i32, i32), keep: f32, mix: &[(GLuint, f32)], keys: &[KeyLayer]) {
        compose(mixer, g, fbo, size, Feed::Program, keep, mix, keys);
    }

    /// The program dimmed, and every other feed composed and dimmed.
    #[allow(clippy::too_many_arguments)]
    pub fn finish(&self, mixer: &Mixer, g: &Gl, program: GLuint, size: (i32, i32), keep: f32, brightness: f64, mix: &[(GLuint, f32)], keys: &[KeyLayer]) {
        dim(mixer, g, program, size, brightness);
        for (&(feed, ftb, trim), t) in &self.targets {
            compose(mixer, g, t.fbo, size, feed, if ftb.0 { keep } else { 1.0 }, mix, keys);
            dim(mixer, g, t.fbo, size, brightness * trim as f64 / TRIM_STEPS as f64);
        }
    }

    pub fn delete(&mut self, g: &Gl) {
        for (_, t) in self.targets.drain() {
            t.delete(g);
        }
    }
}

/// The layers of a feed, scaled by `keep`.
pub fn layers_of(feed: Feed, keep: f32, mix: &[(GLuint, f32)], keys: &[KeyLayer]) -> (Vec<(GLuint, f32)>, Vec<(GLuint, f32)>) {
    let base = match feed {
        Feed::Program | Feed::Clean => mix.iter().map(|&(t, a)| (t, a * keep)).collect(),
        Feed::Dsk(_) | Feed::Dsks => vec![],
    };
    let over = keys
        .iter()
        .filter(|key| match feed {
            Feed::Program | Feed::Dsks => true,
            Feed::Dsk(dsk) => key.dsk == dsk.index(),
            Feed::Clean => false,
        })
        .map(|key| (key.texture, key.level * keep))
        .collect();
    (base, over)
}

#[allow(clippy::too_many_arguments)]
fn compose(mixer: &Mixer, g: &Gl, fbo: GLuint, (w, h): (i32, i32), feed: Feed, keep: f32, mix: &[(GLuint, f32)], keys: &[KeyLayer]) {
    let (base, over) = layers_of(feed, keep, mix, keys);
    mixer.weighted_sum(g, fbo, w, h, &base);
    mixer.over(g, fbo, w, h, &over);
}

/// Darkens a feed's framebuffer (colour only), unless the factor is 1.
fn dim(mixer: &Mixer, g: &Gl, fbo: GLuint, (w, h): (i32, i32), factor: f64) {
    if factor < 0.999 {
        mixer.dim(g, fbo, w, h, factor.max(0.0) as f32);
    }
}

#[cfg(test)]
mod tests {
    use laterna_show_mixing::Brightness;

    use super::*;

    /// Outputs with the same feed, FTB and trim share a framebuffer; the program with FTB, untrimmed, is the
    /// context's own.
    #[test]
    fn feed_keys_by_trim() {
        let r = |trim: f32| Route { trim: Brightness::new(trim), ..Route::program(laterna_core::show::routing::route::Sink::Syphon("x".into()), &"A".into()) };
        assert_eq!(feed_key(&r(1.0)), PROGRAM);
        assert_eq!(feed_key(&r(0.5)), (Feed::Program, FadesWithFtb(true), 500));
        assert_eq!(feed_key(&r(0.5004)), feed_key(&r(0.5)), "steps of 1/1000");
        assert_eq!(feed_key(&r(2.0)), PROGRAM, "clamped");
    }

    #[test]
    fn each_feed_its_layers() {
        let (mix, keys) = ([(1, 0.75), (2, 0.25)], [KeyLayer { dsk: 0, texture: 3, level: 1.0 }, KeyLayer { dsk: 2, texture: 5, level: 0.5 }]);
        assert_eq!(layers_of(Feed::Program, 0.5, &mix, &keys), (vec![(1, 0.375), (2, 0.125)], vec![(3, 0.5), (5, 0.25)]));
        assert_eq!(layers_of(Feed::Clean, 1.0, &mix, &keys), (mix.to_vec(), vec![]));
        assert_eq!(layers_of(Feed::Dsks, 1.0, &mix, &keys), (vec![], vec![(3, 1.0), (5, 0.5)]));
        assert_eq!(layers_of(Feed::Dsk(laterna_show_types::ids::DskId(2)), 1.0, &mix, &keys), (vec![], vec![(5, 0.5)]));
    }
}
