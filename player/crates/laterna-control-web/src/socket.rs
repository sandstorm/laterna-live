//! Operate's WebSocket, on a port of its own next to the page (tiny_http's upgraded connection can't wait for a
//! message and push the state at once): the PIN in the address, then the state whenever it changed, and Operate's
//! `Command`s the other way (one, or a list).

use std::sync::Arc;
use std::time::Duration;

use crate::http::query;
use crate::messages::commands;
use crate::web::Web;

/// How often an Operate socket looks for a newer state.
const LOOK: Duration = Duration::from_millis(33);

/// An open Operate's WebSocket: the PIN in the address, then the state whenever it changed, and its commands.
pub(crate) fn socket(stream: std::net::TcpStream, web: &Web) {
    use tungstenite::handshake::server::{ErrorResponse, Request as WsRequest, Response as WsResponse};
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_nodelay(true);
    let check = |request: &WsRequest, response: WsResponse| -> Result<WsResponse, ErrorResponse> {
        let url = format!("/?{}", request.uri().query().unwrap_or(""));
        if query(&url, "pin").as_deref() == Some(web.config.pin.as_str()) {
            Ok(response)
        } else {
            let mut refused = ErrorResponse::new(Some("PIN needed".into()));
            *refused.status_mut() = tungstenite::http::StatusCode::FORBIDDEN;
            Err(refused)
        }
    };
    let Ok(mut ws) = tungstenite::accept_hdr(stream, check) else { return };
    let _ = ws.get_ref().set_read_timeout(Some(LOOK));
    let mut last: Arc<str> = "".into();
    loop {
        match ws.read() {
            Ok(tungstenite::Message::Text(text)) => {
                let commands = serde_json::from_str(text.as_str()).map_err(|e| format!("command: {}", e)).and_then(|v| commands(&v));
                let reply = web.send(commands);
                // what it says back matters only for an error
                if !reply.ok && ws.send(tungstenite::Message::text(serde_json::to_string(&reply).unwrap_or_default())).is_err() {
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
