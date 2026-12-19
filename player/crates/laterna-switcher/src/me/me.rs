//! `Me`: the ME's thread's state, made with its context, outputs and frame textures; program and preview as they
//! were when the show last ran; the end, in order.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

use arc_swap::ArcSwap;
use laterna_algo_frametime::{self as timing};
use laterna_base_gl::{self as gl, GLuint, OffscreenGlContext, RenderTarget, ShareGroup};
use laterna_core::api::snapshot::MeView;
use laterna_core::ports::OutputFactory;
use laterna_core::show::catalog::Scene;
use laterna_core::show::config::{MeConfig, MeSpec};
use laterna_core::show::state::PerFrame;

use super::automix::{self, Automix};
use super::feeds::Feeds;
use super::frames::{tile_size, Frames};
use super::handle::MeSettings;
use super::health::Health;
use super::keys::KeyLayer;
use super::outputs::MeOutputs;
use super::pacing::Pacing;
use super::program::{Dest, Program};
use crate::render::mixer::Mixer;
use crate::show::MeParts;
use crate::source::frame_ring::{FrameRing, RING};
use crate::source::SourceThread;

/// Bilinear filtering, for a texture that is drawn scaled.
fn linear(g: &gl::Gl, tex: GLuint) {
    unsafe {
        (g.BindTexture)(gl::TEXTURE_2D, tex);
        (g.TexParameteri)(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR);
        (g.TexParameteri)(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR);
        (g.BindTexture)(gl::TEXTURE_2D, 0);
    }
}

/// An ME's frame size: its "width" / "height", else the size its outputs need (a DeckLink mode), else 1920x1080.
fn frame_size(c: &MeConfig, mut needed: impl Iterator<Item = (i32, i32)>) -> Result<(i32, i32), String> {
    let first = needed.next();
    if let Some(other) = needed.find(|s| Some(*s) != first) {
        return Err(format!("outputs need different frame sizes: {:?} and {:?}", first.unwrap(), other));
    }
    let (dw, dh) = first.unwrap_or((1920, 1080));
    Ok((c.width.unwrap_or(dw), c.height.unwrap_or(dh)))
}

/// Frames in a row an ME may crash in before it stops.
pub(super) const MAX_CRASHES: u32 = 100;

/// Field order = drop order: sources and targets before the context.
pub(super) struct Me {
    pub(super) program: Program,
    pub(super) keys: Vec<KeyLayer>,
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
    pub(super) automix: Option<Automix>,
    /// the backgrounds automix had last
    pub(super) recent: VecDeque<String>,
    /// the ME's brightness 0..1 (everything it sends out; the show's state keeps it)
    pub(super) brightness: f64,
    /// the slot of `frames` this frame goes into
    pub(super) tile: usize,
    pub(super) name: String,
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
    pub(super) fn new(spec: MeSpec, group: ShareGroup, s: MeSettings, make_outputs: Arc<dyn OutputFactory>, views: Arc<ArcSwap<MeView>>) -> Result<Me, String> {
        // the outputs first: a DeckLink mode decides the frame size
        let outputs = MeOutputs::open(&spec.name, &spec.routes, make_outputs);
        let feeds = Feeds::new(&spec.routes);
        let (width, height) = frame_size(&spec.config, outputs.sizes())?;
        let gl = OffscreenGlContext::new_shared(&group, width, height)?;
        let group = gl.share_group();
        let mixer = Mixer::new(&gl.gl)?;
        let (tex_w, tex_h) = tile_size(width, height);
        let mut tiles = vec![];
        for _ in 0..RING {
            tiles.push((RenderTarget::new(&gl.gl, tex_w, tex_h)?, RenderTarget::new(&gl.gl, tex_w, tex_h)?));
        }
        for (a, b) in &tiles {
            for t in [a, b] {
                linear(&gl.gl, t.texture);
            }
        }
        let pvw_full = RenderTarget::new(&gl.gl, width, height)?;
        let textures = std::array::from_fn(|i| (tiles[i].0.texture, tiles[i].1.texture));
        unsafe { (gl.gl.Finish)() };
        let health = Health::new(&gl);
        let frames = Arc::new(Frames { width, height, tex_w, tex_h, textures, ring: FrameRing::default(), mark: health.progress() });
        let pacing = Pacing::new(s.clock, s.master, s.fps, outputs.frame_rate(), s.vsync);
        let keys = spec.config.keys.unwrap_or(2);
        let scenes = s.show.catalog.scenes();
        let per_frame = s.show.state.per_frame();
        let mut b = Me {
            program: Program::new(s.rate),
            keys: (0..keys).map(|_| KeyLayer::default()).collect(),
            show: s.show,
            scenes,
            per_frame,
            reader: s.reader,
            group,
            mixer,
            tiles,
            pvw_full,
            frames,
            outputs,
            feeds,
            health,
            pacing,
            automix: s.automix.then(|| Automix::new(automix::BEATS, false)),
            recent: Default::default(),
            brightness: 1.0,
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
        log::info!("{}: {}x{} on {}", b.name, width, height, b.gl.gl.string(gl::RENDERER));
        b.power_up();
        Ok(b)
    }

    /// Program and preview as they were when the show last ran. The first time (or if those scenes are gone): black
    /// on program, the first background on preview. Keys and FTB start off.
    pub(super) fn power_up(&mut self) {
        if let Some((pgm, pvw)) = self.show.state.last_on(&self.name) {
            // the program first: it lands first, so a scene on both is one running copy
            for (id, dest) in [(pgm, Dest::Pgm), (pvw, Dest::Pvw { reloaded: false })] {
                if let Some(i) = id.and_then(|id| self.index_of(&id)) {
                    self.load(i, dest, false);
                }
            }
        }
        if self.program.loading.is_empty() {
            self.cue(self.scenes.iter().position(|e| !self.per_frame.is_key(&e.id)).unwrap_or(0));
        }
    }

    pub(super) fn index_of(&self, id: &str) -> Option<usize> {
        self.scenes.iter().position(|e| e.id == id)
    }

    /// Every source this ME shows or has ready: program, preview, the keys'.
    pub(super) fn sources(&self) -> impl Iterator<Item = &Arc<SourceThread>> {
        [&self.program.pgm, &self.program.pvw].into_iter().flatten().chain(self.keys.iter().filter_map(|d| d.src.as_ref()))
    }

    /// The end: the sources first (their threads need GL turns to free their objects), then this context's.
    pub(super) fn close(&mut self) {
        drop(self.program.pgm.take());
        drop(self.program.pvw.take());
        for d in self.keys.iter_mut() {
            drop(d.src.take());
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
        for (a, b) in self.tiles.drain(..) {
            a.delete(&self.gl.gl);
            b.delete(&self.gl.gl);
        }
        self.pvw_full.delete(&self.gl.gl);
        self.mixer.delete(&self.gl.gl);
    }
}

/// `src` is the scene `name`, and running: a crashed or stuck one is loaded again when it is asked for.
pub(super) fn runs(src: &Option<Arc<SourceThread>>, name: &str) -> bool {
    src.as_ref().is_some_and(|s| s.name == name && s.healthy())
}

/// The sources' frames taken for this frame (released at its end).
pub(super) struct Textures {
    pub(super) pgm: Option<GLuint>,
    pub(super) pvw: Option<GLuint>,
    pub(super) keys: Vec<Option<GLuint>>,
}
