//! A `ConfigStore` that keeps the configuration in memory and notes what was saved.

use laterna_algo_frametime::FrameRate;
use parking_lot::Mutex;

use crate::show::routing::me_edit::{MeEdit, PictureSide};
use crate::ports::ConfigStore;
use laterna_show_types::ids::MeName;
use crate::show::config::{Group, MeConfig, MeSpec, NewGroup, ShowConfig, ShowMe, ShowMes};
use crate::show::routing::route::Route;
use crate::show::routing::surface::Surface;

/// What a `MemoryConfig` was given to save.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub routes: Option<Vec<Route>>,
    pub surfaces: Option<Vec<Surface>>,
    /// the frame rate of the last `save_for_restart`
    pub frame_rate: Option<FrameRate>,
    /// the MEs of the last `save_for_restart` that had some
    pub mes: Option<Vec<MeEdit>>,
}

/// Keeps a configuration in memory: `read` gives it with the MEs saved since (name, size, DSKs, frame rate; the
/// outputs follow a new name), `saved` what was saved.
pub struct MemoryConfig {
    config: Mutex<ShowConfig>,
    /// the configuration before the last `add_group` or `save_for_restart`
    before: Mutex<Option<ShowConfig>>,
    saved: Mutex<Saved>,
    /// `set_saved_width`
    saved_width: Mutex<Option<PictureSide>>,
}

impl MemoryConfig {
    pub fn new(config: ShowConfig) -> MemoryConfig {
        MemoryConfig { config: Mutex::new(config), before: Default::default(), saved: Default::default(), saved_width: Default::default() }
    }

    /// The MEs saved from now on get this width, whatever is asked for: one no GPU has makes them fail to start.
    pub fn set_saved_width(&self, width: Option<PictureSide>) {
        *self.saved_width.lock() = width;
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
        let mes = config.mes.iter().map(|me| ShowMe { name: me.name.clone(), dsks: me.config.dsks, frame_rate: me.config.frame_rate }).collect();
        Some(ShowMes { frame_rate: config.frame_rate, mes })
    }
    fn save_routes(&self, routes: &[Route], surfaces: &[Surface]) -> Result<(), String> {
        let mut saved = self.saved.lock();
        (saved.routes, saved.surfaces) = (Some(routes.to_vec()), Some(surfaces.to_vec()));
        let mut config = self.config.lock();
        config.route(routes);
        config.surfaces = surfaces.to_vec();
        Ok(())
    }
    fn save_for_restart(&self, routes: &[Route], surfaces: &[Surface], frame_rate: Option<FrameRate>, mes: Option<&[MeEdit]>) -> Result<Vec<(MeName, MeName)>, String> {
        let before = self.config.lock().clone();
        if let Some(mes) = mes {
            let mut edited = mes.iter().map(|me| edited_me(me, &before.mes)).collect::<Result<Vec<_>, _>>()?;
            if let Some(width) = *self.saved_width.lock() {
                edited.iter_mut().for_each(|me| me.config.width = Some(width));
            }
            self.config.lock().mes = edited;
            self.saved.lock().mes = Some(mes.to_vec());
        }
        self.save_routes(routes, surfaces)?;
        if let Some(frame_rate) = frame_rate {
            self.saved.lock().frame_rate = Some(frame_rate);
            self.config.lock().frame_rate = Some(frame_rate);
        }
        *self.before.lock() = Some(before);
        let renamed = |me: &MeEdit| me.was.clone().filter(|was| *was != me.name).map(|was| (was, me.name.clone()));
        Ok(mes.unwrap_or_default().iter().filter_map(renamed).collect())
    }
    fn add_group(&self, NewGroup { name, folder }: &NewGroup) -> Result<(), String> {
        let mut config = self.config.lock();
        *self.before.lock() = Some(config.clone());
        config.groups.push(Group { name: name.clone(), folder: folder.into(), auto_restart: None });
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

/// The ME as asked for: the old one's routes (on the new name), the new settings.
fn edited_me(me: &MeEdit, old_mes: &[MeSpec]) -> Result<MeSpec, String> {
    let old = match &me.was {
        Some(was) => old_mes.iter().find(|spec| spec.name == *was).ok_or(format!("there is no ME {} any more", was))?.clone(),
        None => MeSpec { name: me.name.clone(), config: Default::default(), routes: vec![] },
    };
    let config = MeConfig { width: me.width, height: me.height, dsks: me.dsks, frame_rate: me.frame_rate };
    Ok(MeSpec { routes: old.routes.into_iter().map(|route| route.with_me(&me.name)).collect(), config, name: me.name.clone() })
}
