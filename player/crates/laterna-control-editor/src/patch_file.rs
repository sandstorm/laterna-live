//! A patch.json read for the editor (with op ids and positions it needs) and written back from it (with op names,
//! the name ops are loaded by); a save tells the show to load the scene again.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use laterna_core::api::command::InternalCommand;
use laterna_show_types::ids::SceneId;
use serde_json::{json, Value};

use crate::backend::Ctx;
use crate::op_positions;
use crate::pages::user;
use crate::patches::read_patch;
use crate::talker::{err, ok};

/// getPatch: the patch as a cables project.
pub(crate) fn get_patch(ctx: &Ctx, name: &str) -> Value {
    let (file, mut patch) = match read_patch(ctx, name) {
        Ok(p) => p,
        Err(e) => return err(&e, "error"),
    };
    // the editor looks ops up by id: patches written by PatchBuilder only name them
    if let Some(ops) = patch.get_mut("ops").and_then(|o| o.as_array_mut()) {
        for op in ops.iter_mut() {
            if op.get("opId").is_none() {
                if let Some(id) = op.get("objName").and_then(|n| n.as_str()).and_then(|n| ctx.ops.id_of(n)) {
                    op["opId"] = json!(id);
                }
            }
        }
        // generated patches have no op positions: lay them out (saved from the editor, they keep them)
        op_positions::place_missing(ops);
    }
    let modified = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
    let since_epoch = modified.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    let updated = since_epoch.map_or(0, |d| d.as_millis() as u64);
    let mut project = json!({
        "_id": name, "shortId": name, "name": name, "description": "",
        "userId": "local", "cachedUsername": "local", "created": updated, "updated": updated,
        "visibility": "private", "ops": [], "settings": {"licence": "none"},
        "userList": [user()], "teams": [], "log": [], "tags": [],
    });
    if let Value::Object(m) = patch {
        for (k, v) in m {
            project[k] = v;
        }
    }
    project["allowEdit"] = json!(true);
    project["summary"] = json!({"title": name, "allowEdit": true});
    ok(project)
}

/// The ops and UI state the editor sends: deflated (pako) as `dataB64` from host.html, or plain.
fn sent_patch(data: &Value) -> Result<Value, String> {
    let Some(encoded) = data.get("dataB64").and_then(|v| v.as_str()) else {
        return Ok(data.clone());
    };
    let bytes = STANDARD.decode(encoded).map_err(|e| format!("savePatch: bad base64: {}", e))?;
    let inflated = zune_inflate::DeflateDecoder::new(&bytes).decode_zlib().map_err(|e| format!("savePatch: inflate: {:?}", e))?;
    serde_json::from_slice(&inflated).map_err(|e| format!("savePatch: {}", e))
}

/// savePatch: the editor's ops and UI state into patch.json, then `SceneSaved`.
pub(crate) fn save_patch(ctx: &Ctx, name: &str, data: &Value) -> Value {
    let (file, mut patch) = match read_patch(ctx, name) {
        Ok(p) => p,
        Err(e) => return err(&e, "error"),
    };
    let sent = match sent_patch(data) {
        Ok(sent) => sent,
        Err(e) => return err(&e, "error"),
    };
    let Some(ops) = sent.get("ops").and_then(|o| o.as_array()) else {
        return err("savePatch: no ops", "error");
    };
    let mut ops = ops.clone();
    // filter imported (blueprint) ops like cables does; name every op (ops are loaded by name)
    ops.retain(|op| op.get("storage").and_then(|s| s.get("blueprint")).is_none());
    for op in ops.iter_mut() {
        if let Some(name) = op.get("opId").and_then(|i| i.as_str()).and_then(|i| ctx.ops.resolve(i)) {
            op["objName"] = json!(name);
        }
    }
    patch["ops"] = json!(ops);
    if let Some(ui) = sent.get("ui") {
        patch["ui"] = ui.clone();
    }
    let out = match serde_json::to_string_pretty(&patch) {
        Ok(s) => s,
        Err(e) => return err(&e.to_string(), "error"),
    };
    // write + rename: a reader never sees a half-written file
    let tmp = file.with_extension("json.saving");
    if let Err(e) = std::fs::write(&tmp, out).and_then(|_| std::fs::rename(&tmp, &file)) {
        return err(&format!("{}: {}", file.display(), e), "error");
    }
    ctx.show.send(InternalCommand::SceneSaved(SceneId(name.to_string())));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    ok(json!({"msg": "PROJECT_SAVED", "updated": now, "updatedByUser": "local"}))
}
