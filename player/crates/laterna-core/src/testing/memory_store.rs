//! A `Store` that keeps the state in memory.

use std::sync::Arc;

use parking_lot::Mutex;

use crate::ports::Store;
use crate::show::state::ShowState;

#[derive(Default)]
pub struct MemoryStore {
    state: Mutex<ShowState>,
    saves: Mutex<usize>,
}

impl MemoryStore {
    pub fn new(state: ShowState) -> MemoryStore {
        MemoryStore { state: Mutex::new(state), saves: Mutex::new(0) }
    }

    /// The last state saved.
    pub fn saved(&self) -> ShowState {
        self.state.lock().clone()
    }

    /// How often `save` was called.
    pub fn saves(&self) -> usize {
        *self.saves.lock()
    }
}

impl Store for MemoryStore {
    fn load(&self) -> Result<ShowState, String> {
        Ok(self.state.lock().clone())
    }
    fn save(&self, state: &ShowState) {
        *self.state.lock() = state.clone();
        *self.saves.lock() += 1;
    }
}

impl Store for Arc<MemoryStore> {
    fn load(&self) -> Result<ShowState, String> {
        (**self).load()
    }
    fn save(&self, state: &ShowState) {
        (**self).save(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::brightness::Brightness;

    #[test]
    fn gives_back_what_was_saved() {
        let m = MemoryStore::default();
        let s = m.load().unwrap();
        assert_eq!(s, ShowState::default());
        m.save(&s.with_on_air(&"LED".into(), |me| me.with_brightness(Brightness::new(0.5))));
        assert_eq!((m.load().unwrap().on_air(&"LED".into()).brightness, m.saves()), (Brightness::new(0.5), 1));
    }
}
