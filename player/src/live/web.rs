//! The switcher's web server: the control surface (control.html, for a browser or an iPad on the LAN) and the
//! cables editor (editor/). Everything needs the PIN: the address printed at start carries it
//! (`?pin=1234`), the page keeps it in a cookie.
//!
//!   /                 control surface
//!   ws://<host>:<ws port>/?pin=…   the page's connection (its own port, given in the page): the state (as
//!                     /api/state) pushed whenever it changes (checked 30 times a second), and the page's actions
//!                     and layout ({"act": {…as /api/act}} / {"layout": {…}}) the other way, without a request each;
//!                     a patch's controls (the SEL strip, pool.rs): {"param": {"id", "name", "value"}},
//!                     {"hue": {"id", "name", "pos": 0..1}}: a colour's fader (hue.rs),
//!                     {"preset": {"id", "slot": 1..14, "op": "store" | "recall"}}, {"reset": id}, {"randomize": id},
//!                     {"sel": id | null}: the SEL patch, {"layer": {"me", "n"}}: the layer it shows (shared with the controller)
//!   GET  /api/state   the source pool (groups, patches with their cost), its layout, the MEs with tally, key
//!                     layers and frame timing per stage, the log (the page polls it when the socket is down)
//!   POST /api/message a socket message (the page while its socket is down)
//!   POST /api/act     {"me": 0, "action": "cue", "index": 2, "id": "video/03-lt-bar"}   (index: a pool entry, id: its
//!                     id, which wins: the ME resolves it; key layer actions: "key": k; {"action": "brightness",
//!                     "value": 0..1}: the ME's brightness)
//!   POST /api/layout  {"layout": {"order": [ids], "restart": {id: bool}, "vis": {ME: {row: {id: bool}}},
//!                     "cap": {id: {"fps": 2, "blend": true}}, "scale": {id: {"div": 2 | 4, "dither": bool}},
//!                     (ME "*": every ME; rows pvw, pgm, dsk1..)}: the show's layout (pool.rs), in effect at once, saved as <show>/layout.json
//!   /edit, /edit/...  the editor (editor::Backend), /patch/... patch files (thumbnails)

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use serde_json::{json, Map, Value};
use tiny_http::{Method, Request, Response, Server};

use super::me::{MeView, Log};
use laterna_algo_frametime::{Second, Stage};
use super::pool::Pool;
use super::route::{Route, Sink};
use super::Action;
use crate::editor::{self, Backend};

const CONTROL_HTML: &str = include_str!("control.html");
const OUTPUTS_HTML: &str = include_str!("outputs.html");

/// GET /api/outputs: the MEs, the routing, the DeckLink devices there are.
fn outputs_state(shared: &WebContext) -> Value {
    let routes = shared.routing.routes.lock().unwrap().iter().map(|r| r.to_json()).collect::<Vec<_>>();
    let devices = (shared.routing.devices)().into_iter().map(|(i, name, modes)| json!({"id": i, "name": name, "modes": modes})).collect::<Vec<_>>();
    json!({
        "mes": shared.mes.iter().map(|b| json!({"name": b.name, "size": [b.size.0, b.size.1], "keys": b.view.lock().unwrap().keys.len()})).collect::<Vec<_>>(),
        "routes": routes,
        // per ME: its output window (null: started without windows)
        "windows": shared.switches.multiview.load(Ordering::Relaxed).then(|| shared.mes.iter().zip(shared.switches.windows.lock().unwrap().iter()).map(|(b, w)| (b.name.clone(), json!({"open": w.open, "has": w.has, "display": w.display}))).collect::<Map<_, _>>()),
        "displays": *shared.switches.displays.lock().unwrap(),
        "fps": *shared.switches.fps.lock().unwrap(),
        "show": show_mes(shared), "run": run_id(),
        "down": shared.mes.iter().flat_map(|b| b.view.lock().unwrap().down.iter().map(|(r, e)| json!({"output": r.to_json(), "error": e})).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "devices": devices,
        // the wizard: there, and running now (the page shows it)
        "setup": shared.routing.wizard.map(|_| json!({"running": shared.setup.running()})),
        "syphon": cfg!(all(target_os = "macos", feature = "syphon")),
        "saves": shared.routing.show_file.is_some(),
    })
}

/// POST /api/outputs {"routes": [...]}: applies the routing to the running MEs, then saves it in show.json.
/// With "fps": the show's frame rate from now on, too.
/// {"retry": true} instead: the outputs that failed are tried again now (the routing stays).
fn set_outputs(shared: &WebContext, v: &Value) -> Value {
    if shared.setup.running() {
        return json!({"ok": false, "error": "the DeckLink setup is running"});
    }
    if v.get("retry").and_then(|r| r.as_bool()) == Some(true) {
        return match super::me::retry_outputs(&shared.routing.mes) {
            Ok(()) => json!({"ok": true}),
            Err(e) => json!({"ok": false, "error": e}),
        };
    }
    let routes: Result<Vec<Route>, String> = match v.get("routes").and_then(|r| r.as_array()) {
        Some(a) => a.iter().map(|r| Route::parse(r, None)).collect(),
        None => Err("{\"routes\": [...]} needed".into()),
    };
    let routes = match routes {
        Ok(r) => r,
        Err(e) => return json!({"ok": false, "error": e}),
    };
    let mut routes = routes;
    let fps = match &v["fps"] {
        Value::Null => None,
        f => match f.as_f64().filter(|f| (1.0..=240.0).contains(f)) {
            Some(f) => Some(f),
            None => return json!({"ok": false, "error": "the show's frame rate is 1 to 240"}),
        },
    };
    // the output windows: which display, open or not
    let now = shared.switches.windows.lock().unwrap().clone();
    let displays = shared.switches.displays.lock().unwrap().len();
    let mut windows = vec![];
    // (brightness only: the windows stay as they are)
    if v["trim"] != true {
        let mut taken: Vec<(usize, String)> = vec![];
        for (i, (b, is)) in shared.mes.iter().zip(&now).enumerate() {
            let k = routes.iter().position(|r| r.sink == Sink::Window && r.me == b.name);
            let Some(k) = k else {
                windows.push((i, super::OutputWindow::default()));
                continue;
            };
            let asked = &v["routes"][k];
            // (a page that does not say: as it is)
            routes[k].on = asked["on"].as_bool().unwrap_or(is.open);
            let display = asked["display"].as_u64().map(|d| d as usize).or(is.display);
            if let Some(d) = display.filter(|_| routes[k].on) {
                if let Some((_, me)) = taken.iter().find(|(t, _)| *t == d) {
                    return json!({"ok": false, "error": format!("{} and {} both go to the HDMI display {}", me, b.name, d)});
                }
                if d >= displays && !is.open {
                    return json!({"ok": false, "error": format!("{}: the HDMI display {} is not connected", b.name, d)});
                }
                taken.push((d, b.name.clone()));
            }
            windows.push((i, super::OutputWindow { open: routes[k].on, has: true, display }));
        }
    }
    let configs: Map<String, Value> = windows
        .iter()
        .filter(|(i, w)| (w.has, w.display) != (now[*i].has, now[*i].display))
        .map(|(i, w)| (shared.mes[*i].name.clone(), if !w.has { Value::Null } else { w.display.map_or(json!(true), |d| json!({"display": d, "fullscreen": true})) }))
        .collect();
    let mut answer = put_routes(shared, &routes, &configs);
    if answer["ok"] == true || answer["partly"] == true {
        for (i, w) in windows {
            if (w.open, w.display) != (now[i].open, now[i].display) {
                shared.switches.want_windows.lock().unwrap().push((i, w.open, w.display.filter(|_| w.has)));
            }
            // what the page asks for next; right again should it not open
            shared.switches.windows.lock().unwrap()[i] = w;
        }
        if let Some(fps) = fps {
            *shared.switches.want_fps.lock().unwrap() = Some(fps);
            if let Some(Err(e)) = shared.routing.show_file.as_ref().map(|f| save_fps(f, fps)) {
                answer = json!({"ok": false, "error": e, "partly": true});
            }
        }
    }
    answer
}

/// POST /api/identify {"outputs": [{"output": a route, "lines": [name, connection], "flash": bool}]}: these show the test image for the
/// next moment, all others their feeds (identify.rs); the page repeats it as long as it wants it.
fn identify(shared: &WebContext, v: &Value) -> Value {
    let line = |v: &Value| v.as_str().unwrap_or_default().chars().take(60).collect::<String>();
    let asked: Result<Vec<_>, String> = v["outputs"].as_array().into_iter().flatten().map(|o| Ok(super::identify::Ask { route: Route::parse(&o["output"], None)?, lines: [line(&o["lines"][0]), line(&o["lines"][1])], flash: o["flash"] == true })).collect();
    match asked {
        Ok(a) => {
            for (_, tx) in &shared.routing.mes {
                let _ = tx.send(super::me::Cmd::Identify(a.clone()));
            }
            json!({"ok": true})
        }
        Err(e) => json!({"ok": false, "error": e}),
    }
}

/// POST /api/mes {"mes": [...]}: the show's MEs from now on (me_config.rs); the switcher starts again.
fn set_mes(shared: &WebContext, v: &Value) -> Value {
    if shared.setup.running() {
        return json!({"ok": false, "error": "the DeckLink setup is running"});
    }
    let Some(file) = &shared.routing.show_file else {
        return json!({"ok": false, "error": "no show.json: start the switcher with --show"});
    };
    match super::me_config::save(file, &v["mes"]) {
        Ok(renamed) => {
            shared.pool.rename_mes(&renamed);
            shared.switches.restart.store(true, Ordering::Relaxed);
            json!({"ok": true})
        }
        Err(e) => json!({"ok": false, "error": e}),
    }
}

/// The MEs as show.json has them (for their settings).
fn show_mes(shared: &WebContext) -> Option<Value> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(shared.routing.show_file.as_ref()?).ok()?).ok()?;
    let mes = v["mes"].as_array().or(v["buses"].as_array())?;
    Some(json!({"fps": v["fps"], "mes": mes.iter().map(|m| json!({"name": m["name"].as_str().or(m["folder"].as_str()), "keys": m["keys"], "fps": m["fps"]})).collect::<Vec<_>>()}))
}

/// This run of the switcher (a page that waits for the next one sees it change).
fn run_id() -> u64 {
    static ID: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *ID.get_or_init(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64))
}

/// Applies a routing and saves it: {"ok", "saved" | "error", "partly": the outputs that opened run}.
/// `windows`: the MEs whose output window changes, as show.json has it (null: none any more).
pub fn put_routes(shared: &WebContext, routes: &[Route], windows: &Map<String, Value>) -> Value {
    let applied = super::me::apply_routes(&shared.routing.mes, routes);
    if let Err(e) = &applied {
        // nothing applied when the routing itself is wrong; else the outputs that opened run
        if super::route::check(routes, &shared.routing.mes.iter().map(|b| b.0.clone()).collect::<Vec<_>>()).is_err() {
            return json!({"ok": false, "error": e});
        }
    }
    *shared.routing.routes.lock().unwrap() = routes.to_vec();
    let saved = match &shared.routing.show_file {
        Some(f) => save_routes(f, routes, windows).map(|_| true),
        None => Ok(false),
    };
    match (applied, saved) {
        (Ok(()), Ok(s)) => json!({"ok": true, "saved": s}),
        (Err(e), _) | (_, Err(e)) => json!({"ok": false, "error": e, "partly": true}),
    }
}

/// POST /api/setup {"start": true, "simulate": bool} | {"n": question, "answer": {..}} | {"cancel": true}: what to show now.
pub fn setup_request(shared: &Arc<WebContext>, v: &Value) -> Value {
    if v["start"] == true {
        if let Err(e) = super::decklink_wizard::start(shared, v["simulate"] == true) {
            return json!({"error": e});
        }
    } else if v["cancel"] == true {
        shared.setup.cancel();
    } else if let Some(n) = v["n"].as_u64() {
        shared.setup.answer(n, v["answer"].clone());
    }
    shared.setup.page()
}

/// Writes the show's frame rate into show.json.
fn save_fps(file: &std::path::Path, fps: f64) -> Result<(), String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {}", file.display(), e))?;
    let mut v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {}", file.display(), e))?;
    v["fps"] = if fps.fract() == 0.0 { json!(fps as u64) } else { json!(fps) };
    super::pool::write_json(file, &v)
}

/// Writes the routing into show.json as "outputs"; the MEs' older "decklink" / "syphon" fields go (they are in
/// "outputs" now). Everything else in the file stays.
fn save_routes(file: &std::path::Path, routes: &[Route], windows: &Map<String, Value>) -> Result<(), String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {}", file.display(), e))?;
    let mut v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {}", file.display(), e))?;
    for key in ["mes", "buses"] {
        if let Some(list) = v.get_mut(key).and_then(|l| l.as_array_mut()) {
            for b in list.iter_mut().filter_map(|b| b.as_object_mut()) {
                b.remove("decklink");
                b.remove("syphon");
                let me = b.get("name").or(b.get("folder")).and_then(|n| n.as_str()).unwrap_or_default().to_string();
                match windows.get(&me) {
                    Some(Value::Null) => drop(b.remove("window")),
                    Some(w) => drop(b.insert("window".into(), w.clone())),
                    None => {}
                }
            }
        }
    }
    v["outputs"] = Value::Array(routes.iter().map(|r| r.to_json()).collect());
    super::pool::write_json(file, &v)
}

/// The app's icon, `n` pixels wide: the grid's pads (blue SEL, red PGM, green PVW) on black. PNG.
fn icon(n: u32) -> Vec<u8> {
    const PADS: [[[u8; 3]; 3]; 3] = [
        [[58, 58, 58], [47, 125, 246], [58, 58, 58]],
        [[58, 58, 58], [224, 35, 28], [58, 58, 58]],
        [[31, 174, 60], [58, 58, 58], [58, 58, 58]],
    ];
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            // the pads within the middle 64 % (a round mask cuts the corners), each 80 % of its cell
            let at = |v: u32| (v as f32 / n as f32 - 0.18) / 0.64 * 3.0;
            let (u, v) = (at(x), at(y));
            let inside = |v: f32| (0.0..3.0).contains(&v) && (0.1..0.9).contains(&v.fract());
            let c = if inside(u) && inside(v) { PADS[v as usize][u as usize] } else { [20, 20, 20] };
            px.extend([c[0], c[1], c[2], 255]);
        }
    }
    laterna_base_media::png::encode_rgba(n, n, &px)
}

/// What the page shows of an ME.
pub struct MeInfo {
    pub name: String,
    pub size: (i32, i32),
    pub view: Arc<Mutex<MeView>>,
}

/// The routing as the Outputs page sees and changes it.
pub struct Routing {
    /// (ME name, its command channel), to apply a routing
    pub mes: Vec<(String, std::sync::mpsc::Sender<super::me::Cmd>)>,
    /// the routing in effect (as last asked for)
    pub routes: Mutex<Vec<Route>>,
    /// where it is saved (show.json), if anywhere
    pub show_file: Option<PathBuf>,
    pub devices: fn() -> Vec<(String, String, Vec<String>)>,
    /// the DeckLink wizard (None: built without DeckLink)
    pub wizard: Option<super::decklink_wizard::Wizard>,
}

/// What the web server works with: the MEs, the pool, the log and the switches it reads and sets.
pub struct WebContext {
    pub routing: Routing,
    /// the DeckLink wizard's run
    pub setup: super::decklink_wizard::Setup,
    pub mes: Vec<MeInfo>,
    pub pool: Arc<Pool>,
    pub active: Arc<AtomicUsize>,
    pub log: Log,
    /// the editor's root, the show's (thumbnails: <root>/<id>/screenshot.png)
    pub edit_root: Option<PathBuf>,
    pub switches: Arc<super::Switches>,
    /// the APC Mini MK2 (apc.rs)
    pub controller: Arc<Mutex<super::apc::View>>,
    /// the state as last built: all pages get the same one (`state_text`)
    pub built: Mutex<Option<(std::time::Instant, Arc<str>)>>,
}

/// (ME, action) from the page; ME None = the active one
/// (ME, action, the id of the patch it names)
pub type WebAct = (Option<usize>, Action, Option<String>);

/// Another switcher has the page's port: the browser would go on showing that one, and both would write the same
/// layout and want the same cards. One that is just quitting gets `wait` for it.
pub fn port_free(addr: &str, wait: std::time::Duration) -> Result<(), String> {
    let until = std::time::Instant::now() + wait;
    loop {
        match std::net::TcpListener::bind(addr) {
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                if std::time::Instant::now() >= until {
                    let port = addr.rsplit(':').next().unwrap_or_default();
                    return Err(format!("another switcher is still running (port {port} is taken). End it: Ctrl+C in its terminal, or if it hangs: lsof -ti tcp:{port} -sTCP:LISTEN | xargs kill -9"));
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            // (anything else: `start` says so, and the show runs without its page)
            _ => return Ok(()),
        }
    }
}

/// Starts the server; returns the address to print (with the PIN) and the port.
pub fn start(addr: &str, pin: String, editor: Option<Backend>, shared: Arc<WebContext>, acts: Sender<WebAct>) -> Result<(String, u16), String> {
    let server = Server::http(addr).map_err(|e| format!("web: {}: {}", addr, e))?;
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(8600);
    let host = if addr.starts_with("127.") || addr.starts_with("localhost") { "127.0.0.1".to_string() } else { lan_ip().unwrap_or_else(|| "127.0.0.1".into()) };
    let server = Arc::new(server);
    let editor = Arc::new(editor);
    let pin = Arc::new(pin);
    // the page's WebSocket, on a port of its own next to the page (tiny_http's upgraded connection can't wait
    // for a message and push the state at once)
    let ws = std::net::TcpListener::bind((server.server_addr().to_ip().map(|a| a.ip()).unwrap_or([0, 0, 0, 0].into()), 0)).map_err(|e| format!("web: socket: {}", e))?;
    let ws_port = ws.local_addr().map(|a| a.port()).unwrap_or(0);
    {
        let (shared, acts, pin, has_editor) = (shared.clone(), acts.clone(), pin.clone(), editor.is_some());
        std::thread::spawn(move || {
            for stream in ws.incoming().flatten() {
                let (shared, acts, pin) = (shared.clone(), acts.clone(), pin.clone());
                std::thread::spawn(move || socket(stream, &pin, &shared, &acts, has_editor));
            }
        });
    }
    let page = Arc::new(CONTROL_HTML.replace("__WS_PORT__", &ws_port.to_string()).replace("__PIN__", &pin).replace("__BUILD__", &page_build()));
    for _ in 0..4 {
        let (server, editor, shared, acts, pin, page) = (server.clone(), editor.clone(), shared.clone(), acts.clone(), pin.clone(), page.clone());
        std::thread::spawn(move || {
            for req in server.incoming_requests() {
                handle(req, &pin, editor.as_ref().as_ref(), &shared, &acts, &page);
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
/// one, else a new random one (remembered). Kept in ~/.config/laterna/switcher-pin.
pub fn persistent_pin(cli: Option<String>) -> String {
    let file = crate::paths::config_file("switcher-pin");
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

/// One page's WebSocket: the PIN in the address, then the state whenever it changed, and its messages.
fn socket(stream: std::net::TcpStream, pin: &str, shared: &WebContext, acts: &Sender<WebAct>, editor: bool) {
    use tungstenite::handshake::server::{ErrorResponse, Request as WsRequest, Response as WsResponse};
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let _ = stream.set_nodelay(true);
    let check = |req: &WsRequest, resp: WsResponse| -> Result<WsResponse, ErrorResponse> {
        let q = req.uri().query().unwrap_or("");
        if editor::query(&format!("/?{}", q), "pin").as_deref() == Some(pin) {
            Ok(resp)
        } else {
            let mut e = ErrorResponse::new(Some("PIN needed".into()));
            *e.status_mut() = tungstenite::http::StatusCode::FORBIDDEN;
            Err(e)
        }
    };
    let Ok(mut ws) = tungstenite::accept_hdr(stream, check) else { return };
    let _ = ws.get_ref().set_read_timeout(Some(std::time::Duration::from_millis(33)));
    let mut last: Arc<str> = "".into();
    loop {
        let mut changed = false;
        match ws.read() {
            Ok(tungstenite::Message::Text(t)) => {
                let v: Value = serde_json::from_str(t.as_str()).unwrap_or(Value::Null);
                if let Some(r) = message(shared, &v, acts) {
                    if ws.send(tungstenite::Message::text(r.to_string())).is_err() {
                        return;
                    }
                }
                // the change shows at once, not a tick later
                changed = true;
            }
            Ok(tungstenite::Message::Close(_)) => return,
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => return,
        }
        shared.pool.save_if_due();
        let now = state_text(shared, editor, changed);
        if changed || (!Arc::ptr_eq(&now, &last) && now != last) {
            if ws.send(tungstenite::Message::text(&*now)).is_err() {
                return;
            }
            last = now;
        }
    }
}

/// A message from the page's socket: {"act": {"me", "action", "index", "key"}} or {"layout": {…}}; an answer
/// only for an error.
fn message(shared: &WebContext, v: &Value, acts: &Sender<WebAct>) -> Option<Value> {
    if let Some(a) = v.get("act") {
        let r = act(a, acts);
        return (r["ok"] != true).then_some(r);
    }
    if let Some(l) = v.get("layout") {
        return shared.pool.set_layout(l).err().map(|e| json!({"ok": false, "error": e}));
    }
    let pool = &shared.pool;
    let str_of = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
    if let Some(p) = v.get("param") {
        let (Some(id), Some(name)) = (str_of(p, "id"), str_of(p, "name")) else { return Some(json!({"ok": false, "error": "param {id, name, value}"})) };
        pool.set_param(&id, &name, p.get("value").cloned().unwrap_or(Value::Null));
        return None;
    }
    if let Some(p) = v.get("hue") {
        let (Some(id), Some(name), Some(pos)) = (str_of(p, "id"), str_of(p, "name"), p["pos"].as_f64()) else { return Some(json!({"ok": false, "error": "hue {id, name, pos}"})) };
        pool.set_hue(&id, &name, pos);
        return None;
    }
    if let Some(p) = v.get("anim") {
        let (Some(id), Some(name)) = (str_of(p, "id"), str_of(p, "name")) else { return Some(json!({"ok": false, "error": "anim {id, name, anim}"})) };
        return pool.set_follow(&id, &name, &p["anim"]).err().map(|e| json!({"ok": false, "error": e}));
    }
    if let Some(p) = v.get("follow") {
        let (Some(id), Some(name)) = (str_of(p, "id"), str_of(p, "name")) else { return Some(json!({"ok": false, "error": "follow {id, name}"})) };
        pool.next_anim(&id, &name);
        return None;
    }
    if let Some(b) = v.get("beat") {
        pool.beat_message(b);
        return None;
    }
    if let Some(p) = v.get("preset") {
        let (Some(id), Some(slot)) = (str_of(p, "id"), p.get("slot").and_then(|x| x.as_u64())) else { return Some(json!({"ok": false, "error": "preset {id, slot, op}"})) };
        match p.get("op").and_then(|x| x.as_str()) {
            Some("store") => pool.store_preset(&id, slot as usize),
            _ => pool.recall_preset(&id, slot as usize),
        }
        return None;
    }
    if let Some(s) = v.get("sel") {
        pool.set_sel(s.as_str().map(String::from));
        return None;
    }
    if let Some(p) = v.get("layer") {
        if let (Some(me), Some(n)) = (str_of(p, "me"), p["n"].as_u64()) {
            pool.set_layer(&me, n as usize);
        }
        return None;
    }
    if let Some(id) = v.get("reset").and_then(|x| x.as_str()) {
        pool.reset(id);
        return None;
    }
    if let Some(id) = v.get("randomize").and_then(|x| x.as_str()) {
        pool.randomize(id);
        return None;
    }
    Some(json!({"ok": false, "error": "unknown message"}))
}

/// {"me": 0, "action": "cue", "index": 2, "key": k} to the ME (older names: "bus" for "me", "dsk" for "key", "dsk…" for "key…" actions).
fn act(v: &Value, acts: &Sender<WebAct>) -> Value {
    let me = v.get("me").or(v.get("bus")).and_then(|b| b.as_u64()).map(|b| b as usize);
    let index = v.get("index").and_then(|b| b.as_u64()).map(|b| b as usize);
    let key = v.get("key").or(v.get("dsk")).and_then(|b| b.as_u64()).map(|b| b as usize);
    let value = v.get("value").and_then(|b| b.as_f64());
    match parse_action(v.get("action").and_then(|a| a.as_str()).unwrap_or(""), index, key, value) {
        Some(a) => {
            let _ = acts.send((me, a, v.get("id").and_then(|x| x.as_str()).map(String::from)));
            json!({"ok": true})
        }
        None => json!({"ok": false, "error": "unknown action"}),
    }
}

/// The largest image the page may upload.
const MAX_UPLOAD: u64 = 32 << 20;

fn handle(mut req: Request, pin: &str, editor: Option<&Backend>, shared: &Arc<WebContext>, acts: &Sender<WebAct>, page: &str) {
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
        let mut r = Response::from_string(page).with_header(editor::header("Content-Type", "text/html; charset=utf-8")).with_header(editor::header("Cache-Control", "no-cache"));
        if set_cookie {
            r = r.with_header(cookie);
        }
        let _ = req.respond(r);
        return;
    }
    // on a tablet's home screen: the page as an app. It starts with the PIN (an app there has cookies of its own), and
    // the system fetches both without the page's cookie, so their addresses carry it too
    if path == "/app.webmanifest" {
        let icon = |n: u32| json!({"src": format!("/icon-{}.png?pin={}", n, pin), "sizes": format!("{0}x{0}", n), "type": "image/png", "purpose": "any maskable"});
        let m = json!({
            "name": "Laterna Live Switcher", "short_name": "Switcher", "id": "/", "start_url": format!("/?pin={}", pin), "scope": "/",
            "display": "fullscreen", "display_override": ["fullscreen", "standalone"], "background_color": "#141414", "theme_color": "#141414",
            "icons": [icon(192), icon(512)],
        });
        let _ = req.respond(Response::from_string(m.to_string()).with_header(editor::header("Content-Type", "application/manifest+json")));
        return;
    }
    if let Some(n) = path.strip_prefix("/icon-").and_then(|p| p.strip_suffix(".png")).and_then(|n| n.parse::<u32>().ok()).filter(|n| [180, 192, 512].contains(n)) {
        let _ = req.respond(Response::from_data(icon(n)).with_header(editor::header("Content-Type", "image/png")).with_header(editor::header("Cache-Control", "max-age=86400")));
        return;
    }
    if path == "/api/state" {
        shared.pool.save_if_due();
        let body = state_text(shared, editor.is_some(), true);
        let _ = req.respond(Response::from_string(&*body).with_header(editor::header("Content-Type", "application/json")).with_header(editor::header("Cache-Control", "no-cache")));
        return;
    }
    if path == "/api/act" && *req.method() == Method::Post {
        let mut body = String::new();
        let _ = req.as_reader().read_to_string(&mut body);
        let r = act(&serde_json::from_str(&body).unwrap_or(Value::Null), acts);
        let _ = req.respond(Response::from_string(r.to_string()).with_header(editor::header("Content-Type", "application/json")));
        return;
    }
    // an image a control can choose (its thumbnail on the page): /api/image?id=<patch>&f=<choice>
    if path == "/api/image" && *req.method() == Method::Get {
        let file = editor::query(&url, "id").zip(editor::query(&url, "f")).and_then(|(id, f)| shared.pool.image_file(&id, &f));
        match file.and_then(|f| std::fs::read(&f).ok().map(|b| (f, b))) {
            Some((f, bytes)) => {
                let ct = editor::mime(&f.to_string_lossy());
                let _ = req.respond(Response::from_data(bytes).with_header(editor::header("Content-Type", ct)).with_header(editor::header("Cache-Control", "max-age=60")));
            }
            None => editor::not_found(req),
        }
        return;
    }
    // an image from the page (the file itself as the body): into the show's images/ folder
    if path == "/api/upload" && *req.method() == Method::Post {
        let name = editor::query(&url, "name").unwrap_or_default();
        let mut bytes = vec![];
        let r = match std::io::Read::read_to_end(&mut std::io::Read::take(req.as_reader(), MAX_UPLOAD + 1), &mut bytes) {
            Ok(_) if bytes.len() as u64 > MAX_UPLOAD => json!({"ok": false, "error": format!("{}: larger than {} MB", name, MAX_UPLOAD >> 20)}),
            Ok(_) => match shared.pool.add_image(&name, &bytes) {
                Ok(v) => json!({"ok": true, "value": v}),
                Err(e) => json!({"ok": false, "error": e}),
            },
            Err(e) => json!({"ok": false, "error": e.to_string()}),
        };
        let _ = req.respond(Response::from_string(r.to_string()).with_header(editor::header("Content-Type", "application/json")));
        return;
    }
    if path == "/outputs" && *req.method() == Method::Get {
        let _ = req.respond(Response::from_string(OUTPUTS_HTML).with_header(editor::header("Content-Type", "text/html; charset=utf-8")).with_header(editor::header("Cache-Control", "no-cache")));
        return;
    }
    // the DeckLink wizard: GET what to show, POST: setup_request
    if path == "/api/setup" {
        let r = if *req.method() == Method::Post {
            let mut body = String::new();
            let _ = req.as_reader().read_to_string(&mut body);
            let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
            setup_request(shared, &v)
        } else {
            shared.setup.page()
        };
        let _ = req.respond(Response::from_string(r.to_string()).with_header(editor::header("Content-Type", "application/json")).with_header(editor::header("Cache-Control", "no-cache")));
        return;
    }
    if path == "/api/outputs" {
        let r = if *req.method() == Method::Post {
            let mut body = String::new();
            let _ = req.as_reader().read_to_string(&mut body);
            set_outputs(shared, &serde_json::from_str(&body).unwrap_or(Value::Null))
        } else {
            outputs_state(shared)
        };
        let _ = req.respond(Response::from_string(r.to_string()).with_header(editor::header("Content-Type", "application/json")).with_header(editor::header("Cache-Control", "no-cache")));
        return;
    }
    if path == "/api/identify" && *req.method() == Method::Post {
        let mut body = String::new();
        let _ = req.as_reader().read_to_string(&mut body);
        let r = identify(shared, &serde_json::from_str(&body).unwrap_or(Value::Null));
        let _ = req.respond(Response::from_string(r.to_string()).with_header(editor::header("Content-Type", "application/json")));
        return;
    }
    if path == "/api/mes" && *req.method() == Method::Post {
        let mut body = String::new();
        let _ = req.as_reader().read_to_string(&mut body);
        let r = set_mes(shared, &serde_json::from_str(&body).unwrap_or(Value::Null));
        let _ = req.respond(Response::from_string(r.to_string()).with_header(editor::header("Content-Type", "application/json")));
        return;
    }
    // any socket message over HTTP (the page while its socket is down)
    if path == "/api/message" && *req.method() == Method::Post {
        let mut body = String::new();
        let _ = req.as_reader().read_to_string(&mut body);
        let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        let r = message(shared, &v, acts).unwrap_or(json!({"ok": true}));
        let _ = req.respond(Response::from_string(r.to_string()).with_header(editor::header("Content-Type", "application/json")));
        return;
    }
    if path == "/api/layout" && *req.method() == Method::Post {
        let mut body = String::new();
        let _ = req.as_reader().read_to_string(&mut body);
        let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        let r = match shared.pool.set_layout(&v["layout"]) {
            Ok(()) => json!({"ok": true}),
            Err(e) => json!({"ok": false, "error": e}),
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

fn parse_action(s: &str, index: Option<usize>, key: Option<usize>, value: Option<f64>) -> Option<Action> {
    if let Some(k) = key {
        let Some(s) = s.strip_prefix("key").or(s.strip_prefix("dsk")) else { return None };
        return Some(match (s, index) {
            ("source", Some(i)) => Action::KeySource(k, i),
            ("arm", Some(i)) => Action::KeyArm(k, i),
            ("cut", _) => Action::KeyCut(k),
            ("auto", _) => Action::KeyAuto(k),
            ("tie", _) => Action::KeyTie(k),
            ("rate+", _) => Action::KeyRate(k, true),
            ("rate-", _) => Action::KeyRate(k, false),
            _ => return None,
        });
    }
    Some(match (s, index) {
        ("cue", Some(i)) => Action::CueIndex(i),
        ("program", Some(i)) => Action::Program(i),
        ("select", Some(i)) => Action::Select(i),
        ("me" | "bus", Some(i)) => Action::SelectMe(i),
        ("displayrate", _) => Action::DisplayRate,
        ("showrate", _) => Action::ShowRate,
        ("cut", _) => Action::Cut,
        ("auto", _) => Action::Auto,
        ("ftb", _) => Action::Ftb,
        ("brightness", _) => Action::Brightness(value?.clamp(0.0, 1.0) as f32),
        ("rate+", _) => Action::RateUp,
        ("rate-", _) => Action::RateDown,
        ("rescan", _) => Action::Rescan,
        ("automix", _) => Action::Automix(value.map(|v| v.clamp(0.0, 256.0) as u16)),
        ("output", _) => Action::OutputWindow,
        ("fullscreen", _) => Action::Fullscreen,
        ("snap", _) => Action::MultiviewCapture,
        ("ontop", _) => Action::OnTop,
        ("reloadpgm", _) => Action::ReloadPgm,
        _ => return None,
    })
}

/// Which control page this program has: an open one loads itself again when it meets another.
fn page_build() -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    CONTROL_HTML.hash(&mut h);
    // (started again: the MEs may be others)
    run_id().hash(&mut h);
    format!("{:016x}", h.finish())
}

/// How long the pages share one build of the state (a socket looks every 33 ms).
const SHARE_STATE: std::time::Duration = std::time::Duration::from_millis(30);

/// The state as JSON text, built at most every SHARE_STATE however many pages are open; `fresh`: built now (the page
/// changed something and shall see it).
fn state_text(shared: &WebContext, editor: bool, fresh: bool) -> Arc<str> {
    // held during the build: another page waits for this one instead of building its own
    let mut built = shared.built.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, text)) = built.as_ref().filter(|(t, _)| !fresh && t.elapsed() < SHARE_STATE) {
        return text.clone();
    }
    let text: Arc<str> = state(shared, editor).to_string().into();
    *built = Some((std::time::Instant::now(), text.clone()));
    text
}

fn state(shared: &WebContext, editor: bool) -> Value {
    let pool = &shared.pool;
    let entries: Vec<Value> = pool
        .entries()
        .iter()
        .map(|e| {
            let url = e.id.replace(' ', "%20");
            let thumb = shared.edit_root.as_ref().and_then(|root| pool.screenshot(root, &e.id)).map(|(x, t)| format!("/patch/{}/screenshot.{}?t={}", url, x, t));
            let kind = super::source_thread::Kind::of(&e.file);
            let params = pool.param_defs(&e.id);
            // an image control's choices (the files of the patch's folder and the show's images/)
            let images = params.iter().any(|p| p.kind == laterna_content::ParamKind::Image).then(|| pool.image_choices(&e.id));
            let cost = pool.cost(&e.id).map(|(c, live)| json!({"ms": c.mean_ms, "cpuMs": c.cpu_ms, "maxMs": c.max_ms, "turnMs": c.turn_ms, "fps": c.fps, "gpuMs": c.gpu_ms, "live": live}));
            json!({
                "id": e.id, "name": e.name, "group": e.group, "keyByName": super::pool::key_by_name(&e.name), "restart": pool.restart(e), "cost": cost,
                "note": pool.note(&e.id), "kind": kind.name(),
                "params": params.iter().map(|p| p.to_json()).collect::<Vec<_>>(), "images": images, "values": pool.values(&e.id), "anims": pool.follows(&e.id), "animValues": pool.follow_values(&e.id), "hues": pool.hues(&e.id), "presets": pool.presets(&e.id), "paramsKnown": pool.params_known(&e.id), "edit": (editor && kind == super::source_thread::Kind::Cables).then(|| format!("/edit/{}", url)), "thumb": thumb,
            })
        })
        .collect();
    let groups: Vec<Value> = pool.groups.iter().map(|g| json!({"name": g.name, "restart": g.restart})).collect();
    let views: Vec<MeView> = shared.mes.iter().map(|b| b.view.lock().unwrap().clone()).collect();
    // the GPU time of everything that runs, per second
    let patches: f32 = pool.entries().iter().filter_map(|e| pool.cost(&e.id)).filter(|(_, live)| *live).filter_map(|(c, _)| Some(c.gpu_ms? * c.fps)).sum();
    let mixers: f32 = views.iter().filter_map(|v| v.timing.as_ref()).map(|w| w.gpu.iter().flatten().sum::<f32>() * w.fps).sum();
    let gpu = (patches + mixers) / 1000.0;
    let mes: Vec<Value> = shared
        .mes
        .iter()
        .zip(views)
        .map(|(b, v)| {
            json!({
                "name": b.name, "size": [b.size.0, b.size.1], "sel": v.sel,
                "pgm": v.pgm.as_ref().map(|p| json!({"name": p.0, "ms": p.1})),
                "pvw": v.pvw.as_ref().map(|p| json!({"name": p.0, "ms": p.1, "held": p.2})),
                "mix": v.mix, "rate": v.rate, "ftb": v.ftb, "ftbOn": v.ftb_on, "brightness": v.brightness,
                "automix": v.automix, "layer": pool.layer(&b.name), "fps": v.fps, "error": v.error, "warnings": v.warnings, "loading": v.loading,
                "down": v.down.iter().map(|(r, e)| json!({"output": r.to_json(), "error": e})).collect::<Vec<_>>(),
                "retryIn": v.retry_in, "wrongHz": v.wrong_hz, "targetFps": v.target_fps, "gpuParts": gpu_parts(&v, pool),
                "health": health(&v, v.pgm.as_ref().and_then(|p| pool.cost(&p.0)).filter(|(_, live)| *live).map(|(c, _)| c), v.pgm.as_ref().map_or(0.0, |p| pool.cap(&p.0).fps), gpu),
                "timing": v.timing.as_ref().map(|w| timing_json(w, v.target_fps)),
                "keys": v.keys.iter().map(|d| json!({"src": d.src, "on": d.on, "level": d.level, "tie": d.tie, "rate": d.rate})).collect::<Vec<_>>(),
            })
        })
        .collect();
    let log: Vec<String> = shared.log.lock().unwrap().iter().rev().take(40).rev().cloned().collect();
    let sw = &shared.switches;
    json!({
        "groups": groups, "entries": entries, "layout": pool.layout(), "build": page_build(),
        "mes": mes, "active": shared.active.load(Ordering::Relaxed), "log": log, "editor": editor,
        "controller": shared.controller.lock().unwrap().to_json(), "sel": pool.sel(), "beat": pool.beat.to_json(), "setupOffAir": shared.setup.off_air(),
        "reloadPgm": sw.reload_pgm.load(Ordering::Relaxed), "onTop": sw.on_top.load(Ordering::Relaxed), "multiview": sw.multiview.load(Ordering::Relaxed),
    })
}

/// The GPU's load (1.0: all of it) by the patches this ME has on air and by the one only on preview.
fn gpu_parts(v: &MeView, pool: &Pool) -> Value {
    let mut air: Vec<&str> = v.pgm.iter().map(|p| p.0.as_str()).chain(v.keys.iter().filter(|d| d.level > 0.0).filter_map(|d| d.src.as_deref())).collect();
    air.sort();
    air.dedup();
    let of = |id: &str| pool.cost(id).filter(|(_, live)| *live).map_or(0.0, |(c, _)| c.gpu_ms.unwrap_or(0.0) * c.fps / 1000.0);
    let pvw = v.pvw.as_ref().map(|p| p.0.as_str()).filter(|p| !air.contains(p));
    json!({"air": air.iter().map(|id| of(id)).sum::<f32>(), "preview": pvw.map_or(0.0, of)})
}

/// What the patch on air and its ME use of a frame (None: not measured yet). `cost`, `cap`, `gpu`: see `health`.
pub fn load(v: &MeView, cost: &laterna_algo_frametime::Cost, cap: f32, gpu: f32) -> Option<laterna_algo_frametime::Load> {
    let w = v.timing.as_ref().filter(|_| v.pace_ms > 0.0)?;
    let pace = v.pace_ms as f32;
    // a DeckLink card's queue is waited for in the outputs stage
    let work = w.mean.work() - if v.clocked { w.mean.get(Stage::Outputs) } else { 0.0 };
    let per_render = if cap > 0.0 { pace.max(1000.0 / cap) } else { pace };
    Some(laterna_algo_frametime::Load { patch: cost.mean_ms / per_render, mixer: work / pace, gpu: cost.gpu_ms.map(|_| gpu) })
}

/// The operator's three questions: are frames dropped (how many in the last minute, why), does it play smoothly, and
/// how much room does the patch on air leave (0..1, and what limits it). `cost`, `cap`: the patch on air's; `gpu`: the
/// part of the GPU's time that everything running takes.
fn health(v: &MeView, cost: Option<laterna_algo_frametime::Cost>, cap: f32, gpu: f32) -> Value {
    let now = std::time::Instant::now();
    let last = v.drops.last(now);
    let load = cost.and_then(|c| load(v, &c, cap, gpu).map(|l| (l, if c.mean_ms > 0.0 { l.patch * c.cpu_ms / c.mean_ms } else { 0.0 })));
    json!({
        "dropped": v.drops.last_minute(now), "recent": v.drops.recent(now), "lastDrop": last, "cause": last.map(|_| v.drops.cause.clone()),
        "smooth": last.is_none_or(|s| s > 10.0) && v.uneven_hz.is_none() && v.error.is_none(),
        "unevenHz": v.uneven_hz, "paceMs": v.pace_ms,
        "headroom": load.map(|(l, _)| l.headroom().0), "limit": load.map(|(l, _)| l.headroom().1),
        "load": load.map(|(l, work)| json!({"patch": l.patch, "patchWork": work, "mixer": l.mixer, "gpu": l.gpu})),
    })
}

/// A second of an ME's frames: fps, late frames, the frame period, ms per stage (mean, and in the busiest frame).
fn timing_json(w: &Second, target_fps: f64) -> Value {
    let stages: Vec<Value> = Stage::ALL.iter().map(|s| json!({"name": s.name(), "idle": s.idle(), "mean": w.mean.get(*s), "worst": w.worst.get(*s), "gpu": w.gpu[*s as usize]})).collect();
    let gpu: Option<f32> = w.gpu.iter().flatten().copied().reduce(|a, b| a + b);
    json!({"fps": w.fps, "late": w.late, "worstMs": w.worst_ms, "periodMs": 1000.0 / target_fps.max(1.0), "work": w.mean.work(), "worstWork": w.worst.work(), "gpu": gpu, "stages": stages})
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A switcher with one ME and an empty patch.
    pub fn shared_with(me: &str, tx: std::sync::mpsc::Sender<super::super::me::Cmd>) -> WebContext {
        static N: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("cn-shared-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(root.join("one")).unwrap();
        std::fs::write(root.join("one").join("patch.json"), "{}").unwrap();
        let groups = vec![super::super::pool::Group { name: "G".into(), folder: root.clone(), restart: None }];
        WebContext {
            routing: Routing { mes: vec![(me.into(), tx)], routes: Default::default(), show_file: None, devices: || vec![], wizard: None },
            setup: Default::default(),
            mes: vec![],
            pool: Arc::new(Pool::new(root, groups, false, &[]).unwrap()),
            active: Default::default(),
            log: Default::default(),
            edit_root: None,
            switches: Default::default(),
            controller: Default::default(),
            built: Default::default(),
        }
    }

    #[test]
    fn not_beside_another_switcher() {
        // (a sandbox may allow no ports)
        let Ok(l) = std::net::TcpListener::bind("127.0.0.1:0") else { return };
        let addr = l.local_addr().unwrap().to_string();
        assert!(port_free(&addr, std::time::Duration::ZERO).unwrap_err().contains("another switcher"));
        let t = std::thread::spawn(move || port_free(&addr, std::time::Duration::from_secs(5)));
        std::thread::sleep(std::time::Duration::from_millis(300));
        drop(l);
        t.join().unwrap().unwrap();
    }

    #[test]
    fn the_shows_frame_rate() {
        let (tx, rx) = std::sync::mpsc::channel();
        // the ME: takes every routing
        std::thread::spawn(move || {
            for c in rx {
                if let super::super::me::Cmd::Route(_, _, ack) = c {
                    let _ = ack.send(Ok(()));
                }
            }
        });
        let mut shared = shared_with("A", tx);
        let file = std::env::temp_dir().join(format!("cn-fps-{}.json", std::process::id()));
        std::fs::write(&file, r#"{"fps": 50, "mes": [{"name": "A"}]}"#).unwrap();
        shared.routing.show_file = Some(file.clone());
        let saved = || serde_json::from_str::<Value>(&std::fs::read_to_string(&file).unwrap()).unwrap()["fps"].clone();
        let r = set_outputs(&shared, &json!({"routes": [], "fps": 0}));
        assert_eq!((r["ok"].as_bool(), saved()), (Some(false), json!(50)));
        assert_eq!(set_outputs(&shared, &json!({"routes": []}))["ok"], true);
        assert_eq!(*shared.switches.want_fps.lock().unwrap(), None, "not asked for");
        for fps in [json!(25), json!(59.94)] {
            assert_eq!(set_outputs(&shared, &json!({"routes": [], "fps": fps}))["ok"], true);
            assert_eq!((shared.switches.want_fps.lock().unwrap().take(), saved()), (fps.as_f64(), fps));
        }
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn actions_from_the_page() {
        assert_eq!(parse_action("cue", Some(2), None, None), Some(Action::CueIndex(2)));
        assert_eq!(parse_action("program", Some(0), None, None), Some(Action::Program(0)));
        assert_eq!(parse_action("me", Some(1), None, None), Some(Action::SelectMe(1)));
        assert_eq!(parse_action("bus", Some(1), None, None), Some(Action::SelectMe(1)));
        assert_eq!(parse_action("auto", None, None, None), Some(Action::Auto));
        assert_eq!(parse_action("ontop", None, None, None), Some(Action::OnTop));
        assert_eq!(parse_action("reloadpgm", None, None, None), Some(Action::ReloadPgm));
        // the patch id travels with the action
        let (tx, rx) = std::sync::mpsc::channel();
        assert_eq!(act(&json!({"action": "cue", "index": 3, "id": "led/b"}), &tx)["ok"], true);
        assert_eq!(rx.try_recv().unwrap(), (None, Action::CueIndex(3), Some("led/b".to_string())));
        assert_eq!(parse_action("cue", None, None, None), None, "cue needs an index");
        assert_eq!(parse_action("quit", None, None, None), None, "the page cannot quit the switcher");
        assert_eq!(parse_action("keysource", Some(3), Some(1), None), Some(Action::KeySource(1, 3)));
        assert_eq!(parse_action("keyauto", None, Some(0), None), Some(Action::KeyAuto(0)));
        assert_eq!(parse_action("dskauto", None, Some(0), None), Some(Action::KeyAuto(0)), "the older name");
        assert_eq!(parse_action("keyrate-", None, Some(0), None), Some(Action::KeyRate(0, false)));
        assert_eq!(parse_action("cut", None, Some(0), None), None, "a key action needs a key name");
        assert_eq!(parse_action("brightness", None, None, Some(0.5)), Some(Action::Brightness(0.5)));
        assert_eq!(parse_action("brightness", None, None, None), None, "brightness needs a value");
    }

    #[test]
    fn state_lists_mes_and_tally() {
        let root = std::env::temp_dir().join(format!("cn-web-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for p in ["led/a b", "led/lt-x"] {
            std::fs::create_dir_all(root.join(p)).unwrap();
            std::fs::write(root.join(p).join("patch.json"), "{}").unwrap();
        }
        let groups = vec![super::super::pool::Group { name: "LED".into(), folder: root.join("led"), restart: None }];
        let pool = Arc::new(Pool::new(root.clone(), groups, false, &[]).unwrap());
        let view = Arc::new(Mutex::new(MeView { pgm: Some(("led/a b".into(), 1.0)), rate: 1.0, ..Default::default() }));
        let shared = WebContext {
            routing: Routing { mes: vec![], routes: Default::default(), show_file: None, devices: || vec![], wizard: None },
            setup: Default::default(),
            mes: vec![MeInfo { name: "LED".into(), size: (768, 256), view }],
            pool,
            active: Arc::new(AtomicUsize::new(0)),
            log: Arc::new(Mutex::new(Default::default())),
            edit_root: None,
            switches: Default::default(),
            controller: Default::default(),
            built: Default::default(),
        };
        let s = state(&shared, true);
        assert_eq!(s["mes"][0]["pgm"]["name"], "led/a b");
        assert_eq!(s["entries"][0]["edit"], "/edit/led/a%20b");
        assert_eq!(s["entries"][0]["keyByName"], false);
        assert_eq!(s["entries"][1]["keyByName"], true, "lt-: a key by name");
        assert_eq!(s["entries"][1]["restart"], true, "keys restart on take");
        assert_eq!(s["groups"][0]["name"], "LED");
        assert_eq!(s["mes"][0]["size"], json!([768, 256]));
        assert_eq!(s["reloadPgm"], false);
        assert_eq!(s["layout"]["order"], json!([]));
        assert_eq!(s["entries"][0]["cost"], Value::Null, "no cost before it ran");
        shared.pool.set_cost("led/a b", laterna_algo_frametime::Cost { mean_ms: 2.0, ..Default::default() });
        assert_eq!(state(&shared, true)["entries"][0]["cost"]["live"], true, "measured just now: it runs");
        assert_eq!(s["mes"][0]["timing"], Value::Null);
        let w = Second { fps: 50.0, mean: laterna_algo_frametime::Times([1.0; laterna_algo_frametime::STAGES]), ..Default::default() };
        let t = timing_json(&w, 50.0);
        assert_eq!(t["periodMs"], 20.0);
        assert_eq!(t["work"], 6.0, "waiting (clock, display, pace) left out");
        // smooth, dropped, headroom
        let mut v = MeView { pace_ms: 20.0, timing: Some(w), ..Default::default() };
        let cost = laterna_algo_frametime::Cost { mean_ms: 5.0, gpu_ms: Some(1.0), ..Default::default() };
        let h = health(&v, Some(cost), 0.0, 0.5);
        assert_eq!((&h["smooth"], &h["dropped"], &h["headroom"], &h["limit"]), (&json!(true), &json!(0), &json!(0.5), &json!("GPU")));
        assert_eq!(h["load"]["patch"], 0.25);
        assert_eq!(health(&v, Some(cost), 10.0, 0.5)["load"]["patch"], json!(5.0f32 / 100.0), "capped: 100 ms per render");
        assert_eq!(health(&v, None, 0.0, 0.5)["headroom"], Value::Null, "nothing on air");
        v.drops.add(std::time::Instant::now(), 2, "a took 30 ms".into());
        let h = health(&v, Some(cost), 0.0, 0.5);
        assert_eq!((&h["smooth"], &h["dropped"], &h["cause"]), (&json!(false), &json!(2), &json!("a took 30 ms")));
        assert_eq!(t["stages"][0]["name"], "clock");
        // the pages share a build; one that changed something gets its own
        let (a, b) = (state_text(&shared, true, false), state_text(&shared, true, false));
        assert!(Arc::ptr_eq(&a, &b));
        shared.pool.set_sel(Some("led/lt-x".into()));
        assert!(state_text(&shared, true, true).contains("\"sel\":\"led/lt-x\""));
        // the socket's messages: an action to the ME (no answer), a layout (an answer only when it is refused)
        let (tx, rx) = std::sync::mpsc::channel();
        assert_eq!(message(&shared, &json!({"act": {"me": 0, "action": "keyarm", "index": 1, "key": 0}}), &tx), None);
        assert_eq!(rx.try_recv().unwrap(), (Some(0), Action::KeyArm(0, 1), None));
        assert_eq!(message(&shared, &json!({"act": {"action": "nope"}}), &tx).unwrap()["ok"], false);
        assert_eq!(message(&shared, &json!({"layout": {"order": [1]}}), &tx).unwrap()["ok"], false);
        assert_eq!(message(&shared, &json!({"layout": {"order": []}}), &tx), None);
        let _ = std::fs::remove_dir_all(&root);
        shared.switches.reload_pgm.store(true, Ordering::Relaxed);
        assert_eq!(state(&shared, true)["reloadPgm"], true);
        let o = outputs_state(&shared);
        assert_eq!(o["mes"][0]["name"], "LED");
        assert_eq!(o["routes"], json!([]));
        // a routing for an ME that does not exist: refused before anything is applied
        let r = set_outputs(&shared, &json!({"routes": [{"syphon": "x", "me": "NOPE"}]}));
        assert_eq!(r["ok"], false);
        assert!(r["error"].as_str().unwrap().contains("NOPE"), "{}", r);
    }

    /// What a state build costs, on a show: LATERNA_SHOW=<folder with groups> cargo test state_cost -- --ignored --nocapture
    #[test]
    #[ignore]
    fn state_cost() {
        let root = PathBuf::from(std::env::var("LATERNA_SHOW").unwrap());
        let groups = std::fs::read_dir(&root).unwrap().flatten().filter(|e| e.path().is_dir()).map(|e| super::super::pool::Group { name: e.file_name().to_string_lossy().into(), folder: e.path(), restart: None }).collect();
        let shared = WebContext {
            routing: Routing { mes: vec![], routes: Default::default(), show_file: None, devices: || vec![], wizard: None },
            setup: Default::default(),
            mes: vec![],
            pool: Arc::new(Pool::new(root.clone(), groups, false, &[]).unwrap()),
            active: Default::default(),
            log: Default::default(),
            edit_root: Some(root),
            switches: Default::default(),
            controller: Default::default(),
            built: Default::default(),
        };
        let mut len = 0;
        let t = std::time::Instant::now();
        for _ in 0..200 {
            len = state(&shared, true).to_string().len();
        }
        println!("{} patches, {} bytes, {:.2} ms a build", shared.pool.entries().len(), len, t.elapsed().as_secs_f64() * 5.0);
    }

    #[test]
    fn routing_saved_in_show_json() {
        let dir = std::env::temp_dir().join(format!("cn-show-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("show.json");
        std::fs::write(&file, r#"{"buses": [{"name": "KEY", "folder": "k", "decklink": "0:1080p50:fillkey", "width": 1920}], "x": 1}"#).unwrap();
        let routes = vec![Route::parse(&json!({"decklink": "1:1080p50:fill", "me": "KEY", "feed": "clean", "ftb": false}), None).unwrap()];
        save_routes(&file, &routes, &Map::new()).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(v["x"], 1);
        assert_eq!(v["buses"][0], json!({"name": "KEY", "folder": "k", "width": 1920}));
        assert_eq!(v["outputs"], json!([{"decklink": "1:1080p50:fill", "me": "KEY", "feed": "clean", "ftb": false}]));
        // the output windows: one that is new or on another display, one that is gone
        let read = || serde_json::from_str::<Value>(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let at1 = json!({"display": 1, "fullscreen": true});
        save_routes(&file, &routes, &Map::from_iter([("KEY".to_string(), at1.clone())])).unwrap();
        assert_eq!(read()["buses"][0]["window"], at1);
        save_routes(&file, &routes, &Map::new()).unwrap();
        assert_eq!(read()["buses"][0]["window"], at1, "not asked for: stays");
        save_routes(&file, &routes, &Map::from_iter([("KEY".to_string(), Value::Null)])).unwrap();
        assert!(read()["buses"][0].get("window").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
