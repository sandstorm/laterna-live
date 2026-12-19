//! `Backend`: the editor's backend for the patches below a folder, and what every request handler gets (`Ctx`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use laterna_core::api::handle::SwitcherHandle;
use parking_lot::Mutex;
use serde_json::Value;
use tiny_http::Request;

use crate::deps::EditorDeps;
use crate::ops::OpCatalog;
use crate::routes::route;
use crate::settings::load_settings;

/// What the request handlers share.
pub(crate) struct Ctx {
    /// the show's folder: the scenes below it are the patches
    pub(crate) root: PathBuf,
    pub(crate) deps: EditorDeps,
    pub(crate) ops: OpCatalog,
    /// ops.core.js, built once
    pub(crate) core_bundle: String,
    /// saves and edited values go to the show
    pub(crate) show: SwitcherHandle,
    /// the editor UI's preferences
    pub(crate) settings: Mutex<Value>,
    /// where they are kept across starts
    pub(crate) settings_file: Option<PathBuf>,
}

/// The editor backend for the patches below `root`. Saves and edited values go to the show as commands.
pub struct Backend {
    ctx: Ctx,
}

impl Backend {
    /// `native_ops`: the ops that run natively (the editor marks the others); `settings_file`: where the
    /// editor's user settings are kept across starts.
    pub fn new(root: &Path, native_ops: HashSet<String>, settings_file: Option<PathBuf>, show: SwitcherHandle) -> Result<Backend, String> {
        let deps = EditorDeps::find()?;
        let ops = OpCatalog::load(&deps.cables_src, native_ops)?;
        let core_bundle = ops.core_bundle();
        let settings = Mutex::new(load_settings(settings_file.as_deref()));
        let ctx = Ctx { root: root.to_path_buf(), deps, ops, core_bundle, show, settings, settings_file };
        Ok(Backend { ctx })
    }

    /// Answers the request if it is one of the editor's routes; else hands it back.
    pub fn handle(&self, req: Request) -> Option<Request> {
        route(&self.ctx, req)
    }
}
