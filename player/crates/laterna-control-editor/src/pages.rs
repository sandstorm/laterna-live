//! The two HTML pages: the list of patches (/edit) and the editor for one (/edit/<patch>, host.html with the
//! editor's configuration filled in).

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::backend::Ctx;
use crate::http::html_escape;
use crate::patches::{patch_names, screenshot_of};

const HOST_HTML: &str = include_str!("host.html");

/// The start page: every patch with its screenshot.
pub(crate) fn index_page(ctx: &Ctx) -> String {
    let items: String = patch_names(ctx)
        .iter()
        .map(|name| {
            let url_name = name.replace(' ', "%20");
            let img = match screenshot_of(ctx, name) {
                Some(file) => format!("<img src=\"/patch/{}/{}\" alt=\"\">", url_name, file),
                None => "<span class=noimg></span>".into(),
            };
            format!("<li><a href=\"/edit/{}\">{}<span>{}</span></a></li>", url_name, img, html_escape(name))
        })
        .collect();
    format!(
        "<!DOCTYPE html><html><head><meta charset=utf-8><title>cables editor · {root}</title><style>\
         body{{font:15px/1.5 system-ui,sans-serif;background:#1d1d1d;color:#ddd;margin:2em}}a{{color:#f0d164;text-decoration:none}} ul{{list-style:none;padding:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:16px}} li a{{display:block}}li img,.noimg{{display:block;width:100%;aspect-ratio:16/9;object-fit:cover;background:#2a2a2a;border-radius:4px;margin-bottom:4px}}</style></head>\
         <body><h1>{root}</h1><p>Open a patch in the cables editor. Saving reloads it in the switcher.</p><ul>{items}</ul></body></html>",
        root = html_escape(&ctx.root.display().to_string()),
        items = items
    )
}

/// host.html for one patch.
pub(crate) fn editor_page(ctx: &Ctx, name: &str) -> String {
    HOST_HTML
        .replace("__TITLE__", &html_escape(name))
        .replace("__PATCH__", &json!(name).to_string())
        .replace("__CONFIG__", &editor_config(ctx, name).to_string())
}

/// The one user there is.
pub(crate) fn user() -> Value {
    json!({"_id": "local", "id": "local", "username": "local", "usernameLowercase": "local", "isAdmin": false, "isStaff": false, "isPremium": false})
}

/// The build info of the editor UI and of cables core.
pub(crate) fn build_info(ctx: &Ctx) -> Value {
    let read = |path: PathBuf| {
        let text = std::fs::read_to_string(path).ok();
        text.and_then(|s| serde_json::from_str::<Value>(&s).ok()).unwrap_or(json!({}))
    };
    let ui = read(ctx.deps.ui_dist.join("buildinfo.json"));
    let core = read(ctx.deps.cables_src.parent().unwrap_or(Path::new(".")).join("build").join("buildinfo.json"));
    json!({"ui": ui, "core": core, "api": {}})
}

/// EditorParams.config (see cables_electron's electron_editor.js); urlCables/urlSandbox are filled in by
/// host.html with its own origin.
fn editor_config(ctx: &Ctx, name: &str) -> Value {
    json!({
        "isTrustedPatch": true,
        "user": user(),
        "usersettings": {"settings": ctx.settings.lock().clone()},
        "isDevEnv": false,
        "env": "local",
        "patchId": name,
        "patchVersion": "",
        "socketcluster": {},
        "remoteClient": false,
        "buildInfo": build_info(ctx),
        "patchConfig": {
            "allowEdit": true,
            "prefixAssetPath": format!("/patch/{}/", name),
        }
    })
}
