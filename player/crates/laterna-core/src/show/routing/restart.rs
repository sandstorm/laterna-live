//! What a new routing takes: most changes are made while the show runs, a few start it again (`Drastic`), and other settings of
//! one ME only that ME (`Restart`). This is decided here alone: the Web UI asks (`RouteRequest::Check`), or is refused and keeps
//! the change until the operator applies it.

use laterna_algo_frametime::FrameRate;
use serde::{Deserialize, Serialize};

use crate::show::routing::decklink_spec::DeckLinkSpec;
use crate::show::routing::me_edit::MeEdit;
use laterna_show_types::ids::{MeId, MeName};
use crate::show::routing::route::{Route, Sink};

/// A change the show starts again for: everything is closed in order and opened anew.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drastic {
    /// another frame rate of the show
    FrameRate,
    /// a DeckLink connector used, no longer used, in another mode, or sent to by another ME or the multiview: the cards of a
    /// thread open together, so a move would close the others of both threads too and stop both while they open
    DeckLink,
    /// a full screen window on another display
    Display,
    /// other MEs, or other settings of one
    Mes,
}

impl Drastic {
    /// In words, for a message.
    pub fn name(self) -> &'static str {
        match self {
            Drastic::FrameRate => "the show's frame rate",
            Drastic::DeckLink => "a DeckLink output",
            Drastic::Display => "the display of a full screen window",
            Drastic::Mes => "the MEs",
        }
    }

    /// The first drastic change from the outputs `now` at the show's rate `rate` to `then` at `then_rate` (None: the
    /// rate stays). `then` names the MEs as they are called now. None: all of it can be done while the show runs.
    pub fn first(now: &[Route], rate: FrameRate, then: &[Route], then_rate: Option<FrameRate>) -> Option<Drastic> {
        if then_rate.is_some_and(|then_rate| then_rate != rate) {
            return Some(Drastic::FrameRate);
        }
        if connectors(now) != connectors(then) {
            return Some(Drastic::DeckLink);
        }
        then.iter().any(|route| moves_full_screen(now, route)).then_some(Drastic::Display)
    }
}

/// What starts again for a routing. As JSON: `"show"`, `{"me": 0}`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Restart {
    Show,
    /// only this ME, in place, while the others go on
    Me(MeId),
}

impl Restart {
    /// What starts again for `drastic`, as the MEs go from `now` to `asked` (None: they stay).
    pub fn of(drastic: Drastic, now: &[MeEdit], asked: Option<&[MeEdit]>) -> Restart {
        let alone = asked.filter(|_| drastic == Drastic::Mes).and_then(|asked| one_changed(now, asked));
        alone.map_or(Restart::Show, |me| Restart::Me(MeId(me)))
    }
}

/// The one ME (its place) whose settings `asked` changes from `now`, if no other differs and none comes or goes: it starts again
/// in place while the others go on.
fn one_changed(now: &[MeEdit], asked: &[MeEdit]) -> Option<usize> {
    let same_mes = now.iter().map(|me| &me.was).eq(asked.iter().map(|me| &me.was));
    let mut changed = (0..now.len()).filter(|&i| now.get(i) != asked.get(i));
    let first = changed.next().filter(|_| same_mes);
    first.filter(|_| changed.next().is_none())
}

/// The DeckLink connectors in use, how, and the ME that sends to each (None: the multiview).
fn connectors(routes: &[Route]) -> Vec<(&DeckLinkSpec, Option<&MeName>)> {
    let in_use = routes.iter().filter(|route| route.open.0);
    let mut specs: Vec<_> = in_use.filter_map(|route| if let Sink::DeckLink(spec) = &route.sink { Some((spec, route.me())) } else { None }).collect();
    specs.sort_unstable();
    specs
}

/// `route` is an open full screen window that is full screen on another display in `now`.
fn moves_full_screen(now: &[Route], route: &Route) -> bool {
    let fills = |route: &Route| route.sink.window().filter(|_| route.open.0).and_then(|window| window.fills());
    let before = now.iter().find(|before| before.sink.is(&route.sink)).and_then(fills);
    before.zip(fills(route)).is_some_and(|(before, after)| before != after)
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_show_mixing::Brightness;

    use crate::show::routing::display::DisplayId;
    use crate::show::routing::me_edit::{DskCount, PictureSide};
    use crate::show::routing::output_window::{OutputWindow, WindowId};
    use crate::show::routing::route::{Feed, OutputName, Shown};
    use crate::show::routing::section::Section;
    use crate::show::settings::{FadesWithFtb, FullScreen, KeepAfloat, Open};

    fn window(id: u32, display: usize, full_screen: bool) -> Route {
        let window = OutputWindow { display: Some(DisplayId(display)), full_screen: FullScreen(full_screen), ..OutputWindow::new(WindowId(id)) };
        Route::program(Sink::Window(window), &"LED".into())
    }

    fn card(spec: &str) -> Route {
        Route::program(Sink::DeckLink(spec.into()), &"LED".into())
    }

    fn first(now: &[Route], then: &[Route]) -> Option<Drastic> {
        Drastic::first(now, FrameRate::per_second(50), then, None)
    }

    #[test]
    fn what_starts_the_show_again() {
        let now = [card("0:1080p50:fill"), window(1, 1, true)];
        let rate = |fps| Drastic::first(&now, FrameRate::per_second(50), &now, Some(FrameRate::per_second(fps)));
        assert_eq!([rate(50), rate(25)], [None, Some(Drastic::FrameRate)]);
        assert_eq!(first(&now, &[card("0:1080p25:fill"), window(1, 1, true)]), Some(Drastic::DeckLink), "another mode");
        assert_eq!(first(&now, &now[1..]), Some(Drastic::DeckLink), "no longer used");
        assert_eq!(first(&now, &[now[0].clone().with_open(Open(false)), now[1].clone()]), Some(Drastic::DeckLink), "switched off");
        assert_eq!(first(&now, &[now[0].clone(), now[1].clone(), Route::multiview(Sink::DeckLink("1:1080p50:fill".into()))]), Some(Drastic::DeckLink), "one more");
        assert_eq!(first(&now, &[Route::program(now[0].sink.clone(), &"STAGE".into()), now[1].clone()]), Some(Drastic::DeckLink), "to another ME");
        assert_eq!(first(&now, &[Route::multiview(now[0].sink.clone()), now[1].clone()]), Some(Drastic::DeckLink), "to the multiview");
        assert_eq!(first(&now, &[now[0].clone(), window(1, 2, true)]), Some(Drastic::Display));
    }

    #[test]
    fn the_cases_of_restart_cases_json() {
        let all: serde_json::Value = serde_json::from_str(include_str!("restart-cases.json")).unwrap();
        let routes = |value: &serde_json::Value| -> Vec<Route> { serde_json::from_value(value.clone()).unwrap() };
        let now = routes(&all["now"]);
        for case in all["cases"].as_array().unwrap() {
            let drastic = first(&now, &routes(&case["then"])).is_some();
            assert_eq!(drastic, case["drastic"].as_bool().unwrap(), "{}", case["name"]);
        }
    }

    #[test]
    fn only_other_settings_of_one_me_restart_it_alone() {
        let me = |name: &str, dsks: usize| MeEdit { was: Some(name.into()), name: name.into(), width: None, height: None, dsks: DskCount::new(dsks), frame_rate: None };
        let (now, asked) = ([me("STAGE", 2), me("LED", 0)], [me("STAGE", 2), me("LED", 1)]);
        assert_eq!(Restart::of(Drastic::Mes, &now, Some(&asked)), Restart::Me(MeId(1)));
        assert_eq!(Restart::of(Drastic::DeckLink, &now, Some(&asked)), Restart::Show, "a card too");
        assert_eq!(Restart::of(Drastic::FrameRate, &now, None), Restart::Show);
        let json = |restart: Restart| serde_json::to_value(restart).unwrap();
        assert_eq!([json(Restart::Show), json(Restart::Me(MeId(1)))], [serde_json::json!("show"), serde_json::json!({ "me": 1 })]);
    }

    #[test]
    fn one_me_starts_again_alone() {
        let me = |was: Option<&str>, name: &str, width: i32| MeEdit { was: was.map(|was| was.into()), name: name.into(), width: PictureSide::new(width), height: PictureSide::new(256), dsks: None, frame_rate: None };
        let now = [me(Some("STAGE"), "STAGE", 1920), me(Some("LED"), "LED", 768)];
        assert_eq!(one_changed(&now, &now), None);
        assert_eq!(one_changed(&now, &[now[0].clone(), me(Some("LED"), "WALL", 1024)]), Some(1));
        assert_eq!(one_changed(&now, &[me(Some("STAGE"), "MAIN", 1920), me(Some("LED"), "WALL", 768)]), None, "both");
        assert_eq!(one_changed(&now, &now[..1]), None, "one goes");
        assert_eq!(one_changed(&now, &[now[0].clone(), me(None, "WALL", 768)]), None, "another in its place");
    }

    #[test]
    fn what_changes_while_the_show_runs() {
        let now = [card("0:1080p50:fill"), window(1, 1, true)];
        assert_eq!(first(&now, &[now[1].clone(), now[0].clone()]), None, "the same");
        let shows = Shown::Me { me: "LED".into(), feed: Feed::Clean, ftb: FadesWithFtb(false) };
        let card = Route { shows, trim: Brightness::new(0.5), section: Some(Section::whole((640, 360))), ..now[0].clone().with_name(OutputName::new("Beamer")) };
        assert_eq!(first(&now, &[card, now[1].clone()]), None, "name, brightness, feed, FTB, section");
        assert_eq!(first(&now, &now[..1]), None, "a window closed");
        assert_eq!(first(&now[..1], &now), None, "a window opened");
        assert_eq!(first(&now, &[now[0].clone(), window(1, 2, false)]), None, "windowed, somewhere else");
        assert_eq!(first(&[window(1, 0, false)], &[window(1, 2, true)]), None, "full screen");
        assert_eq!(first(&[window(1, 0, true).with_open(Open(false))], &[window(1, 2, true)]), None, "it was closed");
        let afloat = OutputWindow { keep_afloat: KeepAfloat(true), ..OutputWindow::new(WindowId(2)) };
        assert_eq!(first(&[Route::multiview(Sink::Window(OutputWindow::new(WindowId(2))))], &[Route::multiview(Sink::Window(afloat))]), None);
        assert_eq!(first(&[], &[Route { sink: Sink::DeckLink("0".into()), ..now[0].clone() }.with_open(Open(false))]), None, "a connector set up, not used yet");
    }
}
