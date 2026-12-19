//! What each scene cost in the last second it ran (time per frame, CPU part, frames a second, GPU), as the MEs report it
//! from their sources; control surfaces read it.

use std::collections::HashMap;
use std::time::Instant;

use laterna_algo_frametime::Cost;
use parking_lot::Mutex;

#[derive(Default)]
pub struct Costs(Mutex<HashMap<String, (Cost, Instant)>>);

impl Costs {
    pub fn set(&self, id: &str, c: Cost) {
        self.0.lock().insert(id.to_string(), (c, Instant::now()));
    }

    /// The scene's cost when it last ran, and whether it runs now (measured in the last 2.5 s).
    pub fn get(&self, id: &str) -> Option<(Cost, bool)> {
        self.0.lock().get(id).map(|(c, t)| (*c, t.elapsed() < std::time::Duration::from_millis(2500)))
    }
}
