//! A show of test scenes, and a test source started on its own and read back.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, OffscreenGlContext};
use laterna_show_timeline::PlayingTimelines;
use laterna_show_types::ids::{MeName, SceneId};
use laterna_core::show::catalog::{Catalog, Scene};
use laterna_core::show::config::Group;
use laterna_core::show::costs::Costs;
use laterna_core::show::published::Published;
use laterna_core::show::settings::AutoRestart;
use laterna_core::show::state::{RenderScale, Role, SceneLook, ShowState, State};
use laterna_core::testing::MemoryStore;

use crate::clock::Clock;
use crate::controls::Controls;
use crate::me::MeReads;
use crate::playing::beat::{Beat, MusicBeat};
use crate::playing::music::PlayingMusic;
use crate::playing::songs::Songs;
use crate::playing::Playing;
use crate::sound::{SoundReads, SoundStatus};
use crate::source::registry::SourceRegistry;
use crate::source::TrackReads;
use crate::source::{SourceSpec, SourceThread, Status};
use super::sources::{TestLoader, GLOW, PAIR, RED, TIMELINE, TIMES};

/// A show without a switcher: what the threads read of it, and their other ends for the test to set. The scenes load through
/// `TestLoader`.
pub struct TestShow {
    pub catalog: Arc<Catalog>,
    /// where `state` is kept
    pub store: Arc<MemoryStore>,
    pub state: Arc<State>,
    pub sources: Arc<SourceRegistry>,
    pub costs: Arc<Costs>,
    pub controls: Arc<Controls>,
    pub beat: Arc<Beat>,
    pub clock: Arc<Clock>,
    pub timelines: Published<PlayingTimelines>,
    pub near: Published<BTreeSet<SceneId>>,
    pub music: Published<PlayingMusic>,
    pub songs: Arc<Songs>,
    pub sound: Arc<SoundStatus>,
}

impl TestShow {
    pub fn new(catalog: Catalog, state: ShowState) -> TestShow {
        let (catalog, store) = (Arc::new(catalog), Arc::new(MemoryStore::new(state)));
        let state = Arc::new(State::load(store.clone(), &catalog.scenes(), AutoRestart(false)).expect("a state in memory"));
        let (clock, songs) = (Arc::new(Clock::default()), Arc::new(Songs::default()));
        let (timelines, music) = (Published::<PlayingTimelines>::default(), Published::<PlayingMusic>::default());
        let beat = Arc::new(Beat::with_music(Default::default(), MusicBeat { clock: clock.clone(), music: music.reader(), songs: songs.clone() }));
        let sources = Arc::new(SourceRegistry::new(Arc::new(TestLoader)));
        let controls = Controls::new(catalog.clone(), state.clone(), sources.clone(), beat.clone());
        sources.play_timelines(TrackReads { catalog: catalog.clone(), per_frame: state.per_frame_reader(), beat: beat.clone(), clock: clock.clone(), timelines: timelines.reader(), songs: songs.clone(), loader: Arc::new(TestLoader) });
        TestShow { catalog, store, state, sources, costs: Default::default(), controls, beat, clock, timelines, near: Default::default(), music, songs, sound: Default::default() }
    }

    /// What ME `me` reads of the show.
    pub fn for_me(&self, me: &MeName) -> MeReads {
        MeReads { catalog: self.catalog.clone(), per_frame: self.state.per_frame_reader(), left: self.state.on_air(me), sources: self.sources.clone(), costs: self.costs.clone(), beat: self.beat.clone(), timelines: self.timelines.reader() }
    }

    /// What plays in time.
    pub fn playing(&self) -> Playing {
        Playing { beat: self.beat.clone(), clock: self.clock.clone(), timelines: self.timelines.reader(), near: self.near.reader(), music: self.music.reader(), songs: self.songs.clone() }
    }

    /// What the sound reads of the show.
    pub fn for_sound(&self) -> SoundReads {
        SoundReads { outputs: self.state.sound_outputs_reader(), playlist: self.state.playlist_reader(), playing: self.playing(), status: self.sound.clone() }
    }
}

/// A show of one group "video" with four scenes: `video/01-red` (RED), `video/02-glow` (GLOW), `video/03-lt-key` (RED,
/// a key: it restarts on take) and `video/04-red` (RED); its state in memory.
pub fn test_show() -> TestShow {
    let root = PathBuf::from("/test");
    let groups = vec![Group { name: "video".into(), folder: root.join("video"), auto_restart: None }];
    let scene = |name: &str, file: &str| Scene { id: SceneId(format!("video/{}", name)), name: name.into(), group: 0, file: root.join("video").join(name).join(file) };
    let scenes = vec![scene("01-red", RED), scene("02-glow", GLOW), scene("03-lt-key", RED), scene("04-red", RED)];
    let state = ShowState::default().with_look(&"video/03-lt-key".into(), SceneLook::default().with_role(Role::Key));
    TestShow::new(Catalog::fixed(root.clone(), groups, scenes), state)
}

/// A show of one group "video" with a timeline, `video/02-timeline`, and scenes for it: `video/01-red` (RED),
/// `video/03-glow` (GLOW), `video/04-times` (TIMES).
pub fn timeline_show() -> TestShow {
    let root = PathBuf::from("/test");
    let groups = vec![Group { name: "video".into(), folder: root.join("video"), auto_restart: None }];
    let scene = |name: &str, file: &str| Scene { id: SceneId(format!("video/{}", name)), name: name.into(), group: 0, file: root.join("video").join(name).join(file) };
    let catalog = Catalog::fixed(root.clone(), groups, vec![scene("01-red", RED), scene("02-timeline", TIMELINE), scene("03-glow", GLOW), scene("04-times", TIMES)]);
    TestShow::new(catalog, ShowState::default())
}

/// A show of one group "video" with two scenes of two colours (PAIR): `video/01-pair`, `video/02-pair`.
pub fn pair_show() -> TestShow {
    let root = PathBuf::from("/test");
    let groups = vec![Group { name: "video".into(), folder: root.join("video"), auto_restart: None }];
    let scene = |name: &str| Scene { id: SceneId(format!("video/{}", name)), name: name.into(), group: 0, file: root.join("video").join(name).join(PAIR) };
    let catalog = Catalog::fixed(root.clone(), groups, vec![scene("01-pair"), scene("02-pair")]);
    TestShow::new(catalog, ShowState::default())
}

/// A show of two groups, "video" (`video/01-red`, RED) and "songs" (`songs/01-red`, RED, and `songs/02-timeline`, a
/// timeline); a scan finds the scenes of the groups it is given.
pub fn grouped_show() -> TestShow {
    let root = PathBuf::from("/test");
    let group = |name: &str| Group { name: name.into(), folder: root.join(name), auto_restart: None };
    let groups = vec![group("video"), group("songs")];
    let scan = |_: &std::path::Path, groups: &[Group]| {
        let scene = |group: usize, name: &str, file: &str| Scene { id: SceneId(format!("{}/{}", groups[group].name, name)), name: name.into(), group, file: groups[group].folder.join(name).join(file) };
        let of = |(at, group): (usize, &Group)| if group.name == "songs" { vec![scene(at, "01-red", RED), scene(at, "02-timeline", TIMELINE)] } else { vec![scene(at, "01-red", RED)] };
        Ok(groups.iter().enumerate().flat_map(of).collect())
    };
    let catalog = Catalog::new(root.clone(), groups, Box::new(scan)).expect("test scenes");
    TestShow::new(catalog, ShowState::default())
}

/// A source thread of the test source `file` in `gl`'s share group.
pub fn spawn(name: &str, file: &str, size: (i32, i32), scale: RenderScale, held: bool, gl: &OffscreenGlContext) -> SourceThread {
    let spec = SourceSpec { name: name.into(), file: file.into(), loader: Arc::new(TestLoader), size, scale, held };
    SourceThread::spawn(spec, gl.share_group()).unwrap()
}

/// Waits until it loaded (10 s at most).
pub fn wait_ready(source: &SourceThread) {
    let started = Instant::now();
    while source.status() != Status::Ready && started.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(source.status(), Status::Ready, "{:?}", source.load_note());
}

/// The pixel at `at` of its newest frame, read as reader `reader` (RGBA).
pub fn read_pixel(gl: &OffscreenGlContext, source: &SourceThread, reader: usize, at: (i32, i32)) -> [u8; 4] {
    pixel_if_drawn(gl, source, reader, at).expect("a frame")
}

/// `read_pixel`; None: it has no frame yet.
pub fn pixel_if_drawn(gl: &OffscreenGlContext, source: &SourceThread, reader: usize, (x, y): (i32, i32)) -> Option<[u8; 4]> {
    let g = &gl.gl;
    let tex = source.acquire(g, reader)?;
    let px;
    unsafe {
        let mut fbo = 0;
        (g.GenFramebuffers)(1, &mut fbo);
        (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
        (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, tex, 0);
        px = g.read_pixels([x, y, 1, 1]);
        (g.BindFramebuffer)(gl::FRAMEBUFFER, 0);
        (g.DeleteFramebuffers)(1, &fbo);
    }
    source.release(g, reader);
    Some([px[0], px[1], px[2], px[3]])
}
