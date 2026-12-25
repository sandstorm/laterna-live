use laterna_core::api::command::Command;
use laterna_show_mixing::MeCommand;
use laterna_show_types::ids::MeId;
use laterna_core::show::routing::display::DisplayId;
use laterna_core::show::routing::output_window::{OutputWindow, WindowId};
use laterna_core::show::routing::route::{OutputName, Route, Sink};
use laterna_core::show::settings::FullScreen;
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
    let routing = |v: Value| read::<RoutingRequest>(&v, "outputs").map(RoutingRequest::request);
    let sent = json!({"routes": [
        {"syphon": "x", "me": "LED"},
        {"window": {"id": 2, "display": 1, "fullScreen": true}, "me": "LED", "open": false},
        {"decklink": "0:1080p50:fill", "multiview": true, "name": "Desk"},
    ], "frameRate": 25, "restart": true});
    let request = routing(sent).unwrap();
    let window = OutputWindow { display: Some(DisplayId(1)), full_screen: FullScreen(true), ..OutputWindow::new(WindowId(2)) };
    assert_eq!(request.routes, [
        Route::program(Sink::Syphon("x".into()), &"LED".into()),
        Route::program(Sink::Window(window), &"LED".into()).with_open(false),
        Route::multiview(Sink::DeckLink("0:1080p50:fill".into())).with_name(OutputName::new("Desk")),
    ]);
    assert_eq!((request.frame_rate, request.adjust, request.restart), (Some(FrameRate::per_second(25)), false, true));
    let adjust = routing(json!({"routes": [], "adjust": true})).unwrap();
    assert_eq!((adjust.frame_rate, adjust.adjust, adjust.restart), (None, true, false));
    assert!(routing(json!({})).is_err());
    assert!(routing(json!({"routes": [], "frameRate": "x"})).is_err());
    assert!(routing(json!({"routes": [], "frameRate": 0})).is_err());
}
