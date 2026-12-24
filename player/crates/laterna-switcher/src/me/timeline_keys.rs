//! The keys of a timeline: while it is on program, a DSK it has a track for shows that track instead of the operator's
//! scene, which is there again once the timeline leaves. A take mixes them like the backgrounds.

use std::sync::Arc;

use laterna_base_gl::GLuint;
use laterna_show_types::ids::{DskId, SceneId};
use laterna_show_timeline::TrackTarget;

use crate::source::registry::SourceRequest;
use crate::source::SourceThread;
use super::feeds::KeyLayer;
use super::me::{Me, Textures};

/// A timeline's track for DSK `dsk`, running because the timeline is on program or preview.
pub(super) struct TimelineKey {
    pub(super) dsk: usize,
    pub(super) source: Arc<SourceThread>,
}

/// How much of a DSK each one has, 0..1: the program's timeline, the preview's, the operator.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Shares {
    program: f64,
    preview: f64,
    operator: f64,
}

/// `program`, `preview`: whether the scene there is a timeline with a track for the DSK; `mix`: how far the transition is
/// (0: none).
fn shares(program: bool, preview: bool, mix: f64) -> Shares {
    let program = if program { 1.0 - mix } else { 0.0 };
    let preview = if preview { mix } else { 0.0 };
    Shares { program, preview, operator: 1.0 - program - preview }
}

impl Me {
    /// The tracks of the timelines on program and preview, once a frame: new ones start, others end.
    pub(super) fn follow_timeline_keys(&mut self) {
        let mut wanted: Vec<(SceneId, usize)> = vec![];
        let timelines = self.show.reads.timelines.get();
        for scene in [&self.program.pgm, &self.program.pvw].into_iter().flatten().map(|source| &source.name) {
            let Some(live) = timelines.get(scene) else { continue };
            for dsk in 0..self.dsks.len() {
                let has_clips = live.timeline.track(&self.dsk_target(dsk)).is_some_and(|track| !track.clips.is_empty());
                if has_clips && !wanted.iter().any(|(other, k)| other == scene && *k == dsk) {
                    wanted.push((scene.clone(), dsk));
                }
            }
        }
        self.timeline_keys.retain(|key| wanted.iter().any(|(scene, dsk)| *scene == key.source.name && *dsk == key.dsk));
        for (name, dsk) in wanted {
            if self.timeline_keys.iter().any(|key| key.source.name == name && key.dsk == dsk) {
                continue;
            }
            let Some(index) = self.index_of(&name) else { continue };
            let scene = &self.show.scenes[index];
            let request = SourceRequest { scene, size: (self.width, self.height), scale: self.show.per_frame.scale(&name), target: self.dsk_target(dsk), fresh: false, held: false, own: false };
            match self.show.reads.sources.source(request, self.gl.share_group()) {
                Ok(source) => self.timeline_keys.push(TimelineKey { dsk, source }),
                Err(e) => log::warn!("{}: KEY {} of {}: {}", self.name, dsk + 1, name, e),
            }
        }
    }

    fn dsk_target(&self, dsk: usize) -> TrackTarget {
        TrackTarget { me: self.name.clone(), dsk: Some(DskId(dsk as u8)) }
    }

    /// The timeline key for DSK `dsk` of the scene on program (`program`) or on preview: its place in `timeline_keys`.
    fn timeline_key(&self, program: bool, dsk: usize) -> Option<usize> {
        let shown = if program { &self.program.pgm } else { &self.program.pvw };
        let name = &shown.as_ref()?.name;
        self.timeline_keys.iter().position(|key| key.dsk == dsk && key.source.name == *name)
    }

    /// The layers over the program; `mix`: how far the transition is.
    pub(super) fn key_layers(&self, mix: f64, textures: &Textures) -> Vec<KeyLayer> {
        let mix = if self.program.transition.busy() { mix } else { 0.0 };
        let operator = |dsk: usize| self.dsks[dsk].state.level();
        self.layers(textures, operator, |program, preview| shares(program, preview, mix))
    }

    /// The layers over the preview: what the next take shows, the operator's keys that stay on and the tied ones switched.
    pub(super) fn key_layers_after_take(&self, textures: &Textures) -> Vec<(GLuint, f32)> {
        let operator = |dsk: usize| if self.dsks[dsk].state.on() != self.dsks[dsk].state.tie() { 1.0 } else { 0.0 };
        self.layers(textures, operator, |_, preview| shares(false, preview, 1.0)).iter().map(|layer| (layer.texture, layer.level)).collect()
    }

    fn layers(&self, textures: &Textures, operator: impl Fn(usize) -> f64, shares: impl Fn(bool, bool) -> Shares) -> Vec<KeyLayer> {
        let mut layers = vec![];
        for dsk in 0..self.dsks.len() {
            let (program, preview) = (self.timeline_key(true, dsk), self.timeline_key(false, dsk));
            let shares = shares(program.is_some(), preview.is_some());
            let mut add = |texture: Option<GLuint>, level: f64| {
                if let Some(texture) = texture.filter(|_| level > 0.0) {
                    layers.push(KeyLayer { dsk, texture, level: level as f32 });
                }
            };
            add(textures.keys[dsk], operator(dsk) * shares.operator);
            if program == preview {
                // the same timeline on both: a transition changes nothing
                add(program.and_then(|key| textures.timeline_keys[key]), shares.program + shares.preview);
            } else {
                add(program.and_then(|key| textures.timeline_keys[key]), shares.program);
                add(preview.and_then(|key| textures.timeline_keys[key]), shares.preview);
            }
        }
        layers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_has_a_dsk() {
        let of = |program, preview, mix| {
            let shares = shares(program, preview, mix);
            [shares.program, shares.preview, shares.operator]
        };
        assert_eq!(of(false, false, 0.0), [0.0, 0.0, 1.0], "no timeline: the operator");
        assert_eq!(of(true, false, 0.0), [1.0, 0.0, 0.0], "on program: the timeline alone");
        assert_eq!(of(false, true, 0.0), [0.0, 0.0, 1.0], "only on preview: not yet");
        assert_eq!(of(false, true, 0.25), [0.0, 0.25, 0.75], "coming with an AUTO");
        assert_eq!(of(true, false, 0.25), [0.75, 0.0, 0.25], "leaving with one");
        assert_eq!(of(true, true, 0.25), [0.75, 0.25, 0.0], "one timeline to another");
    }
}
