//! One frame of the main thread: the switcher's news, keys, the multiview.

use laterna_switcher::switcher::Ending;

use super::Shell;

impl Shell {
    /// One frame of the main thread: keys, the multiview.
    pub(super) fn step(&mut self) {
        let Some(r) = &self.running else { return };
        r.switcher.alive();
        match r.switcher.ending() {
            Some(Ending::Measured) => self.quitting.quit = true,
            Some(Ending::Restart) => self.quitting.restart = true,
            None => {}
        }
        let rebuilt = r.switcher.rebuilt();
        if !rebuilt.is_empty() {
            self.mes_rebuilt(&rebuilt);
        }
        if self.quitting.restart {
            crate::restart::again();
            self.quitting.quit = true;
        }
        let now = self.started.elapsed().as_secs_f64();
        if self.quitting.quit || self.opts.seconds.is_some_and(|s| now >= s) || crate::stop::asked() {
            self.quitting.quit = true;
            return;
        }
        for k in std::mem::take(&mut self.keys.pending) {
            self.key(k);
        }
        let screenshot = std::mem::take(&mut self.keys.screenshot);
        self.draw(screenshot);
    }
}
