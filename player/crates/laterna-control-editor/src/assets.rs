//! The patch folder's files as the editor sees them: its file list, and the thumbnail it saves (the editor's
//! "saveScreenshot").

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde_json::{json, Value};

use crate::backend::Ctx;
use crate::patches::patch_dir;
use crate::talker::{err, ok};

/// The editor's patch screenshot (a data URL, cables' "saveScreenshot") as thumbnail.<ext> in the patch folder (cables standalone keeps it
/// inside the project file); the start page shows it.
pub(crate) fn save_thumbnail(ctx: &Ctx, name: &str, data: &Value) -> Value {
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
    let Ok(bytes) = STANDARD.decode(b64) else {
        return err("screenshot: bad base64", "warn");
    };
    for old in ["png", "jpg", "webp"] {
        let _ = std::fs::remove_file(dir.join(format!("thumbnail.{}", old)));
    }
    match std::fs::write(dir.join(format!("thumbnail.{}", ext)), bytes) {
        Ok(()) => ok(json!({"msg": "OK"})),
        Err(e) => err(&e.to_string(), "warn"),
    }
}

/// The patch folder's files, in the shape of cables' files_util.getFileInfo list.
pub(crate) fn file_list(ctx: &Ctx, name: &str, data: &Value) -> Value {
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
