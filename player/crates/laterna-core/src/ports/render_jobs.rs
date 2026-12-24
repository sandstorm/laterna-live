//! `RenderJobs`: the renders Setup ("Show") starts: new thumbnails, the audio gains measured. laterna-control-renders runs them (it
//! knows laterna-render and the disk); how far one is, the page reads in the snapshot (`Snapshot::render_job`).

pub trait RenderJobs: Send + Sync {
    /// Every scene's thumbnail anew. Err: it cannot start (another render runs, laterna-render is missing).
    fn new_thumbnails(&self) -> Result<(), String>;
    /// How strongly each scene that hears sound reacts to a stretch of `song` (a song of the music player, as it names
    /// it), and the gains that even them out. Err: it cannot start.
    fn measure_audio(&self, song: &str) -> Result<(), String>;
    /// The render that runs ends (its process too).
    fn stop(&self);
}
