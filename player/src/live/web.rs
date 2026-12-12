//! The switcher's web server: the control surface (control.html, for a browser or an iPad on the LAN) and the
//! cables editor (editor/). Everything needs the PIN: the address printed at start carries it
//! (`?pin=1234`), the page keeps it in a cookie.
//!
//!   /                 control surface
//!   GET  /api/state   buses, patches, tally, log (the page polls it)
//!   POST /api/act     {"bus": 0, "action": "cue", "index": 2}   (DSK actions: "dsk": 0 or 1)
//!   POST /api/layout  {"bus": 0, "layout": {"order": [...], "sections": {"scenes": [...], "keys": [...]},
//!                     "stars": {"scene": [...], "dsk1": [...], "dsk2": [...]}}}: the page's sections, column order
//!                     and stars (patch names), saved as <bus folder>/layout.json (the page still reads the older
//!                     {order, scene, key})
//!   /edit, /edit/...  the editor (editor::Backend), /patch/... patch files (thumbnails)

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use tiny_http::{Method, Request, Response, Server};

use super::bus::{BusView, Log};
use super::Action;
use crate::editor::{self, Backend};

const CONTROL_HTML: &str = include_str!("control.html");

/// What the page shows of a bus.
pub struct BusInfo {
    pub name: String,
    /// the bus folder relative to the editor root ("" when the root is the bus folder)
    pub edit_prefix: String,
    pub size: (i32, i32),
    pub view: Arc<Mutex<BusView>>,
    /// the bus folder (layout.json)
    pub folder: PathBuf,
}

const LAYOUT: &str = "layout.json";

/// The page's layout for a bus (see clean_layout), or null.
fn read_layout(folder: &std::path::Path) -> Value {
    std::fs::read_to_string(folder.join(LAYOUT)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(|v| v.is_object()).unwrap_or(Value::Null)
}

/// Keeps the name lists only: {order, sections: {scenes, keys}, stars: {scene, dsk1, dsk2, …}}.
fn clean_layout(v: &Value) -> Option<Value> {
    let list = |v: &Value, k: &str| -> Option<Vec<String>> { v.get(k)?.as_array()?.iter().map(|x| x.as_str().map(String::from)).collect() };
    let sections = v.get("sections")?;
    let mut stars = serde_json::Map::new();
    for (k, _) in v.get("stars")?.as_object()? {
        if k == "scene" || k.strip_prefix("dsk").is_some_and(|n| n.parse::<u8>().is_ok()) {
            stars.insert(k.clone(), json!(list(&v["stars"], k)?));
        }
    }
    Some(json!({"order": list(v, "order")?, "sections": {"scenes": list(sections, "scenes")?, "keys": list(sections, "keys")?}, "stars": stars}))
}

pub struct Shared {
    pub buses: Vec<BusInfo>,
    pub active: Arc<AtomicUsize>,
    pub log: Log,
    /// the editor's root (thumbnails: <root>/<prefix>/<patch>/screenshot.png)
    pub edit_root: Option<PathBuf>,
    pub switches: Arc<super::Switches>,
}

/// (bus, action) from the page; bus None = the active one
pub type WebAct = (Option<usize>, Action);

/// Starts the server; returns the address to print (with the PIN) and the port.
pub fn start(addr: &str, pin: String, editor: Option<Backend>, shared: Arc<Shared>, acts: Sender<WebAct>) -> Result<(String, u16), String> {
    let server = Server::http(addr).map_err(|e| format!("web: {}: {}", addr, e))?;
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(8600);
    let host = if addr.starts_with("127.") || addr.starts_with("localhost") { "127.0.0.1".to_string() } else { lan_ip().unwrap_or_else(|| "127.0.0.1".into()) };
    let server = Arc::new(server);
    let editor = Arc::new(editor);
    let pin = Arc::new(pin);
    for _ in 0..4 {
        let (server, editor, shared, acts, pin) = (server.clone(), editor.clone(), shared.clone(), acts.clone(), pin.clone());
        std::thread::spawn(move || {
            for req in server.incoming_requests() {
                handle(req, &pin, editor.as_ref().as_ref(), &shared, &acts);
            }
        });
    }
    let mut url = format!("http://{}:{}/?pin={}", host, port, pin);
    if host != "127.0.0.1" {
        if let Some(name) = local_name() {
            // the name stays when the LAN address changes (DHCP): the one to bookmark
            url = format!("http://{}:{}/?pin={}   or   {}", name, port, pin, url);
        }
    }
    Ok((url, port))
}

/// The address other devices reach this machine at (the interface of the default route; nothing is sent).
fn lan_ip() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    Some(s.local_addr().ok()?.ip().to_string())
}

/// This machine's name on the LAN (Bonjour / mDNS: "<name>.local").
fn local_name() -> Option<String> {
    let mut buf = [0u8; 256];
    if unsafe { libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) } != 0 {
        return None;
    }
    let n = std::ffi::CStr::from_bytes_until_nul(&buf).ok()?.to_str().ok()?.trim().to_string();
    if n.is_empty() || n == "localhost" {
        return None;
    }
    Some(if n.contains('.') { n } else { format!("{}.local", n) })
}

/// The PIN, the same on every start so a bookmark keeps working: `--pin` (and remembered), else the remembered
/// one, else a new random one (remembered). Kept in ~/.config/cables-native/switcher-pin.
pub fn persistent_pin(cli: Option<String>) -> String {
    let file = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|d| d.join("cables-native").join("switcher-pin"));
    let saved = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let pin = cli.or_else(|| saved.clone()).unwrap_or_else(random_pin);
    if let (Some(f), true) = (&file, saved.as_ref() != Some(&pin)) {
        let _ = f.parent().map(std::fs::create_dir_all);
        if let Err(e) = std::fs::write(f, &pin) {
            eprintln!("web: could not remember the PIN in {}: {}", f.display(), e);
        }
    }
    pin
}

/// A 4-digit PIN from the clock.
pub fn random_pin() -> String {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(4711, |d| d.as_nanos() as u64);
    let n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) >> 33;
    format!("{:04}", n % 10000)
}

fn cookie_pin(req: &Request) -> Option<String> {
    let h = req.headers().iter().find(|h| h.field.equiv("Cookie"))?;
    h.value.as_str().split(';').find_map(|kv| kv.trim().strip_prefix("cnpin=").map(String::from))
}

fn handle(mut req: Request, pin: &str, editor: Option<&Backend>, shared: &Shared, acts: &Sender<WebAct>) {
    let url = req.url().to_string();
    let path = url.split(['?', '#']).next().unwrap_or("").to_string();
    let query_pin = editor::query(&url, "pin");
    let authed = query_pin.as_deref() == Some(pin) || cookie_pin(&req).as_deref() == Some(pin);
    if !authed {
        let page = "<!DOCTYPE html><meta charset=utf-8><meta name=viewport content='width=device-width'><title>PIN</title>\
            <body style='font:18px system-ui;background:#1d1d1d;color:#ddd;margin:2em'><h1>PIN needed</h1>\
            <p>Open the address the switcher prints at start (it ends in <code>?pin=…</code>).</p>\
            <form><input name=pin inputmode=numeric autofocus style='font-size:24px;width:6em'> <button style='font-size:24px'>OK</button></form>";
        let _ = req.respond(Response::from_string(page).with_status_code(403).with_header(editor::header("Content-Type", "text/html; charset=utf-8")));
        return;
    }
    let set_cookie = query_pin.is_some();
    let cookie = editor::header("Set-Cookie", &format!("cnpin={}; Path=/; Max-Age=31536000; SameSite=Lax", pin));

    if path == "/" && *req.method() == Method::Get {
        let mut r = Response::from_string(CONTROL_HTML).with_header(editor::header("Content-Type", "text/html; charset=utf-8")).with_header(editor::header("Cache-Control", "no-cache"));
        if set_cookie {
            r = r.with_header(cookie);
        }
        let _ = req.respond(r);
        return;
    }
    if path == "/api/state" {
        let body = state(shared, editor.is_some()).to_string();
        let _ = req.respond(Response::from_string(body).with_header(editor::header("Content-Type", "application/json")).with_header(editor::header("Cache-Control", "no-cache")));
        return;
    }
    if path == "/api/act" && *req.method() == Method::Post {
        let mut body = String::new();
        let _ = req.as_reader().read_to_string(&mut body);
        let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        let bus = v.get("bus").and_then(|b| b.as_u64()).map(|b| b as usize);
        let index = v.get("index").and_then(|b| b.as_u64()).map(|b| b as usize);
        let dsk = v.get("dsk").and_then(|b| b.as_u64()).map(|b| b as usize);
        let r = match parse_action(v.get("action").and_then(|a| a.as_str()).unwrap_or(""), index, dsk) {
            Some(a) => {
                let _ = acts.send((bus, a));
                json!({"ok": true})
            }
            None => json!({"ok": false, "error": "unknown action"}),
        };
        let _ = req.respond(Response::from_string(r.to_string()).with_header(editor::header("Content-Type", "application/json")));
        return;
    }
    if path == "/api/layout" && *req.method() == Method::Post {
        let mut body = String::new();
        let _ = req.as_reader().read_to_string(&mut body);
        let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        let bus = v.get("bus").and_then(|b| b.as_u64()).and_then(|b| shared.buses.get(b as usize));
        let r = match (bus, v.get("layout").and_then(clean_layout)) {
            (Some(b), Some(l)) => match std::fs::write(b.folder.join(LAYOUT), serde_json::to_string_pretty(&l).unwrap_or_default() + "\n") {
                Ok(()) => json!({"ok": true}),
                Err(e) => json!({"ok": false, "error": e.to_string()}),
            },
            _ => json!({"ok": false, "error": "bus and layout {order, sections, stars} needed"}),
        };
        let _ = req.respond(Response::from_string(r.to_string()).with_header(editor::header("Content-Type", "application/json")));
        return;
    }
    // the editor (with the cookie set when it was opened with ?pin=)
    if let Some(ed) = editor {
        if set_cookie && *req.method() == Method::Get && (path == "/edit" || path.starts_with("/edit/")) {
            // set the cookie, then load the page without the PIN in the address
            let to = url.split('?').next().unwrap_or("/edit").to_string();
            let _ = req.respond(Response::empty(302).with_header(cookie).with_header(editor::header("Location", &to)));
            return;
        }
        match ed.handle(req) {
            None => return,
            Some(r) => req = r,
        }
    }
    editor::not_found(req);
}

fn parse_action(s: &str, index: Option<usize>, dsk: Option<usize>) -> Option<Action> {
    if let Some(k) = dsk {
        return Some(match (s, index) {
            ("dsksource", Some(i)) => Action::DskSource(k, i),
            ("dskcut", _) => Action::DskCut(k),
            ("dskauto", _) => Action::DskAuto(k),
            ("dsktie", _) => Action::DskTie(k),
            ("dskrate+", _) => Action::DskRate(k, true),
            ("dskrate-", _) => Action::DskRate(k, false),
            _ => return None,
        });
    }
    Some(match (s, index) {
        ("cue", Some(i)) => Action::CueIndex(i),
        ("program", Some(i)) => Action::Program(i),
        ("select", Some(i)) => Action::Select(i),
        ("bus", Some(i)) => Action::SelectBus(i),
        ("cut", _) => Action::Cut,
        ("auto", _) => Action::Auto,
        ("ftb", _) => Action::Ftb,
        ("rate+", _) => Action::RateUp,
        ("rate-", _) => Action::RateDown,
        ("restart", _) => Action::Restart,
        ("rescan", _) => Action::Rescan,
        ("demo", _) => Action::Demo,
        ("output", _) => Action::OutputWindow,
        ("fullscreen", _) => Action::Fullscreen,
        ("snap", _) => Action::Snap,
        ("ontop", _) => Action::OnTop,
        ("reloadpgm", _) => Action::ReloadPgm,
        _ => return None,
    })
}

fn state(shared: &Shared, editor: bool) -> Value {
    let buses: Vec<Value> = shared
        .buses
        .iter()
        .map(|b| {
            let v = b.view.lock().unwrap().clone();
            let entries: Vec<Value> = v
                .entries
                .iter()
                .map(|(name, note)| {
                    let rel = if b.edit_prefix.is_empty() { name.clone() } else { format!("{}/{}", b.edit_prefix, name) };
                    let thumb = shared.edit_root.as_ref().and_then(|root| {
                        ["png", "jpg", "webp"].iter().find_map(|e| {
                            let f = root.join(&rel).join(format!("screenshot.{}", e));
                            let t = f.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
                            Some(format!("/patch/{}/screenshot.{}?t={}", rel.replace(' ', "%20"), e, t))
                        })
                    });
                    json!({"name": name, "note": note, "edit": editor.then(|| format!("/edit/{}", rel.replace(' ', "%20"))), "thumb": thumb})
                })
                .collect();
            json!({
                "name": b.name, "size": [b.size.0, b.size.1], "entries": entries, "sel": v.sel,
                "pgm": v.pgm.as_ref().map(|p| json!({"name": p.0, "ms": p.1})),
                "pvw": v.pvw.as_ref().map(|p| json!({"name": p.0, "ms": p.1, "held": p.2})),
                "mix": v.mix, "rate": v.rate, "ftb": v.ftb, "ftbOn": v.ftb_on, "restart": v.restart,
                "demo": v.demo, "fps": v.fps, "error": v.error, "late": v.late, "worstMs": v.worst_ms, "loading": v.loading,
                "dsks": v.dsks.iter().map(|d| json!({"src": d.src, "on": d.on, "level": d.level, "tie": d.tie, "rate": d.rate})).collect::<Vec<_>>(),
                "layout": read_layout(&b.folder),
            })
        })
        .collect();
    let log: Vec<String> = shared.log.lock().unwrap().iter().rev().take(40).rev().cloned().collect();
    let sw = &shared.switches;
    json!({
        "buses": buses, "active": shared.active.load(Ordering::Relaxed), "log": log, "editor": editor,
        "reloadPgm": sw.reload_pgm.load(Ordering::Relaxed), "onTop": sw.on_top.load(Ordering::Relaxed), "multiview": sw.multiview.load(Ordering::Relaxed),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_from_the_page() {
        assert_eq!(parse_action("cue", Some(2), None), Some(Action::CueIndex(2)));
        assert_eq!(parse_action("program", Some(0), None), Some(Action::Program(0)));
        assert_eq!(parse_action("bus", Some(1), None), Some(Action::SelectBus(1)));
        assert_eq!(parse_action("auto", None, None), Some(Action::Auto));
        assert_eq!(parse_action("ontop", None, None), Some(Action::OnTop));
        assert_eq!(parse_action("reloadpgm", None, None), Some(Action::ReloadPgm));
        assert_eq!(parse_action("cue", None, None), None, "cue needs an index");
        assert_eq!(parse_action("quit", None, None), None, "the page cannot quit the switcher");
        assert_eq!(parse_action("dsksource", Some(3), Some(1)), Some(Action::DskSource(1, 3)));
        assert_eq!(parse_action("dskauto", None, Some(0)), Some(Action::DskAuto(0)));
        assert_eq!(parse_action("dskrate-", None, Some(0)), Some(Action::DskRate(0, false)));
        assert_eq!(parse_action("cut", None, Some(0)), None, "a DSK action needs a DSK name");
    }

    #[test]
    fn state_lists_buses_and_tally() {
        let view = Arc::new(Mutex::new(BusView { entries: vec![("a b".into(), None)], pgm: Some(("a b".into(), 1.0)), rate: 1.0, ..Default::default() }));
        let shared = Shared {
            buses: vec![BusInfo { name: "LED".into(), edit_prefix: "led".into(), size: (768, 256), view, folder: PathBuf::from("/nonexistent") }],
            active: Arc::new(AtomicUsize::new(0)),
            log: Arc::new(Mutex::new(Default::default())),
            edit_root: None,
            switches: Default::default(),
        };
        let s = state(&shared, true);
        assert_eq!(s["buses"][0]["pgm"]["name"], "a b");
        assert_eq!(s["buses"][0]["entries"][0]["edit"], "/edit/led/a%20b");
        assert_eq!(s["buses"][0]["size"], json!([768, 256]));
        assert_eq!(s["reloadPgm"], false);
        assert_eq!(s["buses"][0]["layout"], Value::Null);
        let l = json!({"order": ["a", "b"], "sections": {"scenes": ["a"], "keys": ["b"], "x": 1}, "stars": {"scene": ["a"], "dsk2": ["b"], "evil": ["c"]}, "x": 1});
        assert_eq!(clean_layout(&l), Some(json!({"order": ["a", "b"], "sections": {"scenes": ["a"], "keys": ["b"]}, "stars": {"scene": ["a"], "dsk2": ["b"]}})));
        assert_eq!(clean_layout(&json!({"order": [1], "sections": {"scenes": [], "keys": []}, "stars": {}})), None);
        assert_eq!(clean_layout(&json!({"order": [], "scene": [], "key": []})), None);
        shared.switches.reload_pgm.store(true, Ordering::Relaxed);
        assert_eq!(state(&shared, true)["reloadPgm"], true);
    }
}
