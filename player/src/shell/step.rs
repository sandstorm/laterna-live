//! One frame of the main thread: the switcher's news, keys, the script, the multiview.

use laterna_switcher::switcher::Ending;

use super::keys::script_key;
use super::Shell;

impl Shell {
    /// One frame of the main thread: keys, the script, the multiview.
    pub(super) fn step(&mut self) {
        let Some(r) = &self.running else { return };
        r.switcher.alive();
        match r.switcher.ending() {
            Some(Ending::Measured) => self.quit = true,
            Some(Ending::Restart) => self.restart = true,
            None => {}
        }
        let rebuilt = r.switcher.rebuilt();
        if !rebuilt.is_empty() {
            self.mes_rebuilt(&rebuilt);
        }
        if self.restart {
            crate::restart::again();
            self.quit = true;
        }
        let now = self.started.elapsed().as_secs_f64();
        if self.quit || self.opts.seconds.is_some_and(|s| now >= s) || crate::stop::asked() {
            self.quit = true;
            return;
        }
        for k in std::mem::take(&mut self.pending) {
            self.key(k);
        }
        let mut snap = std::mem::take(&mut self.snap_pending);
        while self.script.first().is_some_and(|(t, _)| *t <= now) {
            let (_, k) = self.script.remove(0);
            match k.as_str() {
                "snap" => snap = true, // after this frame's multiview
                k => {
                    if let Some(a) = script_key(k) {
                        self.key(a);
                    }
                }
            }
        }
        self.draw(snap);
    }
}
