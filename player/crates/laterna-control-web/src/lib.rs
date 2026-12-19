//! The show's web server: the Web UI (Operate, for a browser or an iPad on the LAN, and Setup) and, handed in, the
//! cables editor. Everything needs the PIN: the address printed at start carries it (`?pin=1234`), the browser keeps
//! it in a cookie. The UI's messages are typed (`messages`) and become `Command`s; what it shows is the last `Snapshot` as
//! typed views (`ui_state`), serialized to JSON. Both are its TypeScript types too (`typescript`).
//!
//!   /                 Operate (ui/operate.html)
//!   ws://<host>:<ws port>/?pin=…   Operate's connection (its own port, given in the page): the state (as
//!                     /api/state) pushed whenever it changes, and Operate's `messages::Message`s the other way
//!   GET  /api/state   the state (Operate polls it while the socket is down)
//!   POST /api/message a socket message (Operate while its socket is down); POST /api/act, /api/layout: one of them
//!   /setup            Setup (ui/setup.html): GET|POST /api/outputs (`messages::OutputsRequest`), POST /api/identify,
//!                     POST /api/mes, GET|POST /api/setup (the DeckLink setup); each POST waits for its answer in
//!                     the snapshot (ask.rs)
//!   /api/image?id=<scene>&f=<choice>, POST /api/upload?name=<file>: the images an image control can choose
//!   /ui/<file>        the pages' scripts and styles
//!   anything else     the editor (/edit, /patch/...), if there is one

mod ask;
mod images;
pub mod messages;
pub mod typescript;
pub mod ui_state;

use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::Mutex;
use std::time::Duration;

use laterna_core::api::answer::RequestId;
use laterna_core::api::command::{Command, OutputCommand, RouteAnswer, SetupRequest, ShowCommand};
use laterna_core::api::handle::Handle;
use laterna_core::api::snapshot::Snapshot;
use serde::Serialize;
use serde_json::{json, Value};
use tiny_http::{Header, Method, Request, Response, Server};

use images::ImageLibrary;
use messages::{read, Act, Message, MesRequest, OutputsRequest, Reply, RoutingReply, UploadReply, WizardRequest};
use ui_state::WizardState;

const OPERATE_HTML: &str = include_str!("ui/operate.html");
const SETUP_HTML: &str = include_str!("ui/setup.html");

/// The pages' styles and scripts, compiled in, served at /ui/<path> (nothing else under /ui/). The scripts are the
/// bundles of src/ui/**/*.ts (build.ts, committed: building needs no Node).
macro_rules! ui_files {
    ($($path:literal),* $(,)?) => { &[$(($path, include_str!(concat!("ui/", $path)))),*] };
}
const UI_FILES: &[(&str, &str)] = ui_files![
    "common.css",
    "operate/base.css",
    "operate/grid.css",
    "operate/strip.css",
    "setup/setup.css",
    "bundle/operate.js",
    "bundle/setup.js",
];

/// Answers a request it knows, else hands it back.
pub type Fallback = Box<dyn Fn(Request) -> Option<Request> + Send + Sync>;

pub struct Config {
    /// host:port to listen on
    pub addr: String,
    pub pin: String,
    /// the show's folder (images, thumbnails)
    pub root: PathBuf,
    /// the cables editor (/edit, /patch/…)
    pub editor: Option<Fallback>,
    /// the DeckLink devices there are: (index, name, output modes)
    pub devices: fn() -> Vec<(String, String, Vec<String>)>,
    /// built with Syphon
    pub syphon: bool,
    /// Setup's changes are saved (there is a show.json)
    pub saves: bool,
}

/// What every request works with.
struct Web {
    config: Config,
    show: Handle,
    images: ImageLibrary,
    /// Operate with its socket's port and the PIN in it
    operate: String,
    build: String,
    /// the state's JSON as last built, and the snapshot it is of: every open UI gets the same one
    built: Mutex<Option<(Arc<Snapshot>, Arc<str>)>>,
}

impl Web {
    /// The state as JSON text, built once per snapshot however many UIs are open.
    fn state_text(&self) -> Arc<str> {
        let s = self.show.snapshot();
        // held during the build: another UI waits for this one instead of building its own
        let mut built = self.built.lock();
        if let Some((_, text)) = built.as_ref().filter(|(b, _)| Arc::ptr_eq(b, &s)) {
            return text.clone();
        }
        let extra = ui_state::Extra { editor: self.config.editor.is_some(), images: &self.images, build: &self.build };
        let text: Arc<str> = serde_json::to_string(&ui_state::state(&s, &extra)).unwrap_or_default().into();
        *built = Some((s, text.clone()));
        text
    }

    /// A message from Operate: sent; what it says back matters only for an error.
    fn operate(&self, m: Result<Message, String>) -> Reply {
        let command = m.and_then(|m| m.command(&self.show.snapshot()));
        Reply::of(command.map(|c| self.show.send(c)))
    }

    /// POST /api/outputs.
    fn set_outputs(&self, request: Result<OutputsRequest, String>) -> RoutingReply {
        let failed = |e| RoutingReply { ok: false, error: Some(e), saved: None, partly: None };
        let routing = match request {
            Err(e) => return failed(e),
            Ok(OutputsRequest::Retry { retry: true }) => {
                return match ask::ask(&self.show, |id| Command::Outputs(OutputCommand::Retry(id)), |s| s.answers.retry.as_ref()).and_then(|(r, _)| r) {
                    Ok(()) => RoutingReply { ok: true, error: None, saved: None, partly: None },
                    Err(e) => failed(e),
                };
            }
            Ok(OutputsRequest::Retry { retry: false }) => return failed("{\"routes\": [...]} needed".into()),
            Ok(OutputsRequest::Routing(r)) => r,
        };
        let request = match routing.request() {
            Ok(r) => r,
            Err(e) => return failed(e),
        };
        match ask::ask(&self.show, |id| Command::Outputs(OutputCommand::Route(id, request)), |s| s.answers.route.as_ref()).map(|(a, _)| a) {
            Ok(RouteAnswer { error: None, saved, .. }) => RoutingReply { ok: true, error: None, saved: Some(saved), partly: None },
            Ok(RouteAnswer { error: Some(e), partly, .. }) => RoutingReply { ok: false, error: Some(e), saved: None, partly: Some(partly) },
            Err(e) => failed(e),
        }
    }

    /// GET /api/setup: the DeckLink setup as it is; Setup is open (the setup ends when no surface shows it).
    fn look_at_setup(&self) -> WizardState {
        self.show.send(Command::Outputs(OutputCommand::Setup(RequestId::fresh(), SetupRequest::Look)));
        ui_state::wizard(&self.show.snapshot(), None)
    }

    /// POST /api/setup: started, answered or cancelled; the setup as the snapshot with the answer shows it.
    fn setup(&self, request: Result<SetupRequest, String>) -> WizardState {
        let answered = request.and_then(|r| ask::ask(&self.show, |id| Command::Outputs(OutputCommand::Setup(id, r)), |s| s.answers.setup.as_ref()));
        match answered {
            Ok((answer, s)) => ui_state::wizard(&s, answer.err()),
            Err(e) => ui_state::wizard(&Snapshot::default(), Some(e)),
        }
    }
}

/// Starts the server; returns the address to print (with the PIN) and the port.
pub fn start(config: Config, show: Handle) -> Result<(String, u16), String> {
    let addr = config.addr.clone();
    let server = Server::http(&addr).map_err(|e| format!("web: {}: {}", addr, e))?;
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(8600);
    let host = if addr.starts_with("127.") || addr.starts_with("localhost") { "127.0.0.1".to_string() } else { lan_ip().unwrap_or_else(|| "127.0.0.1".into()) };
    // Operate's WebSocket, on a port of its own next to the page (tiny_http's upgraded connection can't wait
    // for a message and push the state at once)
    let ws = std::net::TcpListener::bind((server.server_addr().to_ip().map(|a| a.ip()).unwrap_or([0, 0, 0, 0].into()), 0)).map_err(|e| format!("web: socket: {}", e))?;
    let ws_port = ws.local_addr().map(|a| a.port()).unwrap_or(0);
    let build = ui_build();
    let operate = OPERATE_HTML.replace("__WS_PORT__", &ws_port.to_string()).replace("__PIN__", &config.pin).replace("__BUILD__", &build);
    let web = Arc::new(Web { images: ImageLibrary::new(config.root.clone()), config, show, operate, build, built: Default::default() });
    let url = format!("http://{}:{}/?pin={}", host, port, web.config.pin);
    {
        let web = web.clone();
        std::thread::spawn(move || {
            for stream in ws.incoming().flatten() {
                let web = web.clone();
                std::thread::spawn(move || socket(stream, &web));
            }
        });
    }
    let server = Arc::new(server);
    for _ in 0..4 {
        let (server, web) = (server.clone(), web.clone());
        std::thread::spawn(move || {
            for req in server.incoming_requests() {
                handle(req, &web);
            }
        });
    }
    if host == "127.0.0.1" {
        return Ok((url, port));
    }
    // the name stays when the LAN address changes (DHCP): the one to bookmark
    Ok((local_name().map_or(url.clone(), |name| format!("http://{}:{}/?pin={}   or   {}", name, port, web.config.pin, url)), port))
}

/// Another server has the UI's port: the browser would go on showing that one, and both would write the same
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
            // (anything else: `start` says so, and the show runs without its UI)
            _ => return Ok(()),
        }
    }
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
/// one, else a new random one (remembered). Kept in `file`.
pub fn persistent_pin(cli: Option<String>, file: Option<PathBuf>) -> String {
    let saved = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let pin = cli.or_else(|| saved.clone()).unwrap_or_else(random_pin);
    if let (Some(f), true) = (&file, saved.as_ref() != Some(&pin)) {
        let _ = f.parent().map(std::fs::create_dir_all);
        if let Err(e) = std::fs::write(f, &pin) {
            log::warn!("web: could not remember the PIN in {}: {}", f.display(), e);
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

/// How often an Operate socket looks for a newer state.
const LOOK: Duration = Duration::from_millis(33);

/// An open Operate's WebSocket: the PIN in the address, then the state whenever it changed, and its messages.
fn socket(stream: std::net::TcpStream, web: &Web) {
    use tungstenite::handshake::server::{ErrorResponse, Request as WsRequest, Response as WsResponse};
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_nodelay(true);
    let check = |req: &WsRequest, resp: WsResponse| -> Result<WsResponse, ErrorResponse> {
        let q = req.uri().query().unwrap_or("");
        if query(&format!("/?{}", q), "pin").as_deref() == Some(web.config.pin.as_str()) {
            Ok(resp)
        } else {
            let mut e = ErrorResponse::new(Some("PIN needed".into()));
            *e.status_mut() = tungstenite::http::StatusCode::FORBIDDEN;
            Err(e)
        }
    };
    let Ok(mut ws) = tungstenite::accept_hdr(stream, check) else { return };
    let _ = ws.get_ref().set_read_timeout(Some(LOOK));
    let mut last: Arc<str> = "".into();
    loop {
        match ws.read() {
            Ok(tungstenite::Message::Text(t)) => {
                let message = serde_json::from_str::<Message>(t.as_str()).map_err(|e| format!("message: {}", e));
                let r = web.operate(message);
                if !r.ok && ws.send(tungstenite::Message::text(serde_json::to_string(&r).unwrap_or_default())).is_err() {
                    return;
                }
            }
            Ok(tungstenite::Message::Close(_)) => return,
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => return,
        }
        let now = web.state_text();
        if !Arc::ptr_eq(&now, &last) && now != last {
            if ws.send(tungstenite::Message::text(&*now)).is_err() {
                return;
            }
            last = now;
        }
    }
}

/// The largest image Operate may upload.
const MAX_UPLOAD: u64 = 32 << 20;

fn json_response(req: Request, v: &impl Serialize) {
    let _ = req.respond(Response::from_string(serde_json::to_string(v).unwrap_or_default()).with_header(header("Content-Type", "application/json")).with_header(header("Cache-Control", "no-cache")));
}

fn body(req: &mut Request) -> Value {
    let mut body = String::new();
    let _ = req.as_reader().read_to_string(&mut body);
    serde_json::from_str(&body).unwrap_or(Value::Null)
}

fn handle(mut req: Request, web: &Web) {
    let url = req.url().to_string();
    let path = url.split(['?', '#']).next().unwrap_or("").to_string();
    let pin = web.config.pin.as_str();
    let query_pin = query(&url, "pin");
    let authed = query_pin.as_deref() == Some(pin) || cookie_pin(&req).as_deref() == Some(pin);
    if !authed {
        let page = "<!DOCTYPE html><meta charset=utf-8><meta name=viewport content='width=device-width'><title>PIN</title>\
            <body style='font:18px system-ui;background:#1d1d1d;color:#ddd;margin:2em'><h1>PIN needed</h1>\
            <p>Open the address the switcher prints at start (it ends in <code>?pin=…</code>).</p>\
            <form><input name=pin inputmode=numeric autofocus style='font-size:24px;width:6em'> <button style='font-size:24px'>OK</button></form>";
        let _ = req.respond(Response::from_string(page).with_status_code(403).with_header(header("Content-Type", "text/html; charset=utf-8")));
        return;
    }
    let set_cookie = query_pin.is_some();
    let cookie = header("Set-Cookie", &format!("cnpin={}; Path=/; Max-Age=31536000; SameSite=Lax", pin));
    let post = *req.method() == Method::Post;
    let html = |page: &str| Response::from_string(page).with_header(header("Content-Type", "text/html; charset=utf-8")).with_header(header("Cache-Control", "no-cache"));
    match path.as_str() {
        "/" if !post => {
            let mut r = html(&web.operate);
            if set_cookie {
                r = r.with_header(cookie);
            }
            let _ = req.respond(r);
        }
        "/setup" if !post => {
            let _ = req.respond(html(SETUP_HTML));
        }
        // on a tablet's home screen: Operate as an app. It starts with the PIN (an app there has cookies of its own), and
        // the system fetches both without the browser's cookie, so their addresses carry it too
        "/app.webmanifest" => {
            let icon = |n: u32| json!({"src": format!("/icon-{}.png?pin={}", n, pin), "sizes": format!("{0}x{0}", n), "type": "image/png", "purpose": "any maskable"});
            let m = json!({
                "name": "Laterna Live Switcher", "short_name": "Switcher", "id": "/", "start_url": format!("/?pin={}", pin), "scope": "/",
                "display": "fullscreen", "display_override": ["fullscreen", "standalone"], "background_color": "#141414", "theme_color": "#141414",
                "icons": [icon(192), icon(512)],
            });
            let _ = req.respond(Response::from_string(m.to_string()).with_header(header("Content-Type", "application/manifest+json")));
        }
        "/api/state" => {
            let _ = req.respond(Response::from_string(&*web.state_text()).with_header(header("Content-Type", "application/json")).with_header(header("Cache-Control", "no-cache")));
        }
        "/api/act" if post => {
            let act = read::<Act>(&body(&mut req), "act");
            json_response(req, &web.operate(act.map(Message::Act)));
        }
        "/api/message" if post => {
            let message = read::<Message>(&body(&mut req), "message");
            json_response(req, &web.operate(message));
        }
        "/api/layout" if post => {
            let layout = read(&body(&mut req)["layout"], "layout");
            json_response(req, &web.operate(layout.map(Message::Layout)));
        }
        // an image a control can choose (its thumbnail in Operate): /api/image?id=<scene>&f=<choice>
        "/api/image" if !post => {
            let scenes = web.show.snapshot().scenes.clone();
            let file = query(&url, "id").zip(query(&url, "f")).and_then(|(id, f)| web.images.image_file(&scenes, &id, &f));
            match file.and_then(|f| std::fs::read(&f).ok().map(|b| (f, b))) {
                Some((f, bytes)) => {
                    let _ = req.respond(Response::from_data(bytes).with_header(header("Content-Type", mime(&f.to_string_lossy()))).with_header(header("Cache-Control", "max-age=60")));
                }
                None => not_found(req),
            }
        }
        // an image from Operate (the file itself as the body): into the show's images/ folder
        "/api/upload" if post => {
            let name = query(&url, "name").unwrap_or_default();
            let mut bytes = vec![];
            let added = match std::io::Read::read_to_end(&mut std::io::Read::take(req.as_reader(), MAX_UPLOAD + 1), &mut bytes) {
                Ok(_) if bytes.len() as u64 > MAX_UPLOAD => Err(format!("{}: larger than {} MB", name, MAX_UPLOAD >> 20)),
                Ok(_) => web.images.add_image(&name, &bytes),
                Err(e) => Err(e.to_string()),
            };
            json_response(req, &UploadReply::of(added));
        }
        "/api/outputs" if post => {
            let request = read::<OutputsRequest>(&body(&mut req), "outputs");
            json_response(req, &web.set_outputs(request));
        }
        "/api/outputs" => {
            let devices = (web.config.devices)().into_iter().map(|(id, name, modes)| ui_state::Device { id, name, modes }).collect();
            json_response(req, &ui_state::outputs(&web.show.snapshot(), devices, web.config.syphon, web.config.saves, run_id()));
        }
        "/api/identify" if post => {
            let asks = read::<messages::IdentifyRequest>(&body(&mut req), "identify").and_then(|r| r.asks());
            json_response(req, &Reply::of(asks.map(|a| web.show.send(Command::Outputs(OutputCommand::Identify(a))))));
        }
        // the show's MEs from now on (show.json): changed ones start again in place, another number restarts the show
        "/api/mes" if post => {
            let mes = read::<MesRequest>(&body(&mut req), "mes");
            let saved = mes.and_then(|m| ask::ask(&web.show, |id| Command::Show(ShowCommand::Mes(id, m.mes)), |s| s.answers.mes.as_ref())).and_then(|(r, _)| r);
            if saved.is_ok() {
                MES_SAVED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            json_response(req, &Reply::of(saved));
        }
        // the DeckLink wizard: what to show
        "/api/setup" if post => {
            let request = read::<Option<WizardRequest>>(&body(&mut req), "setup").map(|r| r.map_or(SetupRequest::Look, SetupRequest::from));
            json_response(req, &web.setup(request));
        }
        "/api/setup" => json_response(req, &web.look_at_setup()),
        p => {
            if let Some(n) = p.strip_prefix("/icon-").and_then(|p| p.strip_suffix(".png")).and_then(|n| n.parse::<u32>().ok()).filter(|n| [180, 192, 512].contains(n)) {
                let _ = req.respond(Response::from_data(icon(n)).with_header(header("Content-Type", "image/png")).with_header(header("Cache-Control", "max-age=86400")));
                return;
            }
            if let Some((_, text)) = p.strip_prefix("/ui/").and_then(|f| UI_FILES.iter().find(|(name, _)| *name == f)) {
                let _ = req.respond(Response::from_string(*text).with_header(header("Content-Type", mime(p))).with_header(header("Cache-Control", "no-cache")));
                return;
            }
            // the editor (with the cookie set when it was opened with ?pin=)
            let Some(editor) = &web.config.editor else { return not_found(req) };
            if set_cookie && !post && (p == "/edit" || p.starts_with("/edit/")) {
                // set the cookie, then load the page without the PIN in the address
                let to = url.split('?').next().unwrap_or("/edit").to_string();
                let _ = req.respond(Response::empty(302).with_header(cookie).with_header(header("Location", &to)));
                return;
            }
            if let Some(req) = editor(req) {
                not_found(req);
            }
        }
    }
}

/// MEs saved from Setup in this run (those that changed were started again in place).
static MES_SAVED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// This run of the process and its MEs: Setup, waiting for new MEs (the next process, or MEs started again in
/// place) sees it change.
fn run_id() -> u64 {
    static ID: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let start = *ID.get_or_init(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64));
    start + MES_SAVED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Which UI this program serves: an open Operate loads itself again when it meets another.
fn ui_build() -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    OPERATE_HTML.hash(&mut h);
    UI_FILES.hash(&mut h);
    // (started again: the MEs may be others)
    run_id().hash(&mut h);
    format!("{:016x}", h.finish())
}

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap()
}

fn not_found(req: Request) {
    let _ = req.respond(Response::from_string("not found").with_status_code(404).with_header(header("Content-Type", "text/plain")));
}

fn mime(path: &str) -> &'static str {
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
fn query(url: &str, key: &str) -> Option<String> {
    let q = url.split_once('?')?.1;
    q.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        // in a query a space can be a "+"
        (k == key).then(|| percent_encoding::percent_decode_str(&v.replace('+', " ")).decode_utf8_lossy().into_owned())
    })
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

#[cfg(test)]
mod tests {
    use super::*;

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

    /// The files under /ui/ the pages name.
    fn named_files() -> Vec<(&'static str, String)> {
        let mut named = vec![];
        for (page, text) in [("operate.html", OPERATE_HTML), ("setup.html", SETUP_HTML)] {
            for part in text.split("\"/ui/").skip(1) {
                named.push((page, part.split('"').next().unwrap_or_default().to_string()));
            }
        }
        named
    }

    #[test]
    fn every_ui_file_is_served() {
        let served: Vec<&str> = UI_FILES.iter().map(|(f, _)| *f).collect();
        for (page, file) in named_files() {
            assert!(served.contains(&file.as_str()), "{page} names /ui/{file}, which is not in UI_FILES");
        }
        // and no style or bundle on disk is left out (the TypeScript sources are bundled, not served)
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
        let mut dirs = vec![root.clone()];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p);
                } else {
                    let name = p.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
                    if !(name.ends_with(".css") || name.starts_with("bundle/")) {
                        continue;
                    }
                    assert!(served.contains(&name.as_str()), "src/ui/{name} is not in UI_FILES");
                }
            }
        }
        assert_eq!(mime("/ui/bundle/operate.js"), "text/javascript; charset=utf-8");
        assert_eq!(mime("/ui/common.css"), "text/css; charset=utf-8");
    }

    /// Runs one of the UI's build tools in the crate's folder, where `npm ci` installed them (mise r ui:install);
    /// None (and a note) without them.
    fn ui_tool(program: &str, args: &[&str]) -> Option<std::process::Output> {
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        if !crate_dir.join("node_modules/.package-lock.json").exists() {
            eprintln!("skipped: the UI's build tools are not installed (mise r ui:install)");
            return None;
        }
        let out = std::process::Command::new(program).args(args).current_dir(crate_dir).output();
        match out {
            Ok(out) => Some(out),
            Err(e) => {
                eprintln!("skipped: {program}: {e}");
                None
            }
        }
    }

    /// The UI's TypeScript type-checks (strict).
    #[test]
    fn ui_type_checks() {
        let Some(out) = ui_tool("node", &["node_modules/typescript/bin/tsc", "-p", "."]) else { return };
        assert!(out.status.success(), "tsc (mise r ui:check):\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }

    /// The committed bundles are those of the sources as they are.
    #[test]
    fn ui_bundles_are_current() {
        let Some(out) = ui_tool("node", &["build.ts", "--check"]) else { return };
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }
}
