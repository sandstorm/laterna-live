//! `start`: the HTTP server (four threads taking requests) and the pages' socket listener, and the address to print.

use std::sync::Arc;

use laterna_core::api::handle::SwitcherHandle;
use tiny_http::Server;

use crate::address::{from_outside, page_address};
use crate::images::ImageLibrary;
use crate::ui_files::{ui_build, INDEX_HTML};
use crate::web::Web;
use crate::{routes, socket, Config};

/// Threads answering HTTP requests.
const HTTP_THREADS: usize = 4;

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
    for _ in 0..HTTP_THREADS {
        let (server, web) = (server.clone(), web.clone());
        std::thread::spawn(move || {
            for request in server.incoming_requests() {
                routes::handle(request, &web);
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
