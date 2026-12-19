//! The editor's routes:
//!   /edit                     list of the show's patches
//!   /edit/<patch>             the editor for one patch (host.html)
//!   /ui/...                   cables_ui's dist folder
//!   /api/ops/ops.core.js      every core op, /api/op/<name or id>.js one op
//!   /api/corelib/<name>       cables corelibs
//!   /patch/<patch>/<file>     the patch's assets (the editor's prefixAssetPath)
//!   POST /api/talker/<cmd>?patch=<patch>   TalkerAPI commands (talker.rs)

use serde_json::{json, Value};
use tiny_http::{Method, Request};

use crate::backend::Ctx;
use crate::http::{file, file_below, not_found, percent_decode, query, text};
use crate::pages::{editor_page, index_page};
use crate::patches::patch_dir;
use crate::talker::talker;

const HTML: &str = "text/html; charset=utf-8";
const JAVASCRIPT: &str = "application/javascript; charset=utf-8";

/// Answers the request if it is one of the editor's routes; else hands it back.
pub(crate) fn route(ctx: &Ctx, req: Request) -> Option<Request> {
    let url = req.url().to_string();
    let path = url.split(['?', '#']).next().unwrap_or("").to_string();
    if *req.method() == Method::Post {
        return match path.strip_prefix("/api/talker/") {
            Some(cmd) => {
                answer_talker(ctx, req, &url, cmd);
                None
            }
            None => Some(req),
        };
    }
    if path == "/edit" || path == "/edit/" {
        text(req, 200, HTML, index_page(ctx));
    } else if let Some(name) = path.strip_prefix("/edit/") {
        let name = percent_decode(name.trim_end_matches('/'));
        match patch_dir(ctx, &name) {
            Some(_) => text(req, 200, HTML, editor_page(ctx, &name)),
            None => not_found(req),
        }
    } else if path == "/host/talker.js" {
        file(req, ctx.deps.talker.clone());
    } else if let Some(rel) = path.strip_prefix("/ui/") {
        file_below(req, &ctx.deps.ui_dist, rel);
    } else if path == "/api/ops/ops.core.js" {
        text(req, 200, JAVASCRIPT, ctx.core_bundle.clone());
    } else if path.starts_with("/api/ops/code/") {
        // project/team/extension op code: patches here use core ops only
        text(req, 200, JAVASCRIPT, "");
    } else if path.starts_with("/api/op/layout/") {
        text(req, 200, "image/svg+xml", "<svg xmlns=\"http://www.w3.org/2000/svg\"/>");
    } else if let Some(ident) = path.strip_prefix("/api/op/") {
        let ident = percent_decode(ident.trim_end_matches(".js"));
        match ctx.ops.resolve(&ident).and_then(|name| ctx.ops.op_code(&name)) {
            Some(code) => text(req, 200, JAVASCRIPT, code),
            None => not_found(req),
        }
    } else if let Some(name) = path.strip_prefix("/api/corelib/") {
        file_below(req, &ctx.deps.corelibs, &format!("{}.js", name.trim_end_matches(".js")));
    } else if path == "/api/changelog.json" {
        text(req, 200, "application/json", json!({"items": [], "ts": 0}).to_string());
    } else if let Some(rest) = path.strip_prefix("/patch/") {
        patch_asset(ctx, req, rest);
    } else if path == "/favicon.ico" {
        file(req, ctx.deps.ui_dist.join("favicon").join("favicon.ico"));
    } else {
        return Some(req);
    }
    None
}

/// POST /api/talker/<cmd>?patch=<patch> with the command's JSON as the body.
fn answer_talker(ctx: &Ctx, mut req: Request, url: &str, cmd: &str) {
    let mut body = String::new();
    let _ = req.as_reader().read_to_string(&mut body);
    let data: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let patch = query(url, "patch").unwrap_or_default();
    let answer = talker(ctx, &percent_decode(cmd), &patch, data);
    text(req, 200, "application/json", answer.to_string());
}

/// /patch/<rest>: "<patch>/<file>" or "<ME folder>/<patch>/<file>", a file of the patch folder.
fn patch_asset(ctx: &Ctx, req: Request, rest: &str) {
    let parts: Vec<&str> = rest.splitn(3, '/').collect();
    let (name, file_rel): (String, String) = match parts.as_slice() {
        [me, scene, file] if patch_dir(ctx, &percent_decode(&format!("{}/{}", me, scene))).is_some() => {
            (format!("{}/{}", me, scene), file.to_string())
        }
        _ => {
            let (scene, file) = rest.split_once('/').unwrap_or((rest, ""));
            (scene.to_string(), file.to_string())
        }
    };
    let Some(dir) = patch_dir(ctx, &percent_decode(&name)) else {
        return not_found(req);
    };
    // cables asks for "/assets/<file>" style paths too: the patch folder is its asset folder
    let without_assets = file_rel.strip_prefix("assets/").filter(|rel| !dir.join("assets").exists() && !rel.is_empty());
    file_below(req, &dir, without_assets.unwrap_or(&file_rel));
}
