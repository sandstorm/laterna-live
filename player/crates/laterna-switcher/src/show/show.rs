//! The show's parts while it runs, each with one job: `Catalog` (the scenes), `State` (what is kept between runs),
//! `SourceRegistry` (running sources, shared between the MEs), `Costs`, `Controls` (control values, presets, animations),
//! the beat. The MEs get the catalog, the state's `PerFrame`, the registry, the costs and the beat (`MeParts`); control
//! surfaces the rest.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use laterna_core::ports::{SourceLoader, Store};
use laterna_core::show::catalog::Catalog;
use laterna_core::show::costs::Costs;
use laterna_show_types::ids::SceneId;
use laterna_core::show::published::Published;
use laterna_core::show::settings::AutoRestart;
use laterna_core::show::state::State;
use parking_lot::Mutex;

use crate::playing::beat::{Beat, MusicBeat};
use crate::show::controls::Controls;
use crate::playing::music::PlayingMusic;
use crate::playing::songs::Songs;
use crate::playing::timelines::LiveTimelines;
use crate::playing::Playing;
use crate::sound::{SoundParts, SoundStatus};
use crate::source::registry::SourceRegistry;
use crate::source::TrackParts;

#[derive(Clone)]
pub struct Show {
    pub catalog: Arc<Catalog>,
    pub state: Arc<State>,
    pub sources: Arc<SourceRegistry>,
    pub costs: Arc<Costs>,
    pub controls: Arc<Controls>,
    pub beat: Arc<Beat>,
    /// the timelines as they play (the command loop sets them)
    pub timelines: Arc<LiveTimelines>,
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
        let (timelines, music, songs) = (Arc::new(LiveTimelines::default()), Arc::new(Published::<PlayingMusic>::default()), Arc::new(Songs::default()));
        let settings = state.read(|state| state.beat().cloned()).unwrap_or_default();
        let beat = Arc::new(Beat::with_music(settings, MusicBeat { clock: timelines.clone(), music: music.reader(), songs: songs.clone() }));
        let sources = Arc::new(SourceRegistry::new(loader));
        let controls = Controls::new(catalog.clone(), state.clone(), sources.clone(), beat.clone());
        sources.play_timelines(TrackParts { catalog: catalog.clone(), state: state.clone(), beat: beat.clone(), timelines: timelines.clone(), songs: songs.clone(), loader: sources.loader().clone() });
        Ok(Show { catalog, state, sources, costs: Default::default(), controls, beat, timelines, music, songs, sound: Default::default(), shaders: Default::default() })
    }

    /// What an ME gets of the show.
    pub fn for_me(&self) -> MeParts {
        MeParts { catalog: self.catalog.clone(), state: self.state.clone(), sources: self.sources.clone(), costs: self.costs.clone(), beat: self.beat.clone(), timelines: self.timelines.clone() }
    }

    /// What plays in time.
    pub fn playing(&self) -> Playing {
        Playing { beat: self.beat.clone(), timelines: self.timelines.clone(), music: self.music.reader(), songs: self.songs.clone() }
    }

    /// What the sound gets of the show.
    pub fn for_sound(&self) -> SoundParts {
        SoundParts { state: self.state.clone(), playing: self.playing(), sound: self.sound.clone() }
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

/// What an ME uses of the show: the scenes, the state (its `PerFrame` in every frame; what was on air), the running
/// sources, the costs it reports, the beat (automix), the timelines (their keys).
#[derive(Clone)]
pub struct MeParts {
    pub catalog: Arc<Catalog>,
    pub state: Arc<State>,
    pub sources: Arc<SourceRegistry>,
    pub costs: Arc<Costs>,
    pub beat: Arc<Beat>,
    pub timelines: Arc<LiveTimelines>,
}

/// Shader folders as last looked at, and when.
#[derive(Default)]
struct ShaderWatch(Mutex<(HashMap<SceneId, Option<SystemTime>>, Option<Instant>)>);

