//! The `Store` port: where the show's state is kept between runs. laterna-store-folder keeps it in the show's
//! folder; `testing::MemoryStore` in memory.

use crate::show_state::ShowState;

pub trait Store: Send + Sync {
    /// The state as last kept (nothing kept yet: the default).
    fn load(&self) -> Result<ShowState, String>;
    /// Keeps `state`. Returns at once: the writing happens elsewhere, later, never in the caller's frame.
    fn save(&self, state: &ShowState);
    /// Returns once everything given to `save` is kept (quitting).
    fn flush(&self) {}
}

pub mod testing {
    //! A store for tests.

    use parking_lot::Mutex;

    use super::*;

    /// Keeps the state in memory: `load` gives what was saved last (at first: what it was made with).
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

    impl Store for std::sync::Arc<MemoryStore> {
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

        #[test]
        fn gives_back_what_was_saved() {
            let m = MemoryStore::default();
            let mut s = m.load().unwrap();
            assert_eq!(s, ShowState::default());
            s.set_brightness("LED", 0.5);
            m.save(&s);
            assert_eq!((m.load().unwrap().brightness("LED"), m.saves()), (0.5, 1));
        }
    }
}
