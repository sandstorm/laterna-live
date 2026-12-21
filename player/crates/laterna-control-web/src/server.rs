//! `start`: the HTTP server (four threads taking requests, and one of its own for each that can take long) and the pages' socket
//! listener, and the address to print.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use laterna_core::api::handle::SwitcherHandle;
use tiny_http::{Request, Response, Server};

use crate::address::{from_outside, page_address};
use crate::http::header;
use crate::images::ImageLibrary;
use crate::ui_files::{ui_build, INDEX_HTML};
use crate::web::Web;
use crate::{routes, socket, Config};

/// Threads answering HTTP requests.
const HTTP_THREADS: usize = 4;
/// At most this many requests that can take long at once (`routes::is_slow`), each on a thread of its own.
const SLOW_THREADS: usize = 8;

/// Starts the server; returns the address to print (with the PIN) and the port.
pub fn start(config: Config, show: SwitcherHandle) -> Result<(String, u16), String> {
    let (addr, pin) = (config.addr.clone(), config.pin.clone());
    let server = Server::http(&addr).map_err(|e| format!("web: {}: {}", addr, e))?;
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(8600);
    let ip = server.server_addr().to_ip().map(|a| a.ip()).unwrap_or([0, 0, 0, 0].into());
    let sockets = std::net::TcpListener::bind((ip, 0)).map_err(|e| format!("web: socket: {}", e))?;
    let socket_port = sockets.local_addr().map(|a| a.port()).unwrap_or(0);
    let build = ui_build();
    let page = INDEX_HTML.replace("__WS_PORT__", &socket_port.to_string()).replace("__PIN__", &config.pin).replace("__BUILD__", &build);
    let web = Arc::new(Web { images: ImageLibrary::new(config.root.clone()), config, port, show, page, build, built: Default::default() });
    accept_sockets(sockets, web.clone());
    let server = Arc::new(server);
    let slow = Arc::new(Slow::new(SLOW_THREADS));
    for _ in 0..HTTP_THREADS {
        let (server, web, slow) = (server.clone(), web.clone(), slow.clone());
        std::thread::spawn(move || {
            for request in server.incoming_requests() {
                if routes::is_slow(&request) {
                    slow.handle(request, &web);
                } else {
                    routes::handle(request, &web);
                }
            }
        });
    }
    let outside = from_outside(&addr, port, &pin);
    Ok((if outside.is_empty() { page_address("127.0.0.1", port, &pin) } else { outside.join("   or   ") }, port))
}

/// A thread per socket.
fn accept_sockets(listener: std::net::TcpListener, web: Arc<Web>) {
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let web = web.clone();
            std::thread::spawn(move || socket::socket(stream, &web));
        }
    });
}

/// The requests that can take long (an upload, a listing of linked folders, a question that waits for the show) run beside the
/// others: four of them would hold every HTTP thread, and no page would load, no command get through.
struct Slow {
    running: Arc<AtomicUsize>,
    most: usize,
}

/// One slow request running; it counts until it is dropped.
struct SlowTurn(Arc<AtomicUsize>);

impl Drop for SlowTurn {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Slow {
    fn new(most: usize) -> Slow {
        Slow { running: Arc::default(), most }
    }

    /// A turn, if fewer than `most` run.
    fn turn(&self) -> Option<SlowTurn> {
        let taken = self.running.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |now| (now < self.most).then_some(now + 1));
        taken.ok().map(|_| SlowTurn(self.running.clone()))
    }

    /// `request` on a thread of its own; refused while `most` run.
    fn handle(&self, request: Request, web: &Arc<Web>) {
        let Some(turn) = self.turn() else {
            let busy = r#"{"ok": false, "error": "the switcher is busy: try again"}"#;
            let _ = request.respond(Response::from_string(busy).with_status_code(503).with_header(header("Content-Type", "application/json")));
            return;
        };
        let web = web.clone();
        std::thread::spawn(move || {
            let _turn = turn;
            routes::handle(request, &web);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_requests_have_a_limit() {
        let slow = Slow::new(2);
        let (first, second) = (slow.turn(), slow.turn());
        assert!(first.is_some() && second.is_some());
        assert!(slow.turn().is_none(), "the third waits for one to end");
        drop(first);
        assert!(slow.turn().is_some());
    }
}
