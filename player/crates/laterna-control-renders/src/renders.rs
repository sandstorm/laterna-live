//! `Renders`: the renders Setup ("Show") starts (laterna-core's `RenderJobs`): every scene's thumbnail anew, or the
//! audio gains measured (audio_gains/). One at a time, on a thread of its own, as fast as laterna-render goes: the page
//! asked before that the live picture may drop frames. How far it is goes to the show (`InternalCommand::RenderJob`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use laterna_core::ports::RenderJobs;
use laterna_core::api::command::InternalCommand;
use laterna_core::show::ids::SceneId;
use laterna_core::api::handle::SwitcherHandle;
use laterna_core::api::render_job::{AudioMeasurement, RenderJobKind, RenderJobView, RenderProgress};
use laterna_core::api::snapshot::Snapshot;
use laterna_core::api::song_view::{SongFileState, SongOwner};
use laterna_core::show::catalog::Scene;
use laterna_core::show::config::MeName;
use laterna_core::show::state::{linked_file, MUSIC_FOLDER};

use crate::audio_gains::{self, measure, Hearing};
use crate::thumbnails;

/// The renders of a show. Clones are the same.
#[derive(Clone)]
pub struct Renders {
    inner: Arc<Inner>,
}

struct Inner {
    root: PathBuf,
    /// the MEs' names and sizes
    mes: Vec<(MeName, (i32, i32))>,
    show: SwitcherHandle,
    job: Mutex<Option<Job>>,
}

struct Job {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

/// Ends the render that runs when dropped (with the show).
pub struct StopRenders(Renders);

impl Drop for StopRenders {
    fn drop(&mut self) {
        let job = self.0.inner.job.lock().ok().and_then(|mut job| job.take());
        if let Some(job) = job {
            job.stop.store(true, Ordering::Relaxed);
            let _ = job.thread.join();
        }
    }
}

impl Renders {
    pub fn new(root: PathBuf, mes: Vec<(MeName, (i32, i32))>, show: SwitcherHandle) -> (Renders, StopRenders) {
        let renders = Renders { inner: Arc::new(Inner { root, mes, show, job: Mutex::new(None) }) };
        (renders.clone(), StopRenders(renders))
    }

    /// `work` on a thread of its own, unless another render runs.
    fn start(&self, work: impl FnOnce(&Inner, &AtomicBool) + Send + 'static) -> Result<(), String> {
        let mut job = self.inner.job.lock().map_err(|_| "renders are broken")?;
        if job.as_ref().is_some_and(|job| !job.thread.is_finished()) {
            return Err("a render runs already".into());
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (inner, stopped) = (self.inner.clone(), stop.clone());
        let thread = std::thread::Builder::new().name("renders".into()).spawn(move || work(&inner, &stopped)).map_err(|e| e.to_string())?;
        *job = Some(Job { stop, thread });
        Ok(())
    }

    /// The picture size for scenes of `scene`'s group.
    fn size(&self, snapshot: &Snapshot, scene: &Scene) -> (i32, i32) {
        let folder = snapshot.groups.get(scene.group).map_or_else(PathBuf::new, |group| group.folder.clone());
        thumbnails::size_for(&folder, &self.inner.mes)
    }
}

impl RenderJobs for Renders {
    fn new_thumbnails(&self) -> Result<(), String> {
        let exe = crate::laterna_render::exe()?;
        let snapshot = self.inner.show.snapshot();
        let with_size = |scene: Scene| {
            let size = self.size(&snapshot, &scene);
            (scene, size)
        };
        let scenes: Vec<(Scene, (i32, i32))> = thumbnails::scenes(&snapshot).into_iter().map(with_size).collect();
        if scenes.is_empty() {
            return Err("there are no scenes".into());
        }
        log::info!("renders: new thumbnails for {} scenes", scenes.len());
        self.start(move |inner, stop| {
            let mut report = Report::new(&inner.show, RenderJobView::start(RenderJobKind::Thumbnails, scenes.len()));
            for (scene, size) in &scenes {
                if !report.each(scene, stop, || thumbnails::renew(&exe, &inner.root, scene, *size, stop)) {
                    return;
                }
            }
            report.change(|job| job.ended(RenderProgress::Done));
        })
    }

    fn measure_audio(&self, song: &str) -> Result<(), String> {
        let exe = crate::laterna_render::exe()?;
        let snapshot = self.inner.show.snapshot();
        let (sound, seconds) = song_file(&snapshot, &self.inner.root, song)?;
        let beat = &snapshot.beat.page.settings;
        let hearing = Hearing { sound, start: audio_gains::start_in(seconds), follow: (beat.attack, beat.release) };
        let scenes: Vec<(Scene, (i32, i32))> = thumbnails::scenes(&snapshot)
            .into_iter()
            .filter(|scene| std::fs::read_to_string(&scene.file).is_ok_and(|text| audio_gains::hears_sound(&scene.file, &text)))
            .map(|scene| {
                let size = audio_gains::size(self.size(&snapshot, &scene));
                (scene, size)
            })
            .collect();
        if scenes.is_empty() {
            return Err("no scene hears sound".into());
        }
        log::info!("renders: audio gains of {} scenes, hearing {} from {:.1} s", scenes.len(), song, hearing.start);
        let song = song.to_string();
        self.start(move |inner, stop| {
            let mut report = Report::new(&inner.show, RenderJobView::start(RenderJobKind::AudioGains, scenes.len()));
            let mut measured = vec![];
            let mut stopped = false;
            for (scene, size) in &scenes {
                let id = SceneId(scene.id.clone());
                let found = report.each(scene, stop, || audio_gains::measure(&exe, &id, &scene.file, *size, &hearing, stop).map(|m| measured.push(m)));
                if !found {
                    stopped = true;
                    break;
                }
            }
            let audio = AudioMeasurement { song, start: hearing.start, seconds: audio_gains::SECONDS, scenes: measure::reactions(&measured) };
            let end = if stopped { RenderProgress::Stopped } else { RenderProgress::Done };
            report.change(|job| job.with_audio(audio).ended(end));
        })
    }

    fn stop(&self) {
        if let Some(job) = self.inner.job.lock().ok().as_ref().and_then(|job| job.as_ref()) {
            job.stop.store(true, Ordering::Relaxed);
        }
    }
}

/// The music player's `song` as a file, and how long it is.
fn song_file(snapshot: &Snapshot, root: &Path, song: &str) -> Result<(PathBuf, f64), String> {
    let missing = || format!("{}: not in the music player", song);
    // (a name the playlist has: one that was checked when it came in)
    snapshot.state.music().songs().iter().find(|s| s.file == song).ok_or_else(missing)?;
    let view = snapshot.songs.iter().find(|view| view.owner == SongOwner::Music && view.file == song).ok_or_else(missing)?;
    let SongFileState::Ready(facts) = &view.state else { return Err(format!("{}: not read yet", song)) };
    let file = match linked_file(song) {
        Some((folder, below)) => snapshot.state.song_folders().find(folder).map(|folder| folder.join(below)).ok_or_else(missing)?,
        None => root.join(MUSIC_FOLDER).join(song),
    };
    Ok((file, facts.seconds))
}

/// What the running render says of itself, to the show.
struct Report<'a> {
    show: &'a SwitcherHandle,
    job: RenderJobView,
}

impl Report<'_> {
    fn new(show: &SwitcherHandle, job: RenderJobView) -> Report<'_> {
        let report = Report { show, job };
        report.send();
        report
    }

    fn change(&mut self, change: impl FnOnce(RenderJobView) -> RenderJobView) {
        self.job = change(self.job.clone());
        self.send();
    }

    fn send(&self) {
        self.show.send(InternalCommand::RenderJob(Some(self.job.clone())));
    }

    /// `render` for `scene`, said before and after; false: stopped (and said so).
    fn each(&mut self, scene: &Scene, stop: &AtomicBool, render: impl FnOnce() -> Result<(), String>) -> bool {
        let stopped = |report: &mut Self| {
            report.change(|job| job.ended(RenderProgress::Stopped));
            false
        };
        if stop.load(Ordering::Relaxed) {
            return stopped(self);
        }
        self.change(|job| job.at(SceneId(scene.id.clone())));
        let outcome = render();
        if stop.load(Ordering::Relaxed) {
            return stopped(self);
        }
        self.change(|job| job.finished(outcome));
        true
    }
}
