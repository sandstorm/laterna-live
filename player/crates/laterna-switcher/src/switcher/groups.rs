//! The show's folders of scenes changed while it plays.

use laterna_core::show::config::GroupEdit;

use super::desk::Desk;

impl Desk {
    /// A folder of scenes added or taken out, saved first. No ME stops: a scene on air whose folder goes is shown until
    /// something else is taken, but it is in no list any more. If it cannot be done, the show and show.json are as before.
    pub(super) fn edit_groups(&mut self, edit: &GroupEdit) -> Result<(), String> {
        let config = self.routing.config.clone().ok_or("this show has no show.json to save it in")?;
        if let GroupEdit::Remove { folder } = edit {
            self.no_timeline_needs(folder)?;
        }
        config.save_groups(edit)?;
        let scenes = config.read().and_then(|saved| self.show.catalog.set_groups(saved.groups));
        let count = scenes.inspect_err(|_| drop(config.take_back()))?;
        self.find_timelines();
        log::info!("folders of scenes: {:?}, now {} scenes", edit, count);
        Ok(())
    }

    /// Err: a timeline on air is in the folder or shows scenes of it. It loads them as it plays, so it would go black.
    fn no_timeline_needs(&mut self, folder: &str) -> Result<(), String> {
        self.lock_timelines();
        let (groups, path) = (self.show.catalog.groups(), self.show.catalog.root().join(folder));
        let goes = |id: &str| self.show.catalog.find(id).is_some_and(|scene| groups[scene.group].folder == path);
        for timeline in self.timelines.views(self.clock.clock().seconds()).iter().filter(|timeline| timeline.on_air) {
            let mut clips = timeline.timeline.tracks.iter().flat_map(|track| &track.clips);
            if goes(timeline.scene.as_str()) || clips.any(|clip| goes(clip.scene.as_str())) {
                return Err(format!("the timeline {} is on air and needs {}: take it off program first", timeline.scene.as_str(), folder));
            }
        }
        Ok(())
    }
}
