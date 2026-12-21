//! The PIN everything needs: in the address printed at start (`?pin=1234`), kept by the browser in a cookie, the same
//! on every start (a bookmark keeps working).

use std::path::PathBuf;

use tiny_http::{Request, Response};

use crate::http::{header, query};

/// The cookie that keeps the PIN.
const COOKIE: &str = "cnpin";

/// The PIN: `--pin` (and remembered), else the remembered one, else a new random one (remembered). Kept in `file`.
pub fn persistent_pin(cli: Option<String>, file: Option<PathBuf>) -> String {
    let saved = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let pin = cli.or_else(|| saved.clone()).unwrap_or_else(random_pin);
    if let (Some(file), true) = (&file, saved.as_ref() != Some(&pin)) {
        let _ = file.parent().map(std::fs::create_dir_all);
        if let Err(e) = std::fs::write(file, &pin) {
            log::warn!("web: could not remember the PIN in {}: {}", file.display(), e);
        }
    }
    pin
}

/// A 4-digit PIN from the clock.
pub fn random_pin() -> String {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(4711, |d| d.as_nanos() as u64);
    let mixed = nanos.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) >> 33;
    format!("{:04}", mixed % 10000)
}

/// `request` (at `url`) carries the PIN: in the address or in the cookie.
pub(crate) fn authorized(request: &Request, url: &str, pin: &str) -> bool {
    query(url, "pin").as_deref() == Some(pin) || cookie_pin(request).as_deref() == Some(pin)
}

fn cookie_pin(request: &Request) -> Option<String> {
    let cookie = request.headers().iter().find(|h| h.field.equiv("Cookie"))?;
    cookie.value.as_str().split(';').find_map(|pair| pair.trim().strip_prefix(COOKIE)?.strip_prefix('=').map(String::from))
}

/// The header that keeps the PIN in the browser for a year.
pub(crate) fn set_cookie(pin: &str) -> tiny_http::Header {
    header("Set-Cookie", &format!("{}={}; Path=/; Max-Age=31536000; SameSite=Lax", COOKIE, pin))
}

/// The answer without the PIN: a page that asks for it.
pub(crate) fn ask_for_pin(request: Request) {
    let page = "<!DOCTYPE html><meta charset=utf-8><meta name=viewport content='width=device-width'><title>PIN</title>\
        <body style='font:18px system-ui;background:#0c0c0c;color:#e8e8e8;margin:2em'><h1>PIN needed</h1>\
        <p>Open the address the switcher prints at start (it ends in <code>?pin=…</code>).</p>\
        <form><input name=pin inputmode=numeric autofocus style='font-size:24px;width:6em;padding:6px 10px;background:#111;color:inherit;border:1px solid #3a3a3a;border-radius:4px'> <button style='font-size:24px;padding:6px 18px;background:#ececec;color:#000;border:0;border-radius:4px'>OK</button></form>";
    let _ = request.respond(Response::from_string(page).with_status_code(403).with_header(header("Content-Type", "text/html; charset=utf-8")));
}
