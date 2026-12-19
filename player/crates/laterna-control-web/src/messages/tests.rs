use laterna_core::api::command::{Command, MeCommand, MeId, WindowRequest};
use laterna_core::show::config::DisplayId;
use laterna_core::FrameRate;
use serde_json::{json, Value};

use super::*;

#[test]
fn one_command_or_a_list() {
    let cut = Command::Me(MeId(0), MeCommand::Cut);
    assert_eq!(commands(&json!({"me": 0, "do": "cut"})), Ok(vec![cut]));
    assert_eq!(commands(&json!([{"me": 0, "do": "cut"}, {"me": 1, "do": "auto"}])).map(|c| c.len()), Ok(2));
    assert!(commands(&json!([{"me": 0, "do": "cut"}, {"do": "nope"}])).unwrap_err().starts_with("command: there is no command"));
    assert!(commands(&json!({"act": {"action": "cut"}})).is_err(), "the older messages are gone");
}

#[test]
fn a_routing() {
    let routing = |v: Value| read::<RoutingRequest>(&v, "outputs").and_then(RoutingRequest::request);
    let r = routing(json!({"routes": [{"syphon": "x", "me": "LED"}, {"window": true, "me": "LED", "open": false, "display": 1}], "frameRate": 25})).unwrap();
    assert_eq!(r.routes.len(), 2);
    assert!(!r.routes[1].open, "a window's open is its route's too");
    assert_eq!(r.windows, [WindowRequest { route: 1, open: Some(false), display: Some(DisplayId(1)) }]);
    assert_eq!((r.frame_rate, r.trim), (Some(FrameRate::per_second(25)), false));
    let w = routing(json!({"routes": [{"window": true, "me": "LED"}], "trim": true})).unwrap();
    assert_eq!((w.windows[0].open, w.windows[0].display, w.trim), (None, None, true), "a window as it is");
    assert!(routing(json!({})).is_err());
    assert!(routing(json!({"routes": [], "frameRate": "x"})).is_err());
    assert!(routing(json!({"routes": [], "frameRate": 0})).is_err());
}
