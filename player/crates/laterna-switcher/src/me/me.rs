//! `Me`: the ME's thread's state, made with its context, outputs and frame textures; program and preview as they
//! were when the show last ran; the end, in order.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

use arc_swap::ArcSwap;
use laterna_algo_frametime::self as timing;
use laterna_base_gl::{self as gl, GLuint, OffscreenGlContext, RenderTarget, ShareGroup};
use laterna_core::api::me_view::MeView;
use laterna_core::ports::OutputFactory;
use laterna_core::show::catalog::Scene;
use laterna_core::show::config::{MeConfig, MeName, MeSpec};
use laterna_core::show::brightness::Brightness;
use laterna_core::show::state::PerFrame;

use crate::render::mixer::Mixer;
use crate::show::MeParts;
use crate::source::SourceThread;
use crate::source::frame_ring::{FrameRing, RING};
use super::automix::Automixer;
use super::feeds::Feeds;
use super::frames::{Frames, tile_size};
use super::handle::MeSettings;
use super::health::Health;
use super::dsks::Dsk;
use super::outputs::MeOutputs;
use super::pacing::Pacing;
use super::program::{Dest, Program};

/// Bilinear filtering, for a texture that is drawn scaled.
fn linear(g: &gl::Gl, texture: GLuint) {
    unsafe {
        (g.BindTexture)(gl::TEXTURE_2D, texture);
        (g.TexParameteri)(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR);
        (g.TexParameteri)(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR);
        (g.BindTexture)(gl::TEXTURE_2D, 0);
    }
}

/// An ME's frame size: its "width" / "height", else the size its outputs need (a DeckLink mode), else 1920x1080.
fn frame_size(config: &MeConfig, mut needed: impl Iterator<Item = (i32, i32)>) -> Result<(i32, i32), String> {
    let first = needed.next();
    if let Some(other) = needed.find(|size| Some(*size) != first) {
        return Err(format!("outputs need different frame sizes: {:?} and {:?}", first.unwrap(), other));
    }
    let (width, height) = first.unwrap_or((1920, 1080));
    Ok((config.width.unwrap_or(width), config.height.unwrap_or(height)))
}

/// A program and a preview tile per frame of the ring, at the tile size, drawn scaled.
fn make_tiles(g: &gl::Gl, (width, height): (i32, i32)) -> Result<Vec<(RenderTarget, RenderTarget)>, String> {
    let mut tiles = vec![];
    for _ in 0..RING {
        let (program, preview) = (RenderTarget::new(g, width, height)?, RenderTarget::new(g, width, height)?);
        linear(g, program.texture);
        linear(g, preview.texture);
        tiles.push((program, preview));
    }
    Ok(tiles)
}

/// Frames in a row an ME may crash in before it stops.
pub(super) const MAX_CRASHES: u32 = 100;

/// Field order = drop order: sources and targets before the context.
pub(super) struct Me {
    pub(super) program: Program,
    pub(super) dsks: Vec<Dsk>,
    pub(super) show: MeParts,
    /// the scenes as of this frame
    pub(super) scenes: Arc<Vec<Scene>>,
    /// what this frame reads of the show's state (caps, scales, restart)
    pub(super) per_frame: Arc<PerFrame>,
    pub(super) reader: usize,
    pub(super) group: ShareGroup,
    pub(super) mixer: Mixer,
    /// (program target, preview target) per slot of `frames`, made in this context, at the tile size
    pub(super) tiles: Vec<(RenderTarget, RenderTarget)>,
    /// the preview composed at the ME's size before it shrinks into its slot
    pub(super) pvw_full: RenderTarget,
    pub(super) frames: Arc<Frames>,
    pub(super) outputs: MeOutputs,
    pub(super) feeds: Feeds,
    pub(super) health: Health,
    pub(super) pacing: Pacing,
    pub(super) automix: Option<Automixer>,
    /// the backgrounds automix had last
    pub(super) recent: VecDeque<String>,
    /// the ME's brightness 0..1 (everything it sends out; the show's state keeps it)
    pub(super) brightness: Brightness,
    /// the slot of `frames` this frame goes into
    pub(super) tile: usize,
    pub(super) name: MeName,
    pub(super) gl: OffscreenGlContext,
    pub(super) width: i32,
    pub(super) height: i32,
    pub(super) started: Instant,
    /// the last second's frame timing and drops, for the view
    pub(super) last_second: (Option<timing::TimeWindowStats>, timing::Drops),
    pub(super) views: Arc<ArcSwap<MeView>>,
    pub(super) frame: u64,
}

impl Me {
    pub(super) fn new(spec: MeSpec, group: ShareGroup, settings: MeSettings, make_outputs: Arc<dyn OutputFactory>, views: Arc<ArcSwap<MeView>>) -> Result<Me, String> {
        // the outputs first: a DeckLink mode decides the frame size
        let outputs = MeOutputs::open(spec.name.as_str(), &spec.routes, make_outputs);
        let feeds = Feeds::new(&spec.routes);
        let (width, height) = frame_size(&spec.config, outputs.sizes())?;
        let gl = OffscreenGlContext::new_shared(&group, width, height)?;
        let group = gl.share_group();
        let mixer = Mixer::new(&gl.gl)?;
        let (tex_w, tex_h) = tile_size(width, height);
        let tiles = make_tiles(&gl.gl, (tex_w, tex_h))?;
        let pvw_full = RenderTarget::new(&gl.gl, width, height)?;
        let textures = std::array::from_fn(|i| (tiles[i].0.texture, tiles[i].1.texture));
        unsafe { (gl.gl.Finish)() };
        let health = Health::new(&gl);
        let frames = Arc::new(Frames { width, height, tex_w, tex_h, textures, ring: FrameRing::default(), mark: health.progress() });
        let pacing = Pacing::new(settings.clock, settings.clock_role, settings.frame_rate, outputs.frame_rate(), settings.vsync);
        let dsks = spec.config.dsks.unwrap_or(2);
        let scenes = settings.show.catalog.scenes();
        let per_frame = settings.show.state.per_frame();
        let mut me = Me {
            program: Program::new(settings.transition_rate),
            dsks: (0..dsks).map(|_| Dsk::default()).collect(),
            show: settings.show,
            scenes,
            per_frame,
            reader: settings.reader,
            group,
            mixer,
            tiles,
            pvw_full,
            frames,
            outputs,
            feeds,
            health,
            pacing,
            automix: None,
            recent: Default::default(),
            brightness: Brightness::FULL,
            tile: 0,
            name: spec.name.clone(),
            gl,
            width,
            height,
            started: Instant::now(),
            last_second: Default::default(),
            views,
            frame: 0,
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
        if let Some(on_air) = self.show.state.on_air(&self.name) {
            // the program first: it lands first, so a scene on both is one running copy
            for (id, dest) in [(on_air.program, Dest::Pgm), (on_air.preview, Dest::Pvw { reloaded: false })] {
                if let Some(index) = id.and_then(|id| self.index_of(id.as_str())) {
                    self.load(index, dest, false);
                }
            }
        }
        if self.program.loading.is_empty() {
            self.cue(self.scenes.iter().position(|scene| !self.per_frame.is_key(&scene.id)).unwrap_or(0));
        }
    }

    pub(super) fn index_of(&self, id: &str) -> Option<usize> {
        self.scenes.iter().position(|scene| scene.id == id)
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
        // the multiview lets go of this ME's frames before their textures go
        self.frames.ring.close();
        self.program.loading.clear();
        crate::source::join_orphans();
        let _turn = self.gl.turn();
        self.health.delete();
        self.outputs.close(&self.gl);
        self.feeds.delete(&self.gl.gl);
        self.frames.ring.delete(&self.gl.gl);
        for (program, preview) in self.tiles.drain(..) {
            program.delete(&self.gl.gl);
            preview.delete(&self.gl.gl);
        }
        self.pvw_full.delete(&self.gl.gl);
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
}
