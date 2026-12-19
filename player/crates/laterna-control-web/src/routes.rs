//! What each address answers (everything behind the PIN):
//!
//! ```text
//!   /                 Operate (ui/operate.html)
//!   ws://<host>:<socket port>/?pin=…   Operate's connection (`socket`, its port given in the page)
//!   GET  /api/state   the state (Operate polls it while the socket is down)
//!   POST /api/message a socket message (Operate while its socket is down); POST /api/act, /api/arrangement: one of them
//!   /setup            Setup (ui/setup.html): GET|POST /api/outputs, POST /api/identify, POST /api/mes,
//!                     GET|POST /api/setup (the DeckLink setup); each POST waits for its answer in the snapshot (ask.rs)
//!   /api/image?id=<scene>&f=<choice>, POST /api/upload?name=<file>: the images an image control can choose
//!   /ui/<file>, /app.webmanifest, /icon-<n>.png   the pages' scripts and styles, the app (`app`)
//!   anything else     the editor (/edit, /patch/...), if there is one
//! ```

use laterna_core::api::command::{Command, OutputCommand, WizardRequest, ShowCommand};
use tiny_http::{Method, Request, Response};

use crate::http::{header, html_response, json_body, json_response, json_text_response, mime, not_found, query};
use crate::messages::{self, read, Act, MesRequest, Message, OutputsRequest, Reply, UploadReply, WizardRequestJson};
use crate::pin;
use crate::ui_files::{mes_saved, run_id, SETUP_HTML, UI_FILES};
use crate::web::Web;
use crate::{app, ask, ui_state};

/// The largest image Operate may upload.
const MAX_UPLOAD: u64 = 32 << 20;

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
        "/" if !post => {
            let mut response = html_response(&web.operate);
            if pin_in_address {
                response = response.with_header(pin::set_cookie(&web.config.pin));
            }
            let _ = request.respond(response);
        }
        "/setup" if !post => {
            let _ = request.respond(html_response(SETUP_HTML));
        }
        "/app.webmanifest" => {
            let manifest = app::manifest(&web.config.pin).to_string();
            let _ = request.respond(Response::from_string(manifest).with_header(header("Content-Type", "application/manifest+json")));
        }
        "/api/state" => json_text_response(request, &web.state_text()),
        "/api/act" if post => {
            let act = read::<Act>(&json_body(&mut request), "act");
            json_response(request, &web.operate(act.map(Message::Act)));
        }
        "/api/message" if post => {
            let message = read::<Message>(&json_body(&mut request), "message");
            json_response(request, &web.operate(message));
        }
        "/api/arrangement" if post => {
            let arrangement = read(&json_body(&mut request)["arrangement"], "arrangement");
            json_response(request, &web.operate(arrangement.map(Message::Arrangement)));
        }
        "/api/image" if !post => image(request, &url, web),
        "/api/upload" if post => upload(request, &url, web),
        "/api/outputs" if post => {
            let outputs = read::<OutputsRequest>(&json_body(&mut request), "outputs");
            json_response(request, &web.set_outputs(outputs));
        }
        "/api/outputs" => {
            let devices = (web.config.devices)().into_iter().map(|(id, name, modes)| ui_state::Device { id, name, modes }).collect();
            json_response(request, &ui_state::outputs(&web.show.snapshot(), devices, web.config.syphon, web.config.saves, run_id()));
        }
        "/api/identify" if post => {
            let requests = read::<messages::IdentifyRequestJson>(&json_body(&mut request), "identify").and_then(|identify| identify.requests());
            json_response(request, &Reply::of(requests.map(|requests| web.show.send(Command::Outputs(OutputCommand::Identify(requests))))));
        }
        "/api/mes" if post => save_mes(request, web),
        // the DeckLink wizard: what to show
        "/api/setup" if post => {
            let setup = read::<Option<WizardRequestJson>>(&json_body(&mut request), "setup").map(|asked| asked.map_or(WizardRequest::Look, WizardRequest::from));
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

/// POST /api/mes: the show's MEs from now on (show.json): changed ones start again in place, another number
/// restarts the show.
fn save_mes(mut request: Request, web: &Web) {
    let mes = read::<MesRequest>(&json_body(&mut request), "mes");
    let ask_saved = |mes: MesRequest| ask::ask(&web.show, |id| Command::Show(ShowCommand::Mes(id, mes.mes)), |s| s.answers.mes.as_ref());
    let saved = mes.and_then(ask_saved).and_then(|(answer, _)| answer);
    if saved.is_ok() {
        mes_saved();
    }
    json_response(request, &Reply::of(saved));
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
