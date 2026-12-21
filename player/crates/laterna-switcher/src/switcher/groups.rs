//! The show gets another folder of scenes while it plays.

use laterna_core::show::config::NewGroup;

use super::desk::Desk;

impl Desk {
    /// One more folder of scenes, saved first. No ME stops. If it cannot be done, the show and show.json are as before.
    pub(super) fn add_group(&mut self, group: &NewGroup) -> Result<(), String> {
        let config = self.routing.config.clone().ok_or("this show has no show.json to save it in")?;
        config.add_group(group)?;
        let scenes = config.read().and_then(|saved| self.show.catalog.set_groups(saved.groups));
        let count = scenes.inspect_err(|_| drop(config.take_back()))?;
        self.find_timelines();
        log::info!("folder of scenes {} added, now {} scenes", group.folder, count);
        Ok(())
    }
}
