//! Ops.Cables.* (and their old names Ops.Patch.*): patch functions, callbacks, loading status, UI mode, asset paths.

mod asset_path_url;
mod callback;
mod function;
mod loading_status;
mod ui_mode;

use crate::ops::Registry;
use asset_path_url::asset_path_url;
use callback::callback_v2;
use function::function;
use loading_status::loading_status_v2;
use ui_mode::ui_mode;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Cables.AssetPathURL", asset_path_url);
    r.insert("Ops.Cables.CallBack_v2", callback_v2);
    r.insert("Ops.Cables.Function", function);
    r.insert("Ops.Cables.LoadingStatus_v2", loading_status_v2);
    r.insert("Ops.Cables.UIMode", ui_mode);
    r.insert("Ops.Patch.CallBack_v2", callback_v2);
    r.insert("Ops.Patch.Function", function);
}
