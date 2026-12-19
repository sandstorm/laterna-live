//! A `ConfigStore` that keeps the configuration in memory and notes what was saved.

use laterna_algo_frametime::Rate;
use parking_lot::Mutex;
use serde_json::{Map, Value};

use crate::ports::ConfigStore;
use crate::show::config::{MeConfig, MeSpec, ShowConfig};
use crate::show::route::Route;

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
