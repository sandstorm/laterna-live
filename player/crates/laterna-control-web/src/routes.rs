//! What each address answers (everything behind the PIN):
//!
//! ```text
//!   / and /setup      the page (web-ui/); which of its screens it opens is in its address
//!   ws://<host>:<socket port>/?pin=…   the page's connection (`socket`, its port given in the page)
//!   GET  /api/state   the whole state, as the socket's first message (the page polls it while the socket is down)
//!   GET  /api/timeline?scene=<scene>   what is in a timeline (asked for when the state has another revision of it)
//!   GET  /api/song/peaks?scene=<timeline>&file=<file>   a sound file's waveform: a byte for each 1/50 s (without a scene: the
//!                     music player's)
//!   GET  /api/song-folders   the linked folders with sound files, and what is in them; POST a path: links one
//!   POST /api/song?scene=<timeline>&name=<file>   a sound file into the timeline's folder (without a scene: into the
//!                     show's folder of music)
//!   POST /api/command a `Command` or a list of them, as on the socket (while that is down, and Setup)
//!   GET|POST /api/outputs (a `RoutingRequest`), POST /api/retry, GET|POST /api/setup (a `WizardRequest`:
//!                     the DeckLink setup): Setup's; each POST waits for its answer in the snapshot (ask.rs)
//!   GET  /api/show    the show's files and folders, the other shows, the QR code (Setup's screen "Show")
//!   POST /api/show/groups (a `NewGroup`)   one more folder of scenes
//!   POST /api/show/find, /api/show/open (the folder as text): whether a show there would start; it instead of this one
//!   POST /api/renders (a `RenderRequest`), /api/renders/stop   a render (thumbnails, audio gains) started in setup mode, or
//!                     ended; how far it is: the state
//!   /api/image?id=<scene>&f=<choice>, POST /api/upload?name=<file>: the images an image control can choose
//!   /ui/<file>, /app.webmanifest, /icon-<n>.png   the page's script and style, the app (`app`)
//!   anything else     the editor (/edit, /patch/...), if there is one
//! ```

use laterna_core::show::settings::{ShowMode, NOT_IN_SETUP_MODE};
use laterna_core::api::command::InternalCommand;
use tiny_http::{Method, Request, Response};

use crate::http::{header, html_response, json_body, json_response, mime, not_found, query};
use crate::messages::{self, read, Reply, UploadReply};
use crate::pin;
use crate::ui_files::{run_id, UI_FILES};
use crate::web::Web;
use crate::{app, songs, ui_state};

/// The largest image Operate may upload.
const MAX_UPLOAD: u64 = 32 << 20;

/// Whether `request` can take long: it reads an upload, lists linked folders on a disk, or waits for the show's answer.
pub(crate) fn is_slow(request: &Request) -> bool {
    let post = *request.method() == Method::Post;
    let path = request.url().split(['?', '#']).next().unwrap_or("");
    match path {
        "/api/song-folders" | "/api/show/find" | "/api/show/open" => true,
        "/api/song" | "/api/upload" | "/api/outputs" | "/api/setup" | "/api/retry" | "/api/show/groups" => post,
        _ => false,
    }
}

pub(crate) fn handle(mut request: Request, web: &Web) {
    let url = request.url().to_string();
    let path = url.split(['?', '#']).next().unwrap_or("").to_string();
    if !pin::authorized(&request, &url, &web.config.pin) {
        return pin::ask_for_pin(request);
    }
    // the cookie is set from an address with the PIN
    let pin_in_address = query(&url, "pin").is_some();
    let post = *request.method() == Method::Post;
    match path.as_str() {
        "/" | "/setup" if !post => {
            let mut response = html_response(&web.page);
            if pin_in_address {
                response = response.with_header(pin::set_cookie(&web.config.pin));
            }
            let _ = request.respond(response);
        }
        "/app.webmanifest" => {
            let manifest = app::manifest(&web.config.pin).to_string();
            let _ = request.respond(Response::from_string(manifest).with_header(header("Content-Type", "application/manifest+json")));
        }
        "/api/state" => json_response(request, &web.first_message()),
        "/api/timeline" if !post => match query(&url, "scene").and_then(|scene| ui_state::timeline_content(&web.show.snapshot(), &scene)) {
            Some(content) => json_response(request, &content),
            None => not_found(request),
        },
        "/api/song/peaks" if !post => song_peaks(request, &url, web),
        "/api/song" if post => add_song(request, &url, web),
        "/api/song-folders" if !post => json_response(request, &ui_state::song_folders(&web.show.snapshot(), &*web.config.folder)),
        "/api/song-folders" if post => {
            let named = read::<String>(&json_body(&mut request), "folder");
            json_response(request, &Reply::of(named.and_then(|folder| web.link_song_folder(&folder))));
        }
        "/api/command" if post => {
            let commands = messages::commands(&json_body(&mut request));
            json_response(request, &web.send(commands));
        }
        "/api/image" if !post => image(request, &url, web),
        "/api/scene-view" if !post => scene_view(request, web),
        "/api/upload" if post => upload(request, &url, web),
        "/api/outputs" if post => {
            let routing = read(&json_body(&mut request), "outputs");
            json_response(request, &web.set_outputs(routing));
        }
        "/api/outputs" => {
            let devices = (web.config.devices)().into_iter().map(|(id, name, modes)| ui_state::Device { id, name, modes }).collect();
            json_response(request, &ui_state::outputs(&web.show.snapshot(), devices, web.config.syphon, web.config.saves, run_id()));
        }
        "/api/retry" if post => json_response(request, &web.retry()),
        "/api/show" if !post => json_response(request, &web.show_setup()),
        "/api/show/groups" if post => {
            let group = read(&json_body(&mut request), "group");
            json_response(request, &web.add_group(group));
        }
        "/api/show/find" if post => {
            let found = read::<String>(&json_body(&mut request), "folder").and_then(|folder| web.config.folder.find_show(&folder));
            json_response(request, &ui_state::found_show(found));
        }
        "/api/show/open" if post => open_show(request, web),
        "/api/renders" if post => {
            let job = read(&json_body(&mut request), "render");
            json_response(request, &Reply::of(job.and_then(|job| web.start_render(job))));
        }
        "/api/renders/stop" if post => json_response(request, &Reply::of(web.stop_render())),
        // the DeckLink wizard: what to show
        "/api/setup" if post => {
            let setup = read(&json_body(&mut request), "setup");
            json_response(request, &web.setup(setup));
        }
        "/api/setup" => json_response(request, &web.look_at_setup()),
        other => static_file_or_editor(request, other, &url, pin_in_address, post, web),
    }
}

/// GET /api/image?id=<scene>&f=<choice>: an image a control can choose (its thumbnail in Operate).
fn image(request: Request, url: &str, web: &Web) {
    let scenes = web.show.snapshot().scenes.clone();
    let file = query(url, "id").zip(query(url, "f")).and_then(|(id, choice)| web.images.image_file(&scenes, &id, &choice));
    match file.and_then(|file| std::fs::read(&file).ok().map(|bytes| (file, bytes))) {
        Some((file, bytes)) => {
            let response = Response::from_data(bytes).with_header(header("Content-Type", mime(&file.to_string_lossy()))).with_header(header("Cache-Control", "max-age=60"));
            let _ = request.respond(response);
        }
        None => not_found(request),
    }
}

/// GET /api/scene-view: the 3D view's newest picture (a JPEG; its number in X-Picture), while a page asks for it
/// (`ShowCommand::ViewScene`); else 404.
fn scene_view(request: Request, web: &Web) {
    match web.show.snapshot().scene_view.clone() {
        Some(picture) => {
            let response = Response::from_data(picture.jpeg.clone())
                .with_header(header("Content-Type", "image/jpeg"))
                .with_header(header("Cache-Control", "no-store"))
                .with_header(header("X-Picture", &picture.number.to_string()));
            let _ = request.respond(response);
        }
        None => not_found(request),
    }
}

/// POST /api/upload?name=<file>: an image from Operate (the file itself as the body), into the show's images/ folder.
fn upload(mut request: Request, url: &str, web: &Web) {
    let name = query(url, "name").unwrap_or_default();
    let mut bytes = vec![];
    let read = std::io::Read::read_to_end(&mut std::io::Read::take(request.as_reader(), MAX_UPLOAD + 1), &mut bytes);
    let added = match read {
        Ok(_) if bytes.len() as u64 > MAX_UPLOAD => Err(format!("{}: larger than {} MB", name, MAX_UPLOAD >> 20)),
        Ok(_) => web.images.add_image(&name, &bytes),
        Err(e) => Err(e.to_string()),
    };
    json_response(request, &UploadReply::of(added));
}

/// GET /api/song/peaks: how loud a sound file is, 0..255, `PEAKS_PER_SECOND`.
fn song_peaks(request: Request, url: &str, web: &Web) {
    let snapshot = web.show.snapshot();
    let owner = ui_state::song_owner(query(url, "scene"));
    let facts = query(url, "file").and_then(|file| ui_state::song_facts(&snapshot, &owner, &file));
    match facts {
        Some(facts) => {
            let _ = request.respond(Response::from_data(facts.peaks.to_vec()).with_header(header("Content-Type", "application/octet-stream")).with_header(header("Cache-Control", "no-cache")));
        }
        None => not_found(request),
    }
}

/// POST /api/song: a sound file (the file itself as the body) into the timeline's folder, or that of the show's
/// music; answered with its name there. Not only in setup mode: songs are content, set up on the fly (`Command::needs_setup`).
fn add_song(mut request: Request, url: &str, web: &Web) {
    let (owner, name) = (ui_state::song_owner(query(url, "scene")), query(url, "name").unwrap_or_default());
    let folder = songs::folder(&web.config.root, &web.show.snapshot(), &owner);
    let added = folder.and_then(|folder| songs::add(&folder, &name, request.as_reader()));
    if added.is_ok() {
        web.show.send(InternalCommand::SongAdded);
    }
    json_response(request, &UploadReply::of(added));
}

/// POST /api/show/open: another show instead of this one, if it would start and setup mode is on. Answered first: opening it ends this server.
fn open_show(mut request: Request, web: &Web) {
    let folder = &web.config.folder;
    let named = read::<String>(&json_body(&mut request), "folder");
    let may_open = web.show.snapshot().mode == ShowMode::Setup;
    let found = if may_open { named.and_then(|name| folder.find_show(&name)) } else { Err(NOT_IN_SETUP_MODE.into()) };
    json_response(request, &Reply::of(found.as_ref().map(|_| ()).map_err(String::clone)));
    if let Ok(show) = found {
        folder.open_show(&show.folder);
    }
}

/// The app's icon, a file under /ui/, else the editor (with the cookie set when it was opened with ?pin=).
fn static_file_or_editor(request: Request, path: &str, url: &str, pin_in_address: bool, post: bool, web: &Web) {
    let icon_size = path.strip_prefix("/icon-").and_then(|p| p.strip_suffix(".png")).and_then(|n| n.parse::<u32>().ok()).filter(|n| app::ICON_SIZES.contains(n));
    if let Some(size) = icon_size {
        let _ = request.respond(Response::from_data(app::icon(size)).with_header(header("Content-Type", "image/png")).with_header(header("Cache-Control", "max-age=86400")));
        return;
    }
    if let Some((_, text)) = path.strip_prefix("/ui/").and_then(|file| UI_FILES.iter().find(|(name, _)| *name == file)) {
        let _ = request.respond(Response::from_string(*text).with_header(header("Content-Type", mime(path))).with_header(header("Cache-Control", "no-cache")));
        return;
    }
    let Some(editor) = &web.config.editor else { return not_found(request) };
    if pin_in_address && !post && (path == "/edit" || path.starts_with("/edit/")) {
        // set the cookie, then load the page without the PIN in the address
        let to = url.split('?').next().unwrap_or("/edit").to_string();
        let _ = request.respond(Response::empty(302).with_header(pin::set_cookie(&web.config.pin)).with_header(header("Location", &to)));
        return;
    }
    if let Some(request) = editor(request) {
        not_found(request);
    }
}
