//! `Me`: the ME's thread's state, in parts by concern, made with its context, outputs and frame textures; program
//! and preview as they were when the show last ran; the end, in order.

use std::sync::Arc;
use std::time::Instant;

use arc_swap::ArcSwap;
use laterna_base_gl::{self as gl, GLuint, OffscreenGlContext, ShareGroup};
use laterna_core::api::me_view::MeView;
use laterna_core::ports::OutputFactory;
use laterna_core::show::brightness::Brightness;
use laterna_core::show::catalog::Scene;
use laterna_core::show::config::{MeConfig, MeName, MeSpec};
use laterna_core::show::state::PerFrame;

use crate::render::mixer::Mixer;
use crate::show::MeParts;
use crate::source::SourceThread;
use super::dsks::Dsk;
use super::feeds::Feeds;
use super::handle::MeSettings;
use super::health::Health;
use super::me_automix::MeAutomix;
use super::multiview_tiles::MultiviewTiles;
use super::outputs::MeOutputs;
use super::pacing::Pacing;
use super::program::{Dest, Program};
use super::timeline_keys::TimelineKey;

/// An ME's frame size: its "width" / "height", else the size its outputs need (a DeckLink mode), else 1920x1080.
fn frame_size(config: &MeConfig, mut needed: impl Iterator<Item = (i32, i32)>) -> Result<(i32, i32), String> {
    let first = needed.next();
    if let Some(other) = needed.find(|size| Some(*size) != first) {
        return Err(format!("outputs need different frame sizes: {:?} and {:?}", first.unwrap(), other));
    }
    let (width, height) = first.unwrap_or((1920, 1080));
    Ok((config.width.unwrap_or(width), config.height.unwrap_or(height)))
}

/// Frames in a row an ME may crash in before it stops.
pub(super) const MAX_CRASHES: u32 = 100;

/// An ME's state on its thread. Field order = drop order: sources and targets before the context.
pub(super) struct Me {
    /// What is on air and on preview, the AUTO / CUT / FTB in progress, the scenes loading (program.rs).
    pub(super) program: Program,
    /// The downstream keys, as many as the ME's config says (default 2), each with its source and fade.
    pub(super) dsks: Vec<Dsk>,
    /// The tracks for the DSKs of the timelines on program and preview (timeline_keys.rs).
    pub(super) timeline_keys: Vec<TimelineKey>,
    /// The ME's brightness (of everything it sends out, not of the multiview). Set by `MeCommand::Brightness`; the
    /// show's state keeps it.
    pub(super) brightness: Brightness,
    /// Automix: when to cue and take, the backgrounds it had last (me_automix.rs).
    pub(super) automix: MeAutomix,
    /// The show as this ME sees it this frame.
    pub(super) show: MeShow,
    /// The program and preview tiles the multiview reads (multiview_tiles.rs).
    pub(super) multiview: MultiviewTiles,
    /// Mixes, keys and fades textures (the feeds, the preview tile).
    pub(super) mixer: Mixer,
    /// The framebuffers of the feeds the outputs show (program, clean feed, keys), composed each frame (feeds.rs).
    pub(super) feeds: Feeds,
    /// The outputs (DeckLink, Syphon, the output window), their routes, those down and their retries (outputs/).
    pub(super) outputs: MeOutputs,
    /// Crashes, drops, stage times; the last second's statistics for the view (health.rs).
    pub(super) health: Health,
    /// The ME's clock: its ticks, frame rate, waiting for the display or the outputs (pacing.rs).
    pub(super) pacing: Pacing,
    /// Since when the ME runs and how many frames it made.
    pub(super) age: Age,
    /// Where the ME's view is published once a frame; the switcher's handle of the ME reads it.
    pub(super) views: Arc<ArcSwap<MeView>>,
    /// The ME's name (show.json), in the log and in routes.
    pub(super) name: MeName,
    /// The ME's frame size in pixels; every feed, output and source is this size.
    pub(super) width: i32,
    pub(super) height: i32,
    /// The ME's number among the readers of a source's frames: a source shown on several MEs keeps a frame for
    /// each reader until it releases it (`SourceThread::acquire` / `release`).
    pub(super) reader: usize,
    /// The ME's own GL context, sharing textures with the sources' and the multiview's (last: dropped last).
    pub(super) gl: OffscreenGlContext,
}

/// The show as an ME sees it: its parts, and the scenes and state as of this frame.
pub(super) struct MeShow {
    /// The show's catalog, state, sources, costs and beat, shared with the switcher.
    pub(super) parts: MeParts,
    /// The scenes as of this frame (`refresh` at its start; after a rescan at once).
    pub(super) scenes: Arc<Vec<Scene>>,
    /// What this frame reads of the show's state: frame rate caps, render scales, restart on take, the keys.
    pub(super) per_frame: Arc<PerFrame>,
}

impl MeShow {
    fn new(parts: MeParts) -> MeShow {
        let (scenes, per_frame) = (parts.catalog.scenes(), parts.state.per_frame());
        MeShow { parts, scenes, per_frame }
    }

    /// The scenes and the state as of now (at the start of a frame, after a rescan).
    pub(super) fn refresh(&mut self) {
        self.scenes = self.parts.catalog.scenes();
        self.per_frame = self.parts.state.per_frame();
    }
}

/// Since when an ME runs and how many frames it made.
pub(super) struct Age {
    /// When the ME was made. Seeds automix's draws; the first second's late frames are not counted.
    pub(super) started_at: Instant,
    /// Frames made so far, counted when the sources are ticked. Previews off air render every 4th when the ME falls
    /// behind; the outputs get it as the frame number.
    pub(super) frames: u64,
}

impl Me {
    pub(super) fn new(spec: MeSpec, group: ShareGroup, settings: MeSettings, make_outputs: Arc<dyn OutputFactory>, views: Arc<ArcSwap<MeView>>) -> Result<Me, String> {
        // the outputs first: a DeckLink mode decides the frame size
        let outputs = MeOutputs::open(spec.name.as_str(), &spec.routes, make_outputs);
        let feeds = Feeds::new(&spec.routes);
        let (width, height) = frame_size(&spec.config, outputs.sizes())?;
        let gl = OffscreenGlContext::new_shared(&group, width, height)?;
        let mixer = Mixer::new(&gl.gl)?;
        let health = Health::new(&gl);
        let multiview = MultiviewTiles::new(&gl.gl, (width, height), health.progress())?;
        let pacing = Pacing::new(settings.clock, settings.clock_role, settings.frame_rate, outputs.frame_rate(), settings.vsync);
        let dsks = spec.config.dsks.unwrap_or(2);
        let mut me = Me {
            program: Program::new(settings.transition_rate),
            dsks: (0..dsks).map(|_| Dsk::default()).collect(),
            timeline_keys: vec![],
            brightness: Brightness::FULL,
            automix: MeAutomix::default(),
            show: MeShow::new(settings.show),
            multiview,
            mixer,
            feeds,
            outputs,
            health,
            pacing,
            age: Age { started_at: Instant::now(), frames: 0 },
            views,
            name: spec.name.clone(),
            width,
            height,
            reader: settings.reader,
            gl,
        };
        log::info!("{}: {}x{} on {}", me.name, width, height, me.gl.gl.string(gl::RENDERER));
        if settings.automix.is_some() {
            me.set_automix(settings.automix);
        }
        me.power_up();
        Ok(me)
    }

    /// Program and preview as they were when the show last ran. The first time (or if those scenes are gone): black
    /// on program, the first background on preview. Keys and FTB start off.
    pub(super) fn power_up(&mut self) {
        if let Some(on_air) = self.show.parts.state.on_air(&self.name) {
            // the program first: it lands first, so a scene on both is one running copy
            for (id, dest) in [(on_air.program, Dest::Pgm), (on_air.preview, Dest::Pvw { reloaded: false })] {
                if let Some(index) = id.and_then(|id| self.index_of(id.as_str())) {
                    self.load(index, dest, false);
                }
            }
        }
        if self.program.loading.is_empty() {
            self.cue(self.show.scenes.iter().position(|scene| !self.show.per_frame.is_key(&scene.id)).unwrap_or(0));
        }
    }

    pub(super) fn index_of(&self, id: &str) -> Option<usize> {
        self.show.scenes.iter().position(|scene| scene.id == id)
    }

    /// Every source this ME shows or has ready: program, preview, the keys'.
    pub(super) fn sources(&self) -> impl Iterator<Item = &Arc<SourceThread>> {
        [&self.program.pgm, &self.program.pvw].into_iter().flatten().chain(self.dsks.iter().filter_map(|key| key.src.as_ref()))
    }

    /// The end: the sources first (their threads need GL turns to free their objects), then this context's.
    pub(super) fn close(&mut self) {
        drop(self.program.pgm.take());
        drop(self.program.pvw.take());
        for key in self.dsks.iter_mut() {
            drop(key.src.take());
        }
        self.timeline_keys.clear();
        // the multiview lets go of this ME's frames before their textures go
        self.multiview.close();
        self.program.loading.clear();
        crate::source::join_orphans();
        let _turn = self.gl.turn();
        self.health.delete();
        self.outputs.close(&self.gl);
        self.feeds.delete(&self.gl.gl);
        self.multiview.delete(&self.gl.gl);
        self.mixer.delete(&self.gl.gl);
    }
}

/// `src` is the scene `name`, and running: a crashed or stuck one is loaded again when it is asked for.
pub(super) fn runs(src: &Option<Arc<SourceThread>>, name: &str) -> bool {
    src.as_ref().is_some_and(|source| source.name == name && source.healthy())
}

/// The sources' frames taken for this frame (released at its end).
pub(super) struct Textures {
    pub(super) pgm: Option<GLuint>,
    pub(super) pvw: Option<GLuint>,
    pub(super) keys: Vec<Option<GLuint>>,
    /// as `Me::timeline_keys`
    pub(super) timeline_keys: Vec<Option<GLuint>>,
}
