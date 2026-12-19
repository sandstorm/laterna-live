//! The cables editor, served over HTTP: a browser page with cables' own editor UI
//! (cables_ui, built into .deps/editor) in an iframe, editing the patches in
//! the show folder. The page (host.html) answers the editor's TalkerAPI commands the way cables
//! standalone's ElectronEditor does, by POSTing them here; this crate is the file-based backend
//! (cables_electron's electron_api.js, reduced to patches: no project ops, no op development).
//!
//! An HTTP server hands requests here (`Backend::handle`). Patches are the subfolders of the root
//! holding a patch.json, or one level deeper (a show with several MEs: "<ME folder>/<patch>").
//! Routes:
//!   /edit                     list of the show's patches
//!   /edit/<patch>             the editor for one patch (host.html)
//!   /ui/...                   cables_ui's dist folder
//!   /api/ops/ops.core.js      every core op (ops.rs), /api/op/<name or id>.js one op
//!   /api/corelib/<name>       cables corelibs
//!   /patch/<patch>/<file>     the patch's assets (the editor's prefixAssetPath)
//!   POST /api/talker/<cmd>?patch=<patch>   TalkerAPI commands
//!
//! Saving writes `<patch>/patch.json` (with objName on every op, the name ops are loaded by) and
//! sends `ShowCommand::SceneSaved` with the patch name, so the show loads it again. While editing, the page sends each
//! value edited in the editor (`nativeValue`: op id, port, value), passed on as `ValueCommand::Live`, for the
//! running copies (values live, structure on save).

mod op_positions;
pub mod ops;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use laterna_core::api::command::{Command, SceneId, ShowCommand, ValueCommand};
use laterna_core::api::snapshot::ParamValue;
use laterna_core::api::handle::Handle;
use tiny_http::{Header, Method, Request, Response};

use ops::OpCatalog;

const HOST_HTML: &str = include_str!("host.html");

/// Where the built editor and the cables checkout are.
pub struct EditorDeps {
    /// cables_ui/dist
    pub ui_dist: PathBuf,
    /// cables/src (ops)
    pub cables_src: PathBuf,
    /// cables/build/corelibs
    pub corelibs: PathBuf,
    /// talker.js UMD build for host.html
    pub talker: PathBuf,
}

impl EditorDeps {
    /// Finds `.deps` in the working directory or above it (run from the repo or a folder below it).
    pub fn find() -> Result<EditorDeps, String> {
        let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
        for dir in cwd.ancestors() {
            let deps = dir.join(".deps");
            let editor = deps.join("editor");
            if editor.join("cables_ui").join("dist").join("index.html").is_file() {
                return Ok(EditorDeps {
                    ui_dist: editor.join("cables_ui").join("dist"),
                    cables_src: editor.join("cables").join("src"),
                    corelibs: editor.join("cables").join("build").join("corelibs"),
                    talker: editor.join("shared").join("client").join("node_modules").join("talker.js").join("dist").join("umd").join("talker.min.js"),
                });
            }
        }
        Err("the cables editor is not built: run `mise run editor:setup` (builds .deps/editor)".into())
    }
}

struct Ctx {
    root: PathBuf,
    deps: EditorDeps,
    ops: OpCatalog,
    core_bundle: String,
    /// saves and edited values go to the show
    show: Handle,
    settings: parking_lot::Mutex<Value>,
    /// where they are kept across starts
    settings_file: Option<PathBuf>,
}

/// The editor backend for the patches below `root`. Saves and edited values go to the show as commands.
pub struct Backend {
    ctx: Ctx,
}

impl Backend {
    /// `native_ops`: the ops that run natively (the editor marks the others); `settings_file`: where the
    /// editor's user settings are kept across starts.
    pub fn new(root: &Path, native_ops: HashSet<String>, settings_file: Option<PathBuf>, show: Handle) -> Result<Backend, String> {
        let deps = EditorDeps::find()?;
        let ops = OpCatalog::load(&deps.cables_src, native_ops)?;
        let core_bundle = ops.core_bundle();
        Ok(Backend { ctx: Ctx { root: root.to_path_buf(), deps, ops, core_bundle, show, settings: parking_lot::Mutex::new(load_settings(settings_file.as_deref())), settings_file } })
    }

    /// Answers the request if it is one of the editor's routes; else hands it back.
    pub fn handle(&self, req: Request) -> Option<Request> {
        handle(&self.ctx, req)
    }
}

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap()
}

fn mime(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "glb" => "model/gltf-binary",
        "wasm" => "application/wasm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }
}

fn text(req: Request, status: u16, ctype: &str, body: impl Into<Vec<u8>>) {
    let r = Response::from_data(body.into()).with_status_code(status).with_header(header("Content-Type", ctype)).with_header(header("Cache-Control", "no-cache"));
    let _ = req.respond(r);
}

fn not_found(req: Request) {
    text(req, 404, "text/plain", "not found");
}

/// Reads the file `rel` (decoded) below `base`; None when there is none or it is elsewhere: the folder is opened as a
/// capability, so "..", an absolute path or a symlink cannot leave it.
fn read_below(base: &Path, rel: &str) -> Option<Vec<u8>> {
    let dir = cap_std::fs::Dir::open_ambient_dir(base, cap_std::ambient_authority()).ok()?;
    let rel = rel.trim_start_matches('/');
    // (a pipe or a device would block)
    dir.metadata(rel).ok().filter(|m| m.is_file())?;
    dir.read(rel).ok()
}

/// Answers with the file `rel` (as in the URL, percent-encoded) below `base`.
fn file_below(req: Request, base: &Path, rel: &str) {
    let rel = percent_decode(rel);
    match read_below(base, &rel) {
        Some(data) => text(req, 200, mime(&rel), data),
        None => not_found(req),
    }
}

/// A URL path's %XX.
fn percent_decode(s: &str) -> String {
    percent_encoding::percent_decode_str(s).decode_utf8_lossy().into_owned()
}

/// A file this crate itself names.
fn file(req: Request, path: Option<PathBuf>) {
    match path.filter(|p| p.is_file()).and_then(|p| std::fs::read(&p).ok().map(|d| (p, d))) {
        Some((p, data)) => {
            let m = mime(&p.to_string_lossy());
            text(req, 200, m, data);
        }
        None => not_found(req),
    }
}

fn query<'a>(url: &'a str, key: &str) -> Option<String> {
    let q = url.split_once('?')?.1;
    q.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        // in a query a space can be a "+"
        (k == key).then(|| percent_decode(&v.replace('+', " ")))
    })
}

fn handle(ctx: &Ctx, mut req: Request) -> Option<Request> {
    let url = req.url().to_string();
    let path = url.split(['?', '#']).next().unwrap_or("").to_string();
    let method = req.method().clone();
    if method == Method::Post {
        if let Some(cmd) = path.strip_prefix("/api/talker/") {
            let mut body = String::new();
            let _ = req.as_reader().read_to_string(&mut body);
            let data: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
            let patch = query(&url, "patch").unwrap_or_default();
            let r = talker(ctx, &percent_decode(cmd), &patch, data);
            text(req, 200, "application/json", r.to_string());
            return None;
        }
        return Some(req);
    }
    if path == "/edit" || path == "/edit/" {
        text(req, 200, "text/html; charset=utf-8", index_page(ctx));
        return None;
    }
    if let Some(name) = path.strip_prefix("/edit/") {
        let name = percent_decode(name.trim_end_matches('/'));
        if patch_dir(ctx, &name).is_none() {
            {
                not_found(req);
                return None;
            }
        }
        let page = HOST_HTML.replace("__TITLE__", &html_escape(&name)).replace("__PATCH__", &json!(name).to_string()).replace("__CONFIG__", &editor_config(ctx, &name).to_string());
        text(req, 200, "text/html; charset=utf-8", page);
        return None;
    }
    if path == "/host/talker.js" {
        {
            file(req, Some(ctx.deps.talker.clone()));
            return None;
        }
    }
    if let Some(rel) = path.strip_prefix("/ui/") {
        {
            file_below(req, &ctx.deps.ui_dist, rel);
            return None;
        }
    }
    if path == "/api/ops/ops.core.js" {
        text(req, 200, "application/javascript; charset=utf-8", ctx.core_bundle.clone());
        return None;
    }
    if path.starts_with("/api/ops/code/") {
        // project/team/extension op code: patches here use core ops only
        text(req, 200, "application/javascript; charset=utf-8", "");
        return None;
    }
    if let Some(name) = path.strip_prefix("/api/op/layout/") {
        let _ = name;
        {
            text(req, 200, "image/svg+xml", "<svg xmlns=\"http://www.w3.org/2000/svg\"/>");
            return None;
        }
    }
    if let Some(ident) = path.strip_prefix("/api/op/") {
        let ident = percent_decode(ident.trim_end_matches(".js"));
        match ctx.ops.resolve(&ident).and_then(|n| ctx.ops.op_code(&n)) {
            Some(code) => text(req, 200, "application/javascript; charset=utf-8", code),
            None => not_found(req),
        }
        return None;
    }
    if let Some(name) = path.strip_prefix("/api/corelib/") {
        file_below(req, &ctx.deps.corelibs, &format!("{}.js", name.trim_end_matches(".js")));
        return None;
    }
    if path == "/api/changelog.json" {
        {
            text(req, 200, "application/json", json!({"items": [], "ts": 0}).to_string());
            return None;
        }
    }
    if let Some(rest) = path.strip_prefix("/patch/") {
        // "<patch>/<file>" or "<ME folder>/<patch>/<file>"
        let parts: Vec<&str> = rest.splitn(3, '/').collect();
        let (name, file_rel): (String, String) = match parts.as_slice() {
            [a, b, c] if patch_dir(ctx, &percent_decode(&format!("{}/{}", a, b))).is_some() => (format!("{}/{}", a, b), c.to_string()),
            _ => {
                let (a, b) = rest.split_once('/').unwrap_or((rest, ""));
                (a.to_string(), b.to_string())
            }
        };
        let Some(dir) = patch_dir(ctx, &percent_decode(&name)) else {
            not_found(req);
            return None;
        };
        // cables asks for "/assets/<file>" style paths too: the patch folder is its asset folder
        let rel = file_rel.strip_prefix("assets/").filter(|r| !dir.join("assets").exists() && !r.is_empty()).unwrap_or(&file_rel);
        file_below(req, &dir, rel);
        return None;
    }
    if path == "/favicon.ico" {
        {
            file(req, Some(ctx.deps.ui_dist.join("favicon").join("favicon.ico")));
            return None;
        }
    }
    Some(req)
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The show's patches: subfolders of the root with a patch.json
fn patch_names(ctx: &Ctx) -> Vec<String> {
    let subdirs = |d: &Path| -> Vec<(String, PathBuf)> {
        std::fs::read_dir(d)
            .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).filter(|(n, _)| !n.starts_with('.')).collect())
            .unwrap_or_default()
    };
    let mut v = vec![];
    for (name, dir) in subdirs(&ctx.root) {
        if dir.join("patch.json").is_file() {
            v.push(name);
        } else {
            // an ME folder of a show
            v.extend(subdirs(&dir).into_iter().filter(|(_, d)| d.join("patch.json").is_file()).map(|(n, _)| format!("{}/{}", name, n)));
        }
    }
    v.sort_by_key(|s| s.to_lowercase());
    v
}

fn patch_dir(ctx: &Ctx, name: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = name.split('/').collect();
    if parts.len() > 2 || parts.iter().any(|p| p.is_empty() || *p == "." || *p == ".." || p.contains('\\')) {
        return None;
    }
    let d = parts.iter().fold(ctx.root.clone(), |d, p| d.join(p));
    d.join("patch.json").is_file().then_some(d)
}

fn index_page(ctx: &Ctx) -> String {
    let items: String = patch_names(ctx)
        .iter()
        .map(|n| {
            let href = format!("/edit/{}", n.replace(' ', "%20"));
            let img = screenshot_of(ctx, n).map(|f| format!("<img src=\"/patch/{}/{}\" alt=\"\">", n.replace(' ', "%20"), f)).unwrap_or_else(|| "<span class=noimg></span>".into());
            format!("<li><a href=\"{}\">{}<span>{}</span></a></li>", href, img, html_escape(n))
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

fn user() -> Value {
    json!({"_id": "local", "id": "local", "username": "local", "usernameLowercase": "local", "isAdmin": false, "isStaff": false, "isPremium": false})
}

fn build_info(ctx: &Ctx) -> Value {
    let read = |p: PathBuf| std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).unwrap_or(json!({}));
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

fn ok(data: Value) -> Value {
    // electron_api.success(msg, data, raw=true): the data itself, flagged
    match data {
        Value::Object(mut m) => {
            m.insert("success".into(), json!(true));
            Value::Object(m)
        }
        other => other,
    }
}

fn ok_wrapped(data: Value) -> Value {
    json!({"success": true, "msg": "OK", "code": 200, "data": data})
}

fn err(msg: &str, level: &str) -> Value {
    json!({"error": true, "msg": msg, "level": level})
}

fn talker(ctx: &Ctx, cmd: &str, patch: &str, data: Value) -> Value {
    match cmd {
        "getPatch" => get_patch(ctx, patch),
        "savePatch" => save_patch(ctx, patch, &data),
        // not a cables command: host.html forwards the editor's value edits
        "nativeValue" => {
            let s = |k: &str| data.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let (op, port) = (s("op"), s("port"));
            if op.is_empty() || port.is_empty() || patch.is_empty() {
                return err("nativeValue: op, port and patch", "error");
            }
            let value = match ParamValue::from_json(&data["value"]) {
                Ok(v) => v,
                Err(e) => return err(&format!("nativeValue {} {}: {}", op, port, e), "error"),
            };
            ctx.show.send(Command::Values(SceneId(patch.to_string()), ValueCommand::Live { param: format!("port/{}/{}", op, port), value }));
            ok(json!({}))
        }
        "getOpDocsAll" => ok(json!({
            "opDocs": ctx.ops.all_docs(),
            "extensions": [],
            "teamNamespaces": [],
            "libs": [],
            "coreLibs": [],
        })),
        "getOpDocs" => {
            let ident = data.get("opIdentifier").and_then(|v| v.as_str()).or(data.as_str()).unwrap_or("");
            match ctx.ops.resolve(ident) {
                Some(name) => {
                    let base = ops::name_without_version(&name).to_string();
                    let mut docs: Vec<Value> = vec![];
                    if let Some(d) = ctx.ops.doc(&name) {
                        docs.push(d);
                    }
                    for other in ctx.ops.id_to_name.values().filter(|n| **n != name && ops::name_without_version(n) == base) {
                        if let Some(d) = ctx.ops.doc(other) {
                            docs.push(d);
                        }
                    }
                    ok(json!({"opDocs": docs, "content": "No docs yet..."}))
                }
                None => err(&format!("Could not find op: {}", ident), "warn"),
            }
        }
        "getOpInfo" => {
            let ident = data.get("opName").and_then(|v| v.as_str()).unwrap_or("");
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
            let ident = data.get("opname").and_then(|v| v.as_str()).unwrap_or("");
            let name = ctx.ops.resolve(ident).unwrap_or_default();
            let att = data.get("name").and_then(|v| v.as_str()).unwrap_or("");
            ok(json!({"content": ctx.ops.attachment(&name, att).unwrap_or_default()}))
        }
        "getAllProjectOps" | "getRecentPatches" | "getPatchlistPatches" => json!([]),
        "getCollectionOpDocs" => ok(json!({"opDocs": []})),
        "getFilelist" => file_list(ctx, patch, &data),
        "checkProjectUpdated" => ok(json!({"updated": null, "updatedByUser": "local", "buildInfo": build_info(ctx), "maintenance": false, "disallowSave": false})),
        "getChangelog" => ok(json!({"items": [], "ts": 0})),
        "getBuildInfo" => ok(build_info(ctx)),
        "saveUserSettings" => {
            if let Some(s) = data.get("settings") {
                *ctx.settings.lock() = s.clone();
                save_settings(ctx.settings_file.as_deref(), s);
            }
            ok(json!({}))
        }
        "saveScreenshot" => save_screenshot(ctx, patch, &data),
        "getPatchSummary" => ok_wrapped(json!({"title": patch, "allowEdit": true})),
        "checkNumAssetPatches" => ok(json!({"countPatches": 0, "countOps": 0})),
        "errorReport" | "opSaveLayout" | "toggleFav" | "setProjectName" => ok(json!({})),
        _ => {
            log::warn!("editor: no handler for {}", cmd);
            err(&format!("not available in the switcher's editor: {}", cmd), "info")
        }
    }
}

/// The editor's user settings (the UI's preferences), as kept in `file`; the intro tour counts as done.
fn load_settings(file: Option<&Path>) -> Value {
    let mut v = file.and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(|v| v.is_object()).unwrap_or_else(|| json!({}));
    v["introCompleted"] = json!(true);
    v
}

fn save_settings(file: Option<&Path>, s: &Value) {
    if let Some(f) = file {
        let _ = f.parent().map(std::fs::create_dir_all);
        if let Err(e) = std::fs::write(&f, s.to_string()) {
            log::warn!("editor: could not keep the settings in {}: {}", f.display(), e);
        }
    }
}

fn read_patch(ctx: &Ctx, name: &str) -> Result<(PathBuf, Value), String> {
    let dir = patch_dir(ctx, name).ok_or(format!("no such patch: {}", name))?;
    let f = dir.join("patch.json");
    let src = std::fs::read_to_string(&f).map_err(|e| format!("{}: {}", f.display(), e))?;
    let v: Value = serde_json::from_str(&src).map_err(|e| format!("{}: {}", f.display(), e))?;
    Ok((f, v))
}

fn get_patch(ctx: &Ctx, name: &str) -> Value {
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
    let updated = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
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

fn save_patch(ctx: &Ctx, name: &str, data: &Value) -> Value {
    let (file, mut patch) = match read_patch(ctx, name) {
        Ok(p) => p,
        Err(e) => return err(&e, "error"),
    };
    // the editor sends the patch deflated (pako): dataB64 from host.html, or plain ops
    let q: Value = if let Some(b64) = data.get("dataB64").and_then(|v| v.as_str()) {
        let Some(bytes) = base64_decode(b64) else {
            return err("savePatch: bad base64", "error");
        };
        let inflated = match zune_inflate::DeflateDecoder::new(&bytes).decode_zlib() {
            Ok(d) => d,
            Err(e) => return err(&format!("savePatch: inflate: {:?}", e), "error"),
        };
        match serde_json::from_slice(&inflated) {
            Ok(v) => v,
            Err(e) => return err(&format!("savePatch: {}", e), "error"),
        }
    } else {
        data.clone()
    };
    let Some(ops) = q.get("ops").and_then(|o| o.as_array()) else {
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
    if let Some(ui) = q.get("ui") {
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
    ctx.show.send(Command::Show(ShowCommand::SceneSaved(SceneId(name.to_string()))));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    ok(json!({"msg": "PROJECT_SAVED", "updated": now, "updatedByUser": "local"}))
}

/// The editor's patch screenshot (a data URL) as screenshot.<ext> in the patch folder (cables standalone keeps it
/// inside the project file); the start page shows it.
fn save_screenshot(ctx: &Ctx, name: &str, data: &Value) -> Value {
    let Some(dir) = patch_dir(ctx, name) else {
        return err("no such patch", "error");
    };
    let Some(url) = data.get("screenshot").and_then(|v| v.as_str()) else {
        return err("no screenshot", "warn");
    };
    let Some((head, b64)) = url.split_once(";base64,") else {
        return err("screenshot: not a base64 data URL", "warn");
    };
    let ext = match head.trim_start_matches("data:") {
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        _ => "png",
    };
    let Some(bytes) = base64_decode(b64) else {
        return err("screenshot: bad base64", "warn");
    };
    for old in ["png", "jpg", "webp"] {
        let _ = std::fs::remove_file(dir.join(format!("screenshot.{}", old)));
    }
    match std::fs::write(dir.join(format!("screenshot.{}", ext)), bytes) {
        Ok(()) => ok(json!({"msg": "OK"})),
        Err(e) => err(&e.to_string(), "warn"),
    }
}

fn screenshot_of(ctx: &Ctx, name: &str) -> Option<String> {
    ["png", "jpg", "webp"].iter().find(|e| ctx.root.join(name).join(format!("screenshot.{}", e)).is_file()).map(|e| format!("screenshot.{}", e))
}

/// The patch folder's files, in the shape of cables' files_util.getFileInfo list.
fn file_list(ctx: &Ctx, name: &str, data: &Value) -> Value {
    if data.get("source").and_then(|s| s.as_str()) != Some("patch") {
        return json!([]);
    }
    let Some(dir) = patch_dir(ctx, name) else {
        return json!([]);
    };
    let mut out = vec![];
    let mut stack = vec![dir.clone()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let fname = e.file_name().to_string_lossy().into_owned();
            if fname.starts_with('.') || fname == "patch.json" {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let rel = p.strip_prefix(&dir).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            let ext = fname.rsplit('.').next().unwrap_or("").to_lowercase();
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            out.push(json!({
                "d": false, "n": fname, "t": file_type(&ext), "p": rel, "type": file_type(&ext),
                "updated": "", "date": "", "s": size, "size": size, "isReference": false, "isLibraryFile": false,
            }));
        }
    }
    json!(out)
}

fn file_type(ext: &str) -> &'static str {
    match ext {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" => "image",
        "mp3" | "wav" | "ogg" | "m4a" => "audio",
        "mp4" | "webm" | "mov" => "video",
        "glb" | "gltf" | "obj" => "3d json",
        "ttf" | "otf" | "woff" | "woff2" => "font",
        "json" => "json",
        "txt" | "md" | "csv" | "frag" | "vert" | "glsl" => "textfile",
        _ => "unknown",
    }
}

fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    };
    let bytes: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').collect();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= val(*c)? << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_roundtrip() {
        for s in [&b""[..], b"a", b"ab", b"abc", b"abcd", b"\x00\xff\x10"] {
            assert_eq!(base64_decode(&ops::base64(s)).unwrap(), s);
        }
    }

    /// zlib stream with one stored (uncompressed) block, as pako would wrap data
    fn zlib_stored(data: &[u8]) -> Vec<u8> {
        let mut out = vec![0x78, 0x01, 0x01];
        let n = data.len() as u16;
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&(!n).to_le_bytes());
        out.extend_from_slice(data);
        let (mut a, mut b) = (1u32, 0u32);
        for &x in data {
            a = (a + x as u32) % 65521;
            b = (b + a) % 65521;
        }
        out.extend_from_slice(&((b << 16) | a).to_be_bytes());
        out
    }

    /// Needs the built editor (.deps/editor): skipped without it.
    fn ctx(root: &Path) -> Option<(Ctx, laterna_core::api::handle::Owner)> {
        let deps = EditorDeps::find().ok()?;
        let ops = OpCatalog::load(&deps.cables_src, HashSet::from(["Ops.Math.Sum".to_string()])).unwrap();
        let (show, owner) = laterna_core::api::handle::pair();
        Some((Ctx { root: root.to_path_buf(), deps, ops, core_bundle: String::new(), show, settings: parking_lot::Mutex::new(json!({})), settings_file: None }, owner))
    }

    #[test]
    fn patch_roundtrip() {
        let root = std::env::temp_dir().join(format!("cables-editor-test-{}", std::process::id()));
        let dir = root.join("scene");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("patch.json"), r#"{"ops":[{"id":"op1","objName":"Ops.Math.Sum","portsIn":[{"name":"number1","value":2}]}],"settings":{}}"#).unwrap();
        let Some((ctx, saved)) = ctx(&root) else {
            return eprintln!("editor not built, skipped");
        };
        assert!(ctx.ops.len() > 1000, "{} ops", ctx.ops.len());

        // getPatch: the editor finds ops by id
        let p = get_patch(&ctx, "scene");
        let sum_id = ctx.ops.id_of("Ops.Math.Sum").unwrap();
        assert_eq!(p["ops"][0]["opId"], json!(sum_id));
        assert_eq!(p["success"], json!(true));
        assert!(get_patch(&ctx, "../x").get("error").is_some());

        // savePatch: deflated ops from the editor (opId only) come back with objName
        let q = json!({"ops": [{"id": "op1", "opId": sum_id, "portsIn": [{"name": "number1", "value": 5}]}], "ui": {"zoom": 1}});
        let b64 = ops::base64(&zlib_stored(q.to_string().as_bytes()));
        let r = save_patch(&ctx, "scene", &json!({"dataB64": b64}));
        assert_eq!(r["msg"], json!("PROJECT_SAVED"), "{}", r);
        assert_eq!(saved.commands().collect::<Vec<_>>(), [Command::Show(ShowCommand::SceneSaved("scene".into()))]);
        // a value edited in the editor
        talker(&ctx, "nativeValue", "scene", json!({"op": "op1", "port": "number1", "value": 7}));
        assert_eq!(saved.commands().collect::<Vec<_>>(), [Command::Values("scene".into(), ValueCommand::Live { param: "port/op1/number1".into(), value: ParamValue::Float(7.0) })]);
        assert!(talker(&ctx, "nativeValue", "scene", json!({"op": "op1", "port": "number1", "value": null})).get("error").is_some(), "no value");
        let written: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("patch.json")).unwrap()).unwrap();
        assert_eq!(written["ops"][0]["objName"], json!("Ops.Math.Sum"));
        assert_eq!(written["ops"][0]["portsIn"][0]["value"], json!(5));
        assert_eq!(written["settings"], json!({}));

        // docs and op info
        let docs = talker(&ctx, "getOpDocsAll", "scene", json!({}));
        let all = docs["opDocs"].as_array().unwrap();
        assert!(all.iter().any(|d| d["name"] == json!("Ops.Math.Sum") && d["nativeSupport"] == json!(true)));
        assert!(!all.iter().any(|d| d["name"] == json!("Ops.Gl.Texture")), "old versions are not listed");
        let info = talker(&ctx, "getOpInfo", "scene", json!({"opName": "Ops.Math.Sum"}));
        assert_eq!(info["warns"], json!([]));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// CABLES_EDITOR_DUMP=<file> cargo test dump_core_bundle -- --ignored: writes ops.core.js to check it with node --check
    #[test]
    #[ignore]
    fn dump_core_bundle() {
        let Some((ctx, _)) = ctx(Path::new(".")) else {
            return;
        };
        std::fs::write(std::env::var("CABLES_EDITOR_DUMP").unwrap(), ctx.ops.core_bundle()).unwrap();
    }

    #[test]
    fn paths_stay_inside() {
        let root = std::env::temp_dir().join(format!("cn-paths-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let base = root.join("base");
        std::fs::create_dir_all(base.join("a")).unwrap();
        std::fs::write(root.join("secret"), "secret").unwrap();
        std::fs::write(base.join("a/b c+d.png"), "png").unwrap();
        let get = |url: &str| read_below(&base, &percent_decode(url)).map(|d| String::from_utf8(d).unwrap());
        for url in ["a/b%20c+d.png", "a%2fb%20c%2Bd.png", "/a/b%20c+d.png"] {
            assert_eq!(get(url).as_deref(), Some("png"), "{}", url);
        }
        let absolute = root.join("secret").to_string_lossy().replace('/', "%2f");
        for url in ["../secret", "a/../../secret", "%2e%2e/secret", "a/%2E%2e/%2e./secret", "..%2fsecret", "a%2f..%2f..%2fsecret", &absolute, "a", "", "none"] {
            assert_eq!(get(url), None, "{}", url);
        }
        // a link inside is followed, one that leads out is not
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("a/b c+d.png", base.join("in")).unwrap();
            std::os::unix::fs::symlink(root.join("secret"), base.join("out")).unwrap();
            std::os::unix::fs::symlink(&root, base.join("up")).unwrap();
            assert_eq!(get("in").as_deref(), Some("png"));
            assert_eq!(get("out"), None);
            assert_eq!(get("up/secret"), None);
        }
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(query("/a?patch=my%20show&x=1+2%2B3", "patch").as_deref(), Some("my show"));
        assert_eq!(query("/a?patch=my%20show&x=1+2%2B3", "x").as_deref(), Some("1 2+3"));
    }
}
