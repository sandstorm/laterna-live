//! A `ConfigStore` that keeps the configuration in memory and notes what was saved.

use laterna_algo_frametime::FrameRate;
use parking_lot::Mutex;
use serde_json::{Map, Value};

use crate::ports::ConfigStore;
use crate::show::config::{Group, GroupEdit, MeConfig, MeName, MeSpec, MultiviewWindow, ShowConfig, ShowMe, ShowMes};
use crate::show::route::Route;

/// What a `MemoryConfig` was given to save.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub routes: Option<Vec<Route>>,
    pub windows: Map<String, Value>,
    /// the multiview's window, once a routing was saved
    pub multiview: Option<MultiviewWindow>,
    pub frame_rate: Option<FrameRate>,
    pub mes: Option<Value>,
}

/// Keeps a configuration in memory: `read` gives it with the MEs saved since (name, size, DSKs, frame rate; the
/// outputs follow a new name), `saved` what was saved.
pub struct MemoryConfig {
    config: Mutex<ShowConfig>,
    /// the configuration before the last `save_mes` or `save_groups`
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
    fn mes(&self) -> Option<ShowMes> {
        let config = self.config.lock();
        let mes = config.mes.iter().map(|me| ShowMe { name: me.name.0.clone(), dsks: me.config.dsks, frame_rate: me.config.frame_rate }).collect();
        Some(ShowMes { frame_rate: config.frame_rate, mes })
    }
    fn save_routes(&self, routes: &[Route], windows: &Map<String, Value>, multiview: Option<&MultiviewWindow>) -> Result<(), String> {
        let mut saved = self.saved.lock();
        saved.routes = Some(routes.to_vec());
        saved.windows.extend(windows.clone());
        saved.multiview = multiview.cloned();
        Ok(())
    }
    fn save_frame_rate(&self, frame_rate: FrameRate) -> Result<(), String> {
        self.saved.lock().frame_rate = Some(frame_rate);
        Ok(())
    }
    fn save_mes(&self, mes: &Value) -> Result<Vec<(MeName, MeName)>, String> {
        self.saved.lock().mes = Some(mes.clone());
        let mut config = self.config.lock();
        let old = config.clone();
        let mut edited = vec![];
        let mut renamed = vec![];
        for me in mes.as_array().ok_or("a list of MEs")? {
            let spec = edited_me(me, &old.mes)?;
            if let Some(was) = me["was"].as_str().filter(|was| spec.name != *was) {
                renamed.push((was.into(), spec.name.clone()));
            }
            edited.push(spec);
        }
        config.mes = edited;
        *self.before.lock() = Some(old);
        Ok(renamed)
    }
    fn save_groups(&self, edit: &GroupEdit) -> Result<(), String> {
        let mut config = self.config.lock();
        *self.before.lock() = Some(config.clone());
        match edit {
            GroupEdit::Add { name, folder } => config.groups.push(Group { name: name.clone(), folder: folder.into(), auto_restart: None }),
            GroupEdit::Remove { folder } => config.groups.retain(|group| !group.folder.ends_with(folder)),
        }
        Ok(())
    }
    fn take_back(&self) -> Result<bool, String> {
        self.saved.lock().mes = None;
        match self.before.lock().take() {
            Some(before) => {
                *self.config.lock() = before;
                Ok(true)
            }
            None => Ok(false),
        }
    }
}

/// An ME as `save_mes` takes it (`{"was", "name", "width", "height", "dsks", "frameRate"}`): the old one's routes (on
/// the new name) and window, the new settings.
fn edited_me(me: &Value, old_mes: &[MeSpec]) -> Result<MeSpec, String> {
    let name = MeName::from(me["name"].as_str().ok_or("an ME without a name")?);
    let old = me["was"].as_str().and_then(|was| old_mes.iter().find(|spec| spec.name == was));
    let mut spec = old.cloned().unwrap_or(MeSpec { name: name.clone(), config: Default::default(), routes: vec![], window: None });
    let number = |key: &str| me[key].as_u64();
    spec.config = MeConfig {
        width: number("width").map(|w| w as i32),
        height: number("height").map(|h| h as i32),
        dsks: number("dsks").map(|k| k as usize),
        frame_rate: serde_json::from_value(me["frameRate"].clone()).ok(),
    };
    for route in spec.routes.iter_mut() {
        route.me = name.clone();
    }
    spec.name = name;
    Ok(spec)
}
