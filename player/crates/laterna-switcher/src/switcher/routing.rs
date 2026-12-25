//! A new routing applied to the running show and saved (`ConfigStore`), or found to need a new start
//! (`check`). Applying waits for every presenting thread, so it runs on a thread of its own, never on the
//! switcher's.

use std::sync::Arc;

use laterna_core::api::command::{RouteAnswer, RouteRequest};
use laterna_core::ports::ConfigStore;
use laterna_show_types::ids::MeName;
use laterna_core::show::routing::me_edit::{self, FRAME_RATES};
use laterna_core::show::routing::restart::Drastic;
use laterna_core::show::routing::route::{self, Route};
use laterna_core::show::routing::surface::{self, Surface};
use parking_lot::Mutex;

use crate::clock::FrameRate;
use crate::outputs::{self, Presenter};
use super::setup::{Setup, Wizard};

/// What applying a routing works with.
pub struct Routing {
    /// the threads that present: the MEs in the show's order, then the multiview's
    pub presenters: Vec<Presenter>,
    /// the routing in effect (as last asked for); shared with the `Routing` an ME's new start makes, so an apply still running
    /// with this one is not overtaken
    pub routes: Arc<Mutex<Vec<Route>>>,
    /// the surfaces its routes are on
    pub surfaces: Arc<Mutex<Vec<Surface>>>,
    /// held while a routing is applied: one after the other (shared as `routes`)
    pub applying: Arc<Mutex<()>>,
    /// where it is saved, if anywhere
    pub config: Option<Arc<dyn ConfigStore>>,
    /// the DeckLink wizard (None: built without DeckLink) and its run
    pub wizard: Option<Wizard>,
    pub setup: Setup,
}

impl Routing {
    /// The names of the MEs, in the show's order.
    pub fn mes(&self) -> Vec<MeName> {
        self.presenters.iter().filter_map(|presenter| presenter.me.clone()).collect()
    }
}

/// Checks a routing request against the show as it is: its MEs (the asked for, if it has some), its routes `now`, its frame rate, how many `displays` are
/// connected. What of it needs a new start of the show, if anything does.
pub fn check(request: &RouteRequest, mes: &[MeName], now: &[Route], rate: FrameRate, displays: usize) -> Result<Option<Drastic>, String> {
    if request.frame_rate.is_some_and(|rate| !FRAME_RATES.contains(&rate.fps())) {
        return Err("the show's frame rate is 1 to 240".into());
    }
    request.mes.as_deref().map_or(Ok(()), me_edit::check)?;
    let asked = request.mes.as_ref().map(|mes| mes.iter().map(|me| me.name.clone()).collect::<Vec<_>>());
    let mes = asked.as_deref().unwrap_or(mes);
    route::check(&request.routes, mes)?;
    surface::check(request.surfaces.as_deref().unwrap_or_default(), &request.routes, mes)?;
    let fills = |route: &Route| route.sink.window().filter(|_| route.open).and_then(|window| window.fills());
    for route in &request.routes {
        let Some(display) = fills(route).filter(|display| display.0 >= displays) else { continue };
        // (one that is there already may stay)
        if !now.iter().any(|now| now.sink.is(&route.sink) && fills(now) == Some(display)) {
            return Err(format!("{}: display {} is not connected", route::describe(route), display.0 + 1));
        }
    }
    // (a renamed ME still sends to the same cards)
    let back: Vec<(MeName, MeName)> = request.mes.iter().flatten().filter_map(|me| me.was.clone().map(|was| (me.name.clone(), was))).collect();
    let then = on_new_names(&request.routes, &back);
    Ok(Drastic::first(now, rate, &then, request.frame_rate).or(asked.map(|_| Drastic::Mes)))
}

/// `request` with the surfaces it is for (`now`: those in effect, where it names none), its routes as they have them.
pub fn resolved(mut request: RouteRequest, now: &[Surface]) -> RouteRequest {
    let surfaces = request.surfaces.take().unwrap_or_else(|| now.to_vec());
    RouteRequest { routes: surface::normalized(request.routes, &surfaces), surfaces: Some(surfaces), ..request }
}

/// The routes `now` with the trims and sections of `asked`.
pub fn adjusted(now: &[Route], asked: &[Route]) -> Vec<Route> {
    let adjust = |route: &Route| match asked.iter().find(|asked| asked.sink.is(&route.sink)) {
        // (only an output on a surface has a section)
        Some(asked) => Route { trim: asked.trim, section: asked.section.filter(|_| route.surface.is_some()), ..route.clone() },
        None => route.clone(),
    };
    now.iter().map(adjust).collect()
}

/// `routes` with the MEs' new names (old, new).
pub fn on_new_names(routes: &[Route], renamed: &[(MeName, MeName)]) -> Vec<Route> {
    let follow = |route: &Route| match renamed.iter().find(|(old, _)| route.shows_me(&old)) {
        Some((_, new)) => route.clone().with_me(new),
        None => route.clone(),
    };
    routes.iter().map(follow).collect()
}

/// These routes from now on, on the surfaces there are, applied to the running show and saved.
pub fn put_routes(routing: &Routing, routes: Vec<Route>) -> RouteAnswer {
    let surfaces = routing.surfaces.lock().clone();
    let routes = surface::normalized(routes, &surfaces);
    if let Err(e) = route::check(&routes, &routing.mes()).and_then(|_| surface::check(&surfaces, &routes, &routing.mes())) {
        return RouteAnswer { error: Some(e), ..Default::default() };
    }
    *routing.routes.lock() = routes;
    apply(routing)
}

/// Applies `Routing::routes` as they are now (asked for faster than they are applied: the newest) and saves them. With an
/// error the outputs that opened run.
pub fn apply(routing: &Routing) -> RouteAnswer {
    let _one_at_a_time = routing.applying.lock();
    let (routes, surfaces) = (routing.routes.lock().clone(), routing.surfaces.lock().clone());
    let applied = outputs::apply_routes(&routing.presenters, &routes);
    let saved = routing.config.as_ref().map_or(Ok(false), |config| config.save_routes(&routes, &surfaces).map(|_| true));
    match (applied, saved) {
        (Ok(()), Ok(saved)) => RouteAnswer { saved, ..Default::default() },
        (Err(e), _) | (_, Err(e)) => RouteAnswer { error: Some(e), partly: true, ..Default::default() },
    }
}

#[cfg(test)]
pub mod tests {
    use std::sync::mpsc::Sender;

    use laterna_core::show::routing::me_edit::{MeEdit, PictureSide};
    use laterna_core::show::config::ShowConfig;
    use laterna_core::show::routing::display::DisplayId;
    use laterna_core::show::routing::output_window::{OutputWindow, WindowId};
    use laterna_core::show::routing::route::Sink;
    use laterna_core::show::routing::section::Section;
    use laterna_core::show::routing::surface::SurfaceId;
    use laterna_core::show::settings::FullScreen;
    use laterna_core::testing::MemoryConfig;

    use crate::outputs::OutputsCmd;
    use super::*;

    /// The routing of one ME whose outputs are reached through `tx`.
    pub fn routing_with(me: &str, tx: Sender<OutputsCmd>) -> Routing {
        let presenters = vec![Presenter { me: Some(me.into()), commands: tx }];
        Routing { presenters, routes: Default::default(), surfaces: Default::default(), applying: Default::default(), config: None, wizard: None, setup: Default::default() }
    }

    fn full_screen(id: u32, display: usize) -> Route {
        let window = OutputWindow { display: Some(DisplayId(display)), full_screen: FullScreen(true), ..OutputWindow::new(WindowId(id)) };
        Route::program(Sink::Window(window), &"A".into())
    }

    #[test]
    fn what_a_routing_takes() {
        let ask = |routes: Vec<Route>, frame_rate: Option<u32>| RouteRequest { routes, frame_rate: frame_rate.map(FrameRate::per_second), ..Default::default() };
        let now = [full_screen(1, 3)];
        let check = |request: RouteRequest| check(&request, &["A".into()], &now, FrameRate::per_second(50), 2);
        assert_eq!(check(ask(now.to_vec(), Some(50))), Ok(None), "its display is gone, but it was there");
        assert_eq!(check(ask(vec![now[0].clone(), full_screen(2, 1)], None)), Ok(None));
        assert_eq!(check(ask(vec![full_screen(1, 1)], None)), Ok(Some(Drastic::Display)));
        assert_eq!(check(ask(vec![], Some(25))), Ok(Some(Drastic::FrameRate)));
        assert_eq!(check(ask(vec![full_screen(2, 2)], None)).unwrap_err(), "A window 2: display 3 is not connected");
        assert!(check(ask(vec![], Some(500))).unwrap_err().contains("1 to 240"));
        assert!(check(ask(vec![Route::program(Sink::Syphon("x".into()), &"NOPE".into())], None)).unwrap_err().contains("NOPE"));
    }

    #[test]
    fn routes_are_checked_with_the_mes_asked_for() {
        let on = |me: &str| vec![Route::program(Sink::Syphon("x".into()), &me.into())];
        let wall = MeEdit { was: Some("A".into()), name: "WALL".into(), width: PictureSide::new(1024), height: PictureSide::new(256), dsks: None, frame_rate: None };
        let check = |routes, frame_rate| check(&RouteRequest { routes, frame_rate, mes: Some(vec![wall.clone()]), ..Default::default() }, &["A".into()], &on("A"), FrameRate::per_second(50), 1);
        assert_eq!(check(on("WALL"), None), Ok(Some(Drastic::Mes)));
        assert_eq!(check(on("WALL"), Some(FrameRate::per_second(25))), Ok(Some(Drastic::FrameRate)), "more than the MEs");
        assert!(check(on("A"), None).unwrap_err().contains('A'));
        let card = |me: &str| vec![Route::program(Sink::DeckLink("0:1080p50:fill".into()), &me.into())];
        let renamed = super::check(&RouteRequest { routes: card("WALL"), mes: Some(vec![wall.clone()]), ..Default::default() }, &["A".into()], &card("A"), FrameRate::per_second(50), 1);
        assert_eq!(renamed, Ok(Some(Drastic::Mes)), "its card stays with the renamed ME: only it starts again");
        assert_eq!(on_new_names(&on("A"), &[("A".into(), "WALL".into())]), on("WALL"));
    }

    /// A request's routes follow its surfaces, or those there are where it names none; a surface that is not there is refused.
    #[test]
    fn routes_follow_the_surfaces_asked_for() {
        use laterna_core::show::routing::route::{Feed, Shown};
        use laterna_core::show::routing::surface::Surface;
        let surface = |feed| Surface { id: SurfaceId(1), name: "Wall".into(), me: "A".into(), feed };
        let on = Route { surface: Some(SurfaceId(1)), section: Some(Section::whole((64, 18))), ..full_screen(1, 0) };
        let plain = Route { section: Some(Section::whole((64, 18))), ..full_screen(2, 1) };
        let asked = |surfaces| RouteRequest { routes: vec![on.clone(), plain.clone()], surfaces, ..Default::default() };
        let clean = resolved(asked(Some(vec![surface(Feed::Clean)])), &[]);
        assert_eq!((&clean.routes[0].shows, clean.routes[1].section), (&Shown::Me { me: "A".into(), feed: Feed::Clean, ftb: true }, None));
        assert_eq!(resolved(asked(None), &[surface(Feed::Dsks)]).routes[0].shows, Shown::Me { me: "A".into(), feed: Feed::Dsks, ftb: true });
        let check = |request: RouteRequest| check(&request, &["A".into()], &[], FrameRate::per_second(50), 2);
        assert!(check(resolved(asked(None), &[])).unwrap_err().contains("no surface 1"));
        assert_eq!(check(clean), Ok(None), "another feed for a surface is live");
    }

    #[test]
    fn what_is_dragged_changes_nothing_else() {
        let now = [full_screen(1, 0), Route { surface: Some(SurfaceId(1)), ..full_screen(2, 1) }];
        let section = Some(Section::whole((640, 360)));
        let asked = [Route { trim: 0.5, section, ..full_screen(2, 0) }];
        assert_eq!(adjusted(&now, &asked), [now[0].clone(), Route { trim: 0.5, section, ..now[1].clone() }]);
    }

    #[test]
    fn routing_is_applied_and_saved() {
        let (tx, rx) = std::sync::mpsc::channel();
        // the ME: takes every routing
        std::thread::spawn(move || {
            for command in rx {
                if let OutputsCmd::Route(_, _, ack) = command {
                    let _ = ack.send(Ok(()));
                }
            }
        });
        let mut routing = routing_with("A", tx);
        let config = Arc::new(MemoryConfig::new(ShowConfig { mes: vec![], groups: vec![], frame_rate: None, reference: None, multiview: vec![], surfaces: vec![], keep_display_mode: false }));
        routing.config = Some(config.clone());
        let routes = vec![Route::program(Sink::Syphon("x".into()), &"A".into()), Route::floating_multiview(WindowId(1))];
        assert_eq!(put_routes(&routing, routes.clone()), RouteAnswer { saved: true, ..Default::default() });
        assert_eq!((routing.routes.lock().clone(), config.saved().routes), (routes.clone(), Some(routes.clone())));
        // a routing for an ME that does not exist: refused before anything is applied
        let answer = put_routes(&routing, vec![Route::program(Sink::Syphon("x".into()), &"NOPE".into())]);
        assert!(!answer.partly && answer.error.unwrap().contains("NOPE"));
        assert_eq!(*routing.routes.lock(), routes);
    }
}
