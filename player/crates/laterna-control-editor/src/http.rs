//! Small HTTP helpers: answers with a status and a type, files below a folder (never outside it), URL decoding.

use std::path::{Path, PathBuf};

use tiny_http::{Header, Request, Response};

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).unwrap()
}

/// The Content-Type of a file, by its extension.
pub(crate) fn mime(path: &str) -> &'static str {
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

/// Answers with `body`; nothing is cached (the editor reloads what changed on disk).
pub(crate) fn text(req: Request, status: u16, content_type: &str, body: impl Into<Vec<u8>>) {
    let response = Response::from_data(body.into())
        .with_status_code(status)
        .with_header(header("Content-Type", content_type))
        .with_header(header("Cache-Control", "no-cache"));
    let _ = req.respond(response);
}

pub(crate) fn not_found(req: Request) {
    text(req, 404, "text/plain", "not found");
}

/// Reads the file `rel` (decoded) below `base`; None when there is none or it is elsewhere: the folder is opened as a
/// capability, so "..", an absolute path or a symlink cannot leave it.
pub(crate) fn read_below(base: &Path, rel: &str) -> Option<Vec<u8>> {
    let dir = cap_std::fs::Dir::open_ambient_dir(base, cap_std::ambient_authority()).ok()?;
    let rel = rel.trim_start_matches('/');
    // (a pipe or a device would block)
    dir.metadata(rel).ok().filter(|m| m.is_file())?;
    dir.read(rel).ok()
}

/// Answers with the file `rel` (as in the URL, percent-encoded) below `base`.
pub(crate) fn file_below(req: Request, base: &Path, rel: &str) {
    let rel = percent_decode(rel);
    match read_below(base, &rel) {
        Some(data) => text(req, 200, mime(&rel), data),
        None => not_found(req),
    }
}

/// A URL path's %XX.
pub(crate) fn percent_decode(s: &str) -> String {
    percent_encoding::percent_decode_str(s).decode_utf8_lossy().into_owned()
}

/// Answers with a file this crate itself names.
pub(crate) fn file(req: Request, path: PathBuf) {
    let data = Some(&path).filter(|p| p.is_file()).and_then(|p| std::fs::read(p).ok());
    match data {
        Some(data) => text(req, 200, mime(&path.to_string_lossy()), data),
        None => not_found(req),
    }
}

/// A query parameter of `url`, decoded.
pub(crate) fn query(url: &str, key: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        // in a query a space can be a "+"
        (name == key).then(|| percent_decode(&value.replace('+', " ")))
    })
}

pub(crate) fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
