//! What each scene cost in the last second it ran (time per frame, CPU part, frames a second, GPU), as the MEs report it
//! from their sources; controllers read it.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use laterna_algo_frametime::Cost;
use parking_lot::Mutex;

use laterna_show_types::ids::SceneId;

/// A scene measured this recently runs now.
const RUNNING: Duration = Duration::from_millis(2500);

/// The last cost of each scene and when it was measured.
#[derive(Default)]
pub struct Costs(Mutex<HashMap<SceneId, (Cost, Instant)>>);

impl Costs {
    pub fn set(&self, scene: &SceneId, cost: Cost) {
        self.0.lock().insert(scene.clone(), (cost, Instant::now()));
    }

    /// The scene's cost when it last ran, and whether it runs now.
    pub fn get(&self, scene: &SceneId) -> Option<(Cost, bool)> {
        self.0.lock().get(scene).map(|(cost, measured)| (*cost, measured.elapsed() < RUNNING))
    }
}
