//! The TalkerAPI commands the editor sends, answered the way cables standalone's electron_api.js does, reduced to
//! patches (no project ops, no op development); plus `nativeValue`, a value edited in the editor.

use laterna_core::show::ids::ControlName;
use laterna_core::api::command::InternalCommand;
use laterna_core::show::ids::SceneId;
use laterna_core::api::snapshot::ParamValue;
use serde_json::{json, Value};

use crate::assets::{file_list, save_thumbnail};
use crate::backend::Ctx;
use crate::ops;
use crate::pages::build_info;
use crate::patch_file::{get_patch, save_patch};
use crate::settings::save_settings;

/// electron_api.success(msg, data, raw=true): the data itself, flagged.
pub(crate) fn ok(data: Value) -> Value {
    match data {
        Value::Object(mut fields) => {
            fields.insert("success".into(), json!(true));
            Value::Object(fields)
        }
        other => other,
    }
}

/// electron_api.success(msg, data): the data wrapped.
fn ok_wrapped(data: Value) -> Value {
    json!({"success": true, "msg": "OK", "code": 200, "data": data})
}

/// An error the editor shows at `level` ("error", "warn", "info").
pub(crate) fn err(msg: &str, level: &str) -> Value {
    json!({"error": true, "msg": msg, "level": level})
}

/// A string field of a command's data, "" when missing.
fn str_field<'a>(data: &'a Value, key: &str) -> &'a str {
    data.get(key).and_then(|v| v.as_str()).unwrap_or("")
}

/// The answer to command `cmd` about `patch`.
pub(crate) fn talker(ctx: &Ctx, cmd: &str, patch: &str, data: Value) -> Value {
    match cmd {
        "getPatch" => get_patch(ctx, patch),
        "savePatch" => save_patch(ctx, patch, &data),
        // not a cables command: host.html forwards the editor's value edits
        "nativeValue" => native_value(ctx, patch, &data),
        "getOpDocsAll" => ok(json!({
            "opDocs": ctx.ops.all_docs(),
            "extensions": [],
            "teamNamespaces": [],
            "libs": [],
            "coreLibs": [],
        })),
        "getOpDocs" => op_docs(ctx, &data),
        "getOpInfo" => {
            let ident = str_field(&data, "opName");
            let name = ctx.ops.resolve(ident).unwrap_or_else(|| ident.to_string());
            let mut warns = vec![];
            if ctx.ops.has(&name) && !ctx.ops.is_native(&name) {
                warns.push(json!({"type": "native", "id": "", "text": "not supported by the native player (Laterna Live): it renders nothing for this op"}));
            }
            ok(json!({"warns": warns, "attachmentFiles": ctx.ops.attachment_files(&name)}))
        }
        "getOpCode" => {
            let ident = data.get("opId").or(data.get("opname")).and_then(|v| v.as_str()).unwrap_or("");
            let name = ctx.ops.resolve(ident).unwrap_or_else(|| ident.to_string());
            let code = ctx.ops.source(&name).unwrap_or_else(|| "//empty file...".into());
            ok(json!({"name": name, "id": data.get("opId").cloned().unwrap_or(Value::Null), "code": code}))
        }
        "opAttachmentGet" => {
            let name = ctx.ops.resolve(str_field(&data, "opname")).unwrap_or_default();
            let attachment = ctx.ops.attachment(&name, str_field(&data, "name"));
            ok(json!({"content": attachment.unwrap_or_default()}))
        }
        "getAllProjectOps" | "getRecentPatches" | "getPatchlistPatches" => json!([]),
        "getCollectionOpDocs" => ok(json!({"opDocs": []})),
        "getFilelist" => file_list(ctx, patch, &data),
        "checkProjectUpdated" => ok(json!({"updated": null, "updatedByUser": "local", "buildInfo": build_info(ctx), "maintenance": false, "disallowSave": false})),
        "getChangelog" => ok(json!({"items": [], "ts": 0})),
        "getBuildInfo" => ok(build_info(ctx)),
        "saveUserSettings" => {
            if let Some(settings) = data.get("settings") {
                *ctx.settings.lock() = settings.clone();
                save_settings(ctx.settings_file.as_deref(), settings);
            }
            ok(json!({}))
        }
        "saveScreenshot" => save_thumbnail(ctx, patch, &data),
        "getPatchSummary" => ok_wrapped(json!({"title": patch, "allowEdit": true})),
        "checkNumAssetPatches" => ok(json!({"countPatches": 0, "countOps": 0})),
        "errorReport" | "opSaveLayout" | "toggleFav" | "setProjectName" => ok(json!({})),
        _ => {
            log::warn!("editor: no handler for {}", cmd);
            err(&format!("not available in the switcher's editor: {}", cmd), "info")
        }
    }
}

/// A value edited in the editor goes to the scene's running copies at once (structure waits for the save).
fn native_value(ctx: &Ctx, patch: &str, data: &Value) -> Value {
    let (op, port) = (str_field(data, "op"), str_field(data, "port"));
    if op.is_empty() || port.is_empty() || patch.is_empty() {
        return err("nativeValue: op, port and patch", "error");
    }
    let value = match ParamValue::from_json(&data["value"]) {
        Ok(v) => v,
        Err(e) => return err(&format!("nativeValue {} {}: {}", op, port, e), "error"),
    };
    let param = format!("port/{}/{}", op, port);
    ctx.show.send(InternalCommand::Live { scene: SceneId(patch.to_string()), param: ControlName(param), value });
    ok(json!({}))
}

/// The docs of an op and of its other versions.
fn op_docs(ctx: &Ctx, data: &Value) -> Value {
    let ident = data.get("opIdentifier").and_then(|v| v.as_str()).or(data.as_str()).unwrap_or("");
    let Some(name) = ctx.ops.resolve(ident) else {
        return err(&format!("Could not find op: {}", ident), "warn");
    };
    let base = ops::name_without_version(&name).to_string();
    let mut docs: Vec<Value> = ctx.ops.doc(&name).into_iter().collect();
    let other_versions = ctx.ops.id_to_name.values().filter(|other| **other != name && ops::name_without_version(other) == base);
    docs.extend(other_versions.filter_map(|other| ctx.ops.doc(other)));
    ok(json!({"opDocs": docs, "content": "No docs yet..."}))
}
