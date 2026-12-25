use laterna_core::api::command::{Command, NewRouting, RouteRequest};
use laterna_show_mixing::MeCommand;
use laterna_show_types::ids::MeId;
use laterna_core::show::routing::display::DisplayId;
use laterna_core::show::routing::output_window::{OutputWindow, WindowId};
use laterna_core::show::routing::route::{OutputName, Route, Sink};
use laterna_core::show::settings::{FullScreen, Open};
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
    let routing = |v: Value| read::<RouteRequest>(&v, "outputs");
    let sent = json!({"do": "applyWithRestart", "routes": [
        {"syphon": "x", "me": "LED"},
        {"window": {"id": 2, "display": 1, "fullScreen": true}, "me": "LED", "open": false},
        {"decklink": "0:1080p50:fill", "multiview": true, "name": "Desk"},
    ], "frameRate": 25});
    let RouteRequest::ApplyWithRestart(asked) = routing(sent).unwrap() else { panic!("another request") };
    let window = OutputWindow { display: Some(DisplayId(1)), full_screen: FullScreen(true), ..OutputWindow::new(WindowId(2)) };
    assert_eq!(asked.routes, [
        Route::program(Sink::Syphon("x".into()), &"LED".into()),
        Route::program(Sink::Window(window), &"LED".into()).with_open(Open(false)),
        Route::multiview(Sink::DeckLink("0:1080p50:fill".into())).with_name(OutputName::new("Desk")),
    ]);
    assert_eq!((asked.frame_rate, asked.mes, asked.revision), (Some(FrameRate::per_second(25)), None, None));
    assert_eq!(routing(json!({"do": "adjust", "routes": []})), Ok(RouteRequest::Adjust { routes: vec![] }));
    assert_eq!(routing(json!({"do": "check", "routes": []})), Ok(RouteRequest::Check(NewRouting::default())));
    assert!(routing(json!({"routes": []})).is_err(), "it says what to do");
    assert!(routing(json!({"do": "apply", "routes": [], "frameRate": "x"})).is_err());
    assert!(routing(json!({"do": "apply", "routes": [], "frameRate": 0})).is_err());
}
