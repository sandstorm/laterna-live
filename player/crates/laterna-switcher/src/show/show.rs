//! The show's parts while it runs, each with one job: `Catalog` (the scenes), `State` (what is kept between runs),
//! `SourceRegistry` (running sources, shared between the MEs), `Costs`, `Controls` (control values, presets, animations),
//! the beat. The MEs get the catalog, the state's `PerFrame`, the registry, the costs and the beat (`MeReads`); control
//! surfaces the rest.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use laterna_core::ports::{SourceLoader, Store};
use laterna_core::show::catalog::Catalog;
use laterna_core::show::costs::Costs;
use laterna_show_types::ids::{MeName, SceneId};
use laterna_core::show::published::{Published, Reader};
use laterna_core::show::settings::AutoRestart;
use laterna_core::show::state::{OnAir, PerFrame, State};
use laterna_show_timeline::PlayingTimelines;
use parking_lot::Mutex;

use crate::clock::Clock;
use crate::playing::beat::{Beat, MusicBeat};
use crate::show::controls::Controls;
use crate::playing::music::PlayingMusic;
use crate::playing::songs::Songs;
use crate::playing::Playing;
use crate::sound::{SoundReads, SoundStatus};
use crate::source::registry::SourceRegistry;
use crate::source::TrackReads;

#[derive(Clone)]
pub struct Show {
    pub catalog: Arc<Catalog>,
    pub state: Arc<State>,
    pub sources: Arc<SourceRegistry>,
    pub costs: Arc<Costs>,
    pub controls: Arc<Controls>,
    pub beat: Arc<Beat>,
    /// the show clock (it stands until the switcher starts)
    pub clock: Arc<Clock>,
    /// the timelines as they play (the command loop sets them)
    pub timelines: Arc<Published<PlayingTimelines>>,
    /// the timelines that may play soon (`Playing::near`; the command loop sets them)
    pub near: Arc<Published<BTreeSet<SceneId>>>,
    /// the music player as it plays (the command loop sets it)
    pub music: Arc<Published<PlayingMusic>>,
    /// the sound files of both
    pub songs: Arc<Songs>,
    /// where the songs are heard
    pub sound: Arc<SoundStatus>,
    shaders: Arc<ShaderWatch>,
}

impl Show {
    /// The show of `catalog`, its state kept by `store`.
    pub fn with(catalog: Catalog, store: Box<dyn Store>, loader: Arc<dyn SourceLoader>, auto_restart_all: AutoRestart) -> Result<Show, String> {
        let catalog = Arc::new(catalog);
        let state = Arc::new(State::load(store, &catalog.scenes(), auto_restart_all)?);
        let (clock, timelines, near) = (Arc::new(Clock::default()), Arc::new(Published::<PlayingTimelines>::default()), Default::default());
        let (music, songs) = (Arc::new(Published::<PlayingMusic>::default()), Arc::new(Songs::default()));
        let settings = state.read(|state| state.beat().cloned()).unwrap_or_default();
        let beat = Arc::new(Beat::with_music(settings, MusicBeat { clock: clock.clone(), music: music.reader(), songs: songs.clone() }));
        let sources = Arc::new(SourceRegistry::new(loader));
        let controls = Controls::new(catalog.clone(), state.clone(), sources.clone(), beat.clone());
        sources.play_timelines(TrackReads { catalog: catalog.clone(), per_frame: state.per_frame_reader(), beat: beat.clone(), clock: clock.clone(), timelines: timelines.reader(), songs: songs.clone(), loader: sources.loader().clone() });
        Ok(Show { catalog, state, sources, costs: Default::default(), controls, beat, clock, timelines, near, music, songs, sound: Default::default(), shaders: Default::default() })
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

    /// Scenes the loader watches (`SourceLoader::watched`) whose stamp changed since the last call (looked at every
    /// half second at most); the first call only takes note.
    pub fn changed_shaders(&self) -> Vec<SceneId> {
        let mut watch = self.shaders.0.lock();
        if watch.1.is_some_and(|looked| looked.elapsed().as_secs_f32() < 0.5) {
            return vec![];
        }
        let first = watch.1.is_none();
        watch.1 = Some(Instant::now());
        let mut changed = vec![];
        let loader = self.sources.loader();
        for scene in self.catalog.scenes().iter().filter(|scene| loader.watched(&scene.file)) {
            let stamp = loader.stamp(&scene.file);
            let before = watch.0.insert(scene.id.clone(), stamp);
            if !first && before.is_some_and(|before| before != stamp) {
                changed.push(scene.id.clone());
            }
        }
        changed
    }
}

/// What an ME reads of the show, and where it reports what a scene costs.
#[derive(Clone)]
pub struct MeReads {
    pub catalog: Arc<Catalog>,
    pub per_frame: Reader<PerFrame>,
    /// what was on it when it last ran (None: nothing known)
    pub left: Option<OnAir>,
    /// the running sources, shared between the MEs
    pub sources: Arc<SourceRegistry>,
    pub costs: Arc<Costs>,
    pub beat: Arc<Beat>,
    pub timelines: Reader<PlayingTimelines>,
}

/// Shader folders as last looked at, and when.
#[derive(Default)]
struct ShaderWatch(Mutex<(HashMap<SceneId, Option<SystemTime>>, Option<Instant>)>);

