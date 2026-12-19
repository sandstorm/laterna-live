//! The small parts of HTTP every route uses: headers, JSON in and out, the query, content types.

use serde::Serialize;
use serde_json::Value;
use tiny_http::{Header, Request, Response};

pub(crate) fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).unwrap()
}

/// `value` as JSON, not cached.
pub(crate) fn json_response(request: Request, value: &impl Serialize) {
    json_text_response(request, &serde_json::to_string(value).unwrap_or_default());
}

/// JSON text, not cached.
pub(crate) fn json_text_response(request: Request, text: &str) {
    let _ = request.respond(Response::from_string(text).with_header(header("Content-Type", "application/json")).with_header(header("Cache-Control", "no-cache")));
}

/// A page, not cached.
pub(crate) fn html_response(page: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(page).with_header(header("Content-Type", "text/html; charset=utf-8")).with_header(header("Cache-Control", "no-cache"))
}

/// The request's body as JSON (Null: none, or not JSON).
pub(crate) fn json_body(request: &mut Request) -> Value {
    let mut body = String::new();
    let _ = request.as_reader().read_to_string(&mut body);
    serde_json::from_str(&body).unwrap_or(Value::Null)
}

pub(crate) fn not_found(request: Request) {
    let _ = request.respond(Response::from_string("not found").with_status_code(404).with_header(header("Content-Type", "text/plain")));
}

/// The content type of a file, by its extension.
pub(crate) fn mime(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// A value of the URL's query, %XX decoded.
pub(crate) fn query(url: &str, key: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        // in a query a space can be a "+"
        (name == key).then(|| percent_encoding::percent_decode_str(&value.replace('+', " ")).decode_utf8_lossy().into_owned())
    })
}
