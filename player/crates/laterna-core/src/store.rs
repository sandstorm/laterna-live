//! The ports where a show is kept: `Store` for its state between runs (`testing::MemoryStore` keeps it in memory),
//! `ConfigStore` for its configuration (MEs, groups, routing, frame rate).

use serde_json::{Map, Value};
use crate::clock::Rate;

use crate::route::Route;
use crate::show_config::ShowConfig;
use crate::show_state::ShowState;

pub trait Store: Send + Sync {
    /// The state as last kept (nothing kept yet: the default).
    fn load(&self) -> Result<ShowState, String>;
    /// Keeps `state`. Returns at once: the writing happens elsewhere, later, never in the caller's frame.
    fn save(&self, state: &ShowState);
    /// Returns once everything given to `save` is kept (quitting).
    fn flush(&self) {}
}

/// The show's configuration: read once at the start; the routing, the frame rate and the MEs written back when they
/// change while it runs. Writing keeps everything else the configuration holds.
pub trait ConfigStore: Send + Sync {
    fn read(&self) -> Result<ShowConfig, String>;
    /// The MEs as configured, for a page that edits them: {"fps", "mes": [{"name", "keys", "fps"}]}.
    fn mes(&self) -> Option<Value>;
    /// The routing from now on; `windows`: the MEs whose output window changes (null: none any more).
    fn save_routes(&self, routes: &[Route], windows: &Map<String, Value>) -> Result<(), String>;
    fn save_fps(&self, fps: Rate) -> Result<(), String>;
    /// The MEs from now on (as `mes` gives them, with all their settings); the renamed ones, (old, new).
    fn save_mes(&self, mes: &Value) -> Result<Vec<(String, String)>, String>;
    /// The configuration as it was before the last `save_mes`, back in place; false: there was none.
    fn take_back(&self) -> Result<bool, String>;
}

pub mod testing {
    //! A store for tests.

    use parking_lot::Mutex;

    use super::*;
    use crate::show_config::{MeConfig, MeSpec};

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

    /// What a `MemoryConfig` was given to save.
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Saved {
        pub routes: Option<Vec<Route>>,
        pub windows: Map<String, Value>,
        pub fps: Option<Rate>,
        pub mes: Option<Value>,
    }

    /// Keeps a configuration in memory: `read` gives it with the MEs saved since (name, size, keys, frame rate; the
    /// outputs follow a new name), `saved` what was saved.
    pub struct MemoryConfig {
        config: Mutex<ShowConfig>,
        /// the configuration before the last `save_mes`
        before: Mutex<Option<ShowConfig>>,
        saved: Mutex<Saved>,
    }

    impl MemoryConfig {
        pub fn new(config: ShowConfig) -> MemoryConfig {
            MemoryConfig { config: Mutex::new(config), before: Default::default(), saved: Default::default() }
        }

        pub fn saved(&self) -> Saved {
            self.saved.lock().clone()
        }
    }

    impl ConfigStore for MemoryConfig {
        fn read(&self) -> Result<ShowConfig, String> {
            Ok(self.config.lock().clone())
        }
        fn mes(&self) -> Option<Value> {
            let c = self.config.lock();
            let mes: Vec<Value> = c.mes.iter().map(|m| serde_json::json!({"name": m.name, "keys": m.config.keys, "fps": m.config.fps.map(Rate::to_fps_2)})).collect();
            Some(serde_json::json!({"fps": c.fps.map(Rate::to_fps_2), "mes": mes}))
        }
        fn save_routes(&self, routes: &[Route], windows: &Map<String, Value>) -> Result<(), String> {
            let mut s = self.saved.lock();
            s.routes = Some(routes.to_vec());
            s.windows.extend(windows.clone());
            Ok(())
        }
        fn save_fps(&self, fps: Rate) -> Result<(), String> {
            self.saved.lock().fps = Some(fps);
            Ok(())
        }
        fn save_mes(&self, mes: &Value) -> Result<Vec<(String, String)>, String> {
            self.saved.lock().mes = Some(mes.clone());
            let mut c = self.config.lock();
            let old = c.clone();
            let mut out = vec![];
            let mut renamed = vec![];
            for m in mes.as_array().ok_or("a list of MEs")? {
                let name = m["name"].as_str().ok_or("an ME without a name")?.to_string();
                let was = m["was"].as_str();
                let mut spec = was.and_then(|w| old.mes.iter().find(|s| s.name == w)).cloned().unwrap_or(MeSpec { name: name.clone(), config: Default::default(), routes: vec![], window: None });
                let num = |k: &str| m[k].as_u64();
                spec.config = MeConfig { width: num("width").map(|v| v as i32), height: num("height").map(|v| v as i32), keys: num("keys").map(|v| v as usize), fps: m["fps"].as_f64().and_then(Rate::from_fps) };
                for r in spec.routes.iter_mut() {
                    r.me = name.clone();
                }
                if let Some(w) = was.filter(|w| *w != name) {
                    renamed.push((w.to_string(), name.clone()));
                }
                spec.name = name;
                out.push(spec);
            }
            c.mes = out;
            *self.before.lock() = Some(old);
            Ok(renamed)
        }
        fn take_back(&self) -> Result<bool, String> {
            self.saved.lock().mes = None;
            match self.before.lock().take() {
                Some(b) => {
                    *self.config.lock() = b;
                    Ok(true)
                }
                None => Ok(false),
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn gives_back_what_was_saved() {
            let m = MemoryStore::default();
            let s = m.load().unwrap();
            assert_eq!(s, ShowState::default());
            m.save(&s.with_brightness("LED", 0.5));
            assert_eq!((m.load().unwrap().brightness("LED"), m.saves()), (0.5, 1));
        }
    }
}
