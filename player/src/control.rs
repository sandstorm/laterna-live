//! Live control (`play --control [addr]`): a WebSocket server that lets a browser page drive the running patch.
//! The browser runs the same patch (exported page or the cables.gl editor) with bridge/native-bridge.js, which
//! forwards port changes; ops are addressed by the patch's op id and port name, the same on both sides.
//!
//! Messages (JSON text frames), applied at the start of the next frame, in order:
//!   {"op": "<op id>", "port": "<port name>", "value": <number|bool|string|array|null>}   port.set(value)
//!   {"op": "<op id>", "port": "<port name>", "trigger": true}   out port: trigger(); in trigger port: run it
//!   {"var": "<variable name>", "value": <value>}   patch.setVarValue(name, value): a separate control patch
//!                                                   drives the render patch through shared variable names
//!   {"hello": "<client name>"}   logged
//! The server answers each connection once with {"ready": true, "ops": <op count>}.

use crate::engine::{Dir, Engine, Kind, Value};
use serde_json::Value as Json;
use std::net::TcpListener;
use std::sync::mpsc::{channel, Receiver, Sender};

pub enum Msg {
    Set { op: String, port: String, value: Json },
    Trigger { op: String, port: String },
    Var { name: String, value: Json },
}

pub struct Control {
    rx: Receiver<Msg>,
    /// the bound address (port 0 picks a free one)
    pub addr: std::net::SocketAddr,
}

impl Control {
    /// Starts listening on `addr` (host:port) in a background thread.
    pub fn listen(addr: &str, ops: usize) -> Result<Control, String> {
        let listener = TcpListener::bind(addr).map_err(|e| format!("--control {}: {}", addr, e))?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        eprintln!("control: listening on ws://{}", addr);
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let tx = tx.clone();
                std::thread::spawn(move || serve(stream, tx, ops));
            }
        });
        Ok(Control { rx, addr })
    }

    /// Applies the messages received since the last frame.
    pub fn apply(&self, e: &mut Engine) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Set { op, port, value } => {
                    if let Some(p) = find(e, &op, &port) {
                        e.set(p, Value::from_json(&value));
                    }
                }
                Msg::Var { name, value } => {
                    e.set_var_value(&name, Value::from_json(&value));
                }
                Msg::Trigger { op, port } => {
                    let Some(p) = find(e, &op, &port) else { continue };
                    if e.ports[p].dir == Dir::Out {
                        e.trigger(p);
                    } else if e.ports[p].kind == Kind::Trigger {
                        let o = e.ports[p].op;
                        e.with_op(o, |imp, e| imp.triggered(e, p));
                    }
                }
            }
        }
    }
}

fn find(e: &Engine, op: &str, port: &str) -> Option<usize> {
    let o = e.ops.iter().position(|s| s.id == op)?;
    e.find_port(o, port)
}

fn serve(stream: std::net::TcpStream, tx: Sender<Msg>, ops: usize) {
    let peer = stream.peer_addr().map(|a| a.to_string()).unwrap_or_default();
    let Ok(mut ws) = tungstenite::accept(stream) else { return };
    eprintln!("control: {} connected", peer);
    let _ = ws.send(tungstenite::Message::text(format!("{{\"ready\":true,\"ops\":{}}}", ops)));
    while let Ok(msg) = ws.read() {
        let text = match msg {
            tungstenite::Message::Text(t) => t.to_string(),
            tungstenite::Message::Close(_) => break,
            _ => continue,
        };
        let Ok(j) = serde_json::from_str::<Json>(&text) else {
            eprintln!("control: not JSON: {}", text.chars().take(80).collect::<String>());
            continue;
        };
        if let Some(name) = j.get("hello").and_then(|v| v.as_str()) {
            eprintln!("control: client {}", name);
            continue;
        }
        if let Some(name) = j.get("var").and_then(|v| v.as_str()) {
            let m = Msg::Var { name: name.to_string(), value: j.get("value").cloned().unwrap_or(Json::Null) };
            if tx.send(m).is_err() {
                break;
            }
            continue;
        }
        let (Some(op), Some(port)) = (j.get("op").and_then(|v| v.as_str()), j.get("port").and_then(|v| v.as_str())) else { continue };
        let (op, port) = (op.to_string(), port.to_string());
        let m = if j.get("trigger").and_then(|v| v.as_bool()) == Some(true) {
            Msg::Trigger { op, port }
        } else {
            Msg::Set { op, port, value: j.get("value").cloned().unwrap_or(Json::Null) }
        };
        if tx.send(m).is_err() {
            break;
        }
    }
    eprintln!("control: {} disconnected", peer);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn websocket_messages_arrive_in_order() {
        let c = match Control::listen("127.0.0.1:0", 3) {
            Ok(c) => c,
            // sandboxes without network: nothing to test
            Err(e) if e.contains("not permitted") => return eprintln!("skipped: {}", e),
            Err(e) => panic!("{}", e),
        };
        let (mut ws, _) = tungstenite::connect(format!("ws://{}", c.addr)).unwrap();
        let hello = ws.read().unwrap().into_text().unwrap();
        assert!(hello.contains("\"ready\":true"), "{}", hello);
        for m in [
            r#"{"hello":"test"}"#,
            r#"{"op":"a1","port":"Result","value":0.25}"#,
            r#"{"op":"b2","port":"Pressed","trigger":true}"#,
            r#"{"var":"speed","value":3}"#,
            "not json",
        ] {
            ws.send(tungstenite::Message::text(m)).unwrap();
        }
        let got: Vec<String> = (0..3)
            .map(|_| match c.rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap() {
                Msg::Set { op, port, value } => format!("set {} {} {}", op, port, value),
                Msg::Trigger { op, port } => format!("trigger {} {}", op, port),
                Msg::Var { name, value } => format!("var {} {}", name, value),
            })
            .collect();
        assert_eq!(got, ["set a1 Result 0.25", "trigger b2 Pressed", "var speed 3"]);
    }
}
