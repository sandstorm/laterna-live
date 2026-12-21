use laterna_core::api::command::{Command, MeCommand, MeId, WindowPlace, WindowRequest};
use laterna_core::show::config::DisplayId;
use laterna_core::show::route::{OutputName, Route};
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
    assert_eq!(r.windows, [WindowRequest { route: 1, open: Some(false), place: Some(WindowPlace::Display(DisplayId(1))) }]);
    let floats = routing(json!({"routes": [
        {"window": true, "me": "LED", "display": null},
        {"window": true, "multiview": true, "me": "", "feed": "program", "ftb": true, "open": true, "display": null, "name": "Desk"},
    ]})).unwrap();
    assert_eq!(floats.windows[0].place, Some(WindowPlace::Floating), "null is a floating window");
    assert_eq!(floats.windows[1], WindowRequest { route: 1, open: Some(true), place: Some(WindowPlace::Floating) });
    assert_eq!(floats.routes[1], Route::multiview().with_name(OutputName::new("Desk")));
    assert!(routing(json!({"routes": [{"syphon": "x", "multiview": true}]})).unwrap_err().contains("not to DeckLink or Syphon"));
    assert_eq!((r.frame_rate, r.trim), (Some(FrameRate::per_second(25)), false));
    let w = routing(json!({"routes": [{"window": true, "me": "LED"}], "trim": true})).unwrap();
    assert_eq!((w.windows[0].open, w.windows[0].place, w.trim), (None, None, true), "a window as it is");
    assert!(routing(json!({})).is_err());
    assert!(routing(json!({"routes": [], "frameRate": "x"})).is_err());
    assert!(routing(json!({"routes": [], "frameRate": 0})).is_err());
}
