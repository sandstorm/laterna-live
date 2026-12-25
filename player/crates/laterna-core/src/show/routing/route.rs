//! Routing: which output shows what. Every ME makes feeds from its program (`Feed`: all of it, without its DSKs,
//! the DSKs alone), each with or without FTB. An output (`Sink`: a DeckLink connector or pair, a Syphon server, a window)
//! shows one thing (`Shown`): a feed of an ME, as an ATEM's aux outputs do, or the multiview. `Route` is both together.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use laterna_show_mixing::Brightness;
use laterna_show_types::ids::{DskId, MeName};
use crate::show::routing::display::DisplayId;
use crate::show::routing::output_window::{OutputWindow, WindowId};
use crate::show::routing::decklink_spec::{DeckLinkDevice, DeckLinkSpec};
use crate::show::routing::section::Section;
use crate::show::routing::surface::SurfaceId;
use crate::show::settings::{FadesWithFtb, KeepAfloat, Open};

/// What an ME sends out. As JSON: "program", "clean", "dsk1".., "dsks".
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "String"))]
pub enum Feed {
    /// everything: the PGM/PVW mix and the DSKs over it
    #[default]
    Program,
    /// the mix without the DSKs
    Clean,
    /// one DSK alone, on transparent
    Dsk(DskId),
    /// all DSKs, on transparent
    Dsks,
}

impl Feed {
    pub fn parse(s: &str) -> Result<Feed, String> {
        match s {
            "program" => Ok(Feed::Program),
            "clean" => Ok(Feed::Clean),
            "dsks" => Ok(Feed::Dsks),
            dsk if dsk.starts_with("dsk") => match dsk[3..].parse::<usize>() {
                Ok(n) if (1..=laterna_show_types::ids::MAX_DSKS).contains(&n) => Ok(Feed::Dsk(DskId(n as u8 - 1))),
                _ => Err(format!("feed {}: dsk1..dsk{}", s, laterna_show_types::ids::MAX_DSKS)),
            },
            _ => Err(format!("feed {}: program, clean, dsk1, dsk2, … or dsks", s)),
        }
    }
    pub fn name(self) -> String {
        match self {
            Feed::Program => "program".into(),
            Feed::Clean => "clean".into(),
            Feed::Dsk(dsk) => dsk.name(),
            Feed::Dsks => "dsks".into(),
        }
    }
}

impl TryFrom<String> for Feed {
    type Error = String;

    fn try_from(s: String) -> Result<Feed, String> {
        Feed::parse(&s)
    }
}

impl From<Feed> for String {
    fn from(feed: Feed) -> String {
        feed.name()
    }
}

/// Where an output goes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Sink {
    DeckLink(DeckLinkSpec),
    Syphon(SyphonName),
    /// a window on a display of this computer (HDMI)
    Window(OutputWindow),
}

impl Sink {
    /// The same output, perhaps set up otherwise: a window is the same wherever it is.
    pub fn is(&self, other: &Sink) -> bool {
        match (self, other) {
            (Sink::Window(a), Sink::Window(b)) => a.id == b.id,
            _ => self == other,
        }
    }

    pub fn window(&self) -> Option<&OutputWindow> {
        match self {
            Sink::Window(window) => Some(window),
            _ => None,
        }
    }
}

/// The name of a Syphon server, as other programs see it.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SyphonName(pub String);

impl From<&str> for SyphonName {
    fn from(name: &str) -> SyphonName {
        SyphonName(name.to_string())
    }
}

/// What an output shows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Shown {
    /// a feed of an ME; `ftb`: fades with the ME's FTB
    Me { me: MeName, feed: Feed, ftb: FadesWithFtb },
    /// every ME's preview and program, for the operator
    Multiview,
}

/// What the operator calls an output: never empty, without spaces around it, at most `OutputName::LONGEST` characters.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OutputName(String);

impl OutputName {
    /// as many as a line of the test image holds
    pub const LONGEST: usize = 60;

    /// `text` as a name, cut where it is too long. None: nothing is left of it.
    pub fn new(text: &str) -> Option<OutputName> {
        let cut: String = text.trim().chars().take(OutputName::LONGEST).collect();
        Some(OutputName(cut.trim_end().to_string())).filter(|name| !name.0.is_empty())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An output: what it shows, and where. As JSON: `RouteJson`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(try_from = "RouteJson", into = "RouteJson")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "RouteJson"))]
pub struct Route {
    pub sink: Sink,
    pub name: Option<OutputName>,
    pub shows: Shown,
    /// the output's brightness (times the ME's): evens out an LED wall against a monitor (1 for the multiview)
    pub trim: Brightness,
    /// the part of the ME's picture it shows (None: all of it, as for the multiview); only on a surface
    pub section: Option<Section>,
    /// the surface it is on (None: directly on its feed); its ME and feed are the surface's (`surface::normalized`)
    pub surface: Option<SurfaceId>,
    pub open: Open,
}

impl Route {
    /// The program feed of `me` with FTB, on.
    pub fn program(sink: Sink, me: &MeName) -> Route {
        Route { sink, name: None, shows: Shown::Me { me: me.clone(), feed: Feed::Program, ftb: FadesWithFtb(true) }, trim: Brightness::FULL, section: None, surface: None, open: Open(true) }
    }

    /// The multiview, on.
    pub fn multiview(sink: Sink) -> Route {
        Route { sink, name: None, shows: Shown::Multiview, trim: Brightness::FULL, section: None, surface: None, open: Open(true) }
    }

    /// The multiview as a show has it that says nothing about it: in a window kept afloat.
    pub fn floating_multiview(id: WindowId) -> Route {
        Route::multiview(Sink::Window(OutputWindow { keep_afloat: KeepAfloat(true), ..OutputWindow::new(id) }))
    }

    pub fn with_name(self, name: Option<OutputName>) -> Route {
        Route { name, ..self }
    }

    pub fn with_open(self, open: Open) -> Route {
        Route { open, ..self }
    }

    /// The ME it shows. None: the multiview.
    pub fn me(&self) -> Option<&MeName> {
        match &self.shows {
            Shown::Me { me, .. } => Some(me),
            Shown::Multiview => None,
        }
    }

    pub fn shows_me(&self, name: &MeName) -> bool {
        self.me().is_some_and(|me| me == name)
    }

    /// The same output, of an ME that is now called `name`.
    pub fn with_me(mut self, name: &MeName) -> Route {
        if let Shown::Me { me, .. } = &mut self.shows {
            me.clone_from(name);
        }
        self
    }

    /// The DeckLink device of the route, for clash checks.
    pub fn decklink_device(&self) -> Option<&DeckLinkDevice> {
        match &self.sink {
            Sink::DeckLink(spec) => Some(&spec.device),
            _ => None,
        }
    }
}

/// The window keys and commands of ME `me` act on: its first one.
pub fn first_window<'a>(routes: &'a [Route], me: &MeName) -> Option<(&'a Route, &'a OutputWindow)> {
    routes.iter().filter(|route| route.shows_me(me)).find_map(|route| Some((route, route.sink.window()?)))
}

/// A number no window of `routes` has.
pub fn free_window(routes: &[Route]) -> WindowId {
    let taken: Vec<WindowId> = routes.iter().filter_map(|route| Some(route.sink.window()?.id)).collect();
    WindowId::free(&taken)
}

/// An output as show.json and the pages have it: `{"decklink": "0:1080p50:fill", "me": "VIDEO", "feed": "clean",
/// "ftb": true}`. The sink, one of: `"decklink"` (a `--decklink` spec: device, mode, fill | key | fillkey | internal),
/// `"syphon": name` or `"window": {"id": 1, "display": 1, "fullScreen": true, "keepAfloat": false}`. `feed`: program
/// (default), clean, dsk1, dsk2, dsks; `ftb`: fades with FTB (default true); `trim`: its own brightness 0..1 (default
/// 1, after the ME's; written only below 1); `section`: the part of the ME's picture it shows (default all of it); `surface`: the
/// number of the surface it is on (`surface::Surface`; default none); `open` (default true, written only when off); `name`: what the operator
/// calls it (default: none). "me" may be left out where there is only one ME (`route`).
///
/// An output with `"multiview": true` shows the multiview: no "me", feed, ftb, trim and section.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
pub struct RouteJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(as = "Option<String>"))]
    pub decklink: Option<DeckLinkSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub syphon: Option<SyphonName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<OutputWindow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multiview: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// empty: left out, or the multiview
    #[serde(default)]
    pub me: MeName,
    #[serde(default)]
    pub feed: Feed,
    pub ftb: Option<FadesWithFtb>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trim: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<Section>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface: Option<SurfaceId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<Open>,
}

impl RouteJson {
    /// The route; without "me" the ME `only_me` (the show's only one), else an error.
    pub fn route(self, only_me: Option<&MeName>) -> Result<Route, String> {
        let described = || serde_json::to_string(&self).unwrap_or_default();
        let name = self.name.as_deref().and_then(OutputName::new);
        let sink = match (&self.decklink, &self.syphon, self.window) {
            (Some(spec), None, None) => Sink::DeckLink(spec.clone()),
            (None, Some(name), None) => Sink::Syphon(name.clone()),
            (None, None, Some(window)) => Sink::Window(window),
            _ => return Err(format!("output {}: needs one of \"decklink\", \"syphon\" or \"window\"", described())),
        };
        let open = self.open.unwrap_or(Open(true));
        if self.multiview == Some(true) {
            return Ok(Route::multiview(sink).with_name(name).with_open(open));
        }
        let me = match (&self.me, only_me) {
            (me, _) if !me.is_empty() => me.clone(),
            (_, Some(only)) => only.clone(),
            _ => return Err(format!("output {}: which \"me\"?", described())),
        };
        let trim = Brightness::new(self.trim.unwrap_or(1.0) as f32);
        Ok(Route { sink, name, shows: Shown::Me { me, feed: self.feed, ftb: self.ftb.unwrap_or(FadesWithFtb(true)) }, trim, section: self.section, surface: self.surface, open })
    }
}

impl TryFrom<RouteJson> for Route {
    type Error = String;

    fn try_from(json: RouteJson) -> Result<Route, String> {
        json.route(None)
    }
}

/// Only below 1, in the digits it was set in (0.7, not 0.699999988).
fn trim_json(trim: Brightness) -> Option<f64> {
    (trim < Brightness::FULL).then(|| (f64::from(trim.get()) * 1e6).round() / 1e6)
}

impl From<Route> for RouteJson {
    fn from(route: Route) -> RouteJson {
        let mut json = RouteJson { name: route.name.map(|name| name.0), open: (!route.open.0).then_some(route.open), ..Default::default() };
        match route.sink {
            Sink::DeckLink(spec) => json.decklink = Some(spec),
            Sink::Syphon(name) => json.syphon = Some(name),
            Sink::Window(window) => json.window = Some(window),
        }
        match route.shows {
            Shown::Me { me, feed, ftb } => {
                (json.me, json.feed, json.ftb) = (me, feed, Some(ftb));
                (json.trim, json.section, json.surface) = (trim_json(route.trim), route.section, route.surface);
            }
            Shown::Multiview => (json.multiview, json.ftb) = (Some(true), Some(FadesWithFtb(true))),
        }
        json
    }
}

/// The routes of the command line's output flags for a folder without show.json (`decklink`: specs separated by
/// commas or lines, `syphon`: a name, or empty / "true" for "Laterna"): program feeds with FTB.
pub fn from_flags(me: &MeName, flags: &HashMap<String, String>) -> Vec<Route> {
    let decklink_specs = flags.get("decklink").into_iter().flat_map(|list| list.split(['\n', ','])).map(str::trim).filter(|spec| !spec.is_empty());
    let mut routes: Vec<Route> = decklink_specs.map(|spec| Route::program(Sink::DeckLink(spec.into()), me)).collect();
    if let Some(name) = flags.get("syphon") {
        let name = if name.is_empty() || name == "true" { "Laterna".to_string() } else { name.clone() };
        routes.push(Route::program(Sink::Syphon(SyphonName(name)), me));
    }
    routes
}

/// Checks a routing against the MEs: every ME exists; no DeckLink device, Syphon name or window is used twice; no two
/// open full screen windows on one display.
pub fn check(routes: &[Route], mes: &[MeName]) -> Result<(), String> {
    let mut taken = HashSet::new();
    let mut filled: HashMap<DisplayId, &Route> = HashMap::new();
    for route in routes {
        if let Some(me) = route.me().filter(|me| !mes.contains(me)) {
            return Err(format!("output {}: there is no ME \"{}\" (there are: {})", describe(route), me, mes.iter().map(MeName::as_str).collect::<Vec<_>>().join(", ")));
        }
        let device = match &route.sink {
            Sink::DeckLink(spec) => format!("decklink {}", spec.device.0),
            Sink::Syphon(name) => format!("syphon {}", name.0),
            Sink::Window(window) => format!("window {}", window.id.0),
        };
        if !taken.insert(device.clone()) {
            return Err(format!("{} is routed twice", device));
        }
        if let Some(display) = route.sink.window().filter(|_| route.open.0).and_then(OutputWindow::fills) {
            if let Some(other) = filled.insert(display, route) {
                return Err(format!("display {} already shows {} full screen", display.0 + 1, describe(other)));
            }
        }
    }
    Ok(())
}

/// The output in words, for messages: "DeckLink 0:1080p50:fill", "LED window 2"; with its name: "Beamer (DeckLink
/// 0:1080p50:fill)".
pub fn describe(route: &Route) -> String {
    let device = match (&route.sink, &route.shows) {
        (Sink::DeckLink(spec), _) => format!("DeckLink {}", spec),
        (Sink::Syphon(name), _) => format!("Syphon \"{}\"", name.0),
        (Sink::Window(window), Shown::Me { me, .. }) => format!("{} window {}", me, window.id.0),
        (Sink::Window(window), Shown::Multiview) => format!("multiview window {}", window.id.0),
    };
    match &route.name {
        Some(name) => format!("{} ({})", name.as_str(), device),
        None => device,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn route(v: Value) -> Route {
        serde_json::from_value(v).unwrap()
    }

    fn json_of(r: &Route) -> Value {
        serde_json::to_value(r).unwrap()
    }

    #[test]
    fn trim_is_written_only_when_set() {
        let r = route(json!({"syphon": "wall", "me": "LED", "trim": 0.7}));
        assert_eq!(r.trim, Brightness::new(0.7));
        assert_eq!(json_of(&r)["trim"], json!(0.7));
        assert_eq!(route(json_of(&r)), r);
        let full = route(json!({"syphon": "wall", "me": "LED"}));
        assert_eq!(full.trim, Brightness::FULL);
        assert!(json_of(&full).get("trim").is_none() && json_of(&full).get("open").is_none());
        let off = Route { open: Open(false), ..full };
        assert_eq!(route(json_of(&off)), off);
        assert_eq!(route(json!({"syphon": "w", "me": "LED", "trim": 3})).trim, Brightness::FULL, "clamped");
    }

    #[test]
    fn a_section_of_the_picture() {
        let turned = json!({"syphon": "wall", "me": "LED", "feed": "program", "ftb": true, "section": {"x": 960.0, "y": 540.0, "width": 800.0, "height": 600.0, "angle": 12.5}, "surface": 2});
        assert_eq!(route(turned.clone()).surface, Some(SurfaceId(2)));
        assert_eq!(json_of(&route(turned.clone())), turned);
        assert!(json_of(&route(json!({"syphon": "wall", "me": "LED"}))).get("section").is_none());
    }

    /// A name is kept trimmed and at most 60 characters long; an empty one is none.
    #[test]
    fn outputs_have_names() {
        let named = |name: &str| route(json!({"decklink": "0:1080p50:fill", "me": "LED", "name": name}));
        assert_eq!(json_of(&named(" Beamer links ")), json!({"decklink": "0:1080p50:fill", "name": "Beamer links", "me": "LED", "feed": "program", "ftb": true}));
        assert_eq!(describe(&named("Beamer")), "Beamer (DeckLink 0:1080p50:fill)");
        assert_eq!(named(&"ü".repeat(80)).name.unwrap().as_str().chars().count(), 60);
        assert!(json_of(&named("  ")).get("name").is_none());
        assert_eq!(describe(&named("")), "DeckLink 0:1080p50:fill");
    }

    /// The multiview goes to any output, and to several at once; it has no ME.
    #[test]
    fn the_multiview_as_an_output() {
        let window = route(json!({"window": {"id": 1, "keepAfloat": true}, "multiview": true}));
        assert_eq!(window, Route::floating_multiview(WindowId(1)));
        assert_eq!(route(json_of(&window)), window);
        let off = window.clone().with_name(OutputName::new("Regie")).with_open(Open(false));
        assert_eq!(route(json_of(&off)), off);
        let card = route(json!({"decklink": "0:1080p50:fill", "multiview": true}));
        assert_eq!(card, Route::multiview(Sink::DeckLink("0:1080p50:fill".into())));
        let syphon = route(json!({"syphon": "x", "multiview": true, "me": "", "feed": "program", "ftb": true}));
        assert_eq!(check(&[window.clone(), card, syphon], &[]), Ok(()));
        assert_eq!(describe(&window), "multiview window 1");
    }

    #[test]
    fn several_windows_of_one_me() {
        let window = |id: u32, display: usize, full_screen: bool| route(json!({"window": {"id": id, "display": display, "fullScreen": full_screen}, "me": "LED"}));
        let mes = ["LED".into()];
        assert_eq!(check(&[window(1, 0, true), window(2, 1, true), window(3, 1, false)], &mes), Ok(()));
        assert!(check(&[window(1, 0, true), window(1, 1, true)], &mes).unwrap_err().contains("window 1 is routed twice"));
        let clash = check(&[window(1, 1, true), window(2, 1, true)], &mes).unwrap_err();
        assert_eq!(clash, "display 2 already shows LED window 1 full screen");
        assert_eq!(check(&[window(1, 1, true), window(2, 1, true).with_open(Open(false))], &mes), Ok(()), "a closed one is in nobody's way");
        // without a display: the main one, the first
        let main = route(json!({"window": {"id": 4, "fullScreen": true}, "multiview": true}));
        assert!(check(&[window(1, 0, true), main], &mes).is_err());
    }

    #[test]
    fn a_window_is_the_same_wherever_it_is() {
        let window = |id: u32, display: usize| Sink::Window(OutputWindow { display: Some(DisplayId(display)), ..OutputWindow::new(WindowId(id)) });
        assert!(window(1, 0).is(&window(1, 1)) && !window(1, 0).is(&window(2, 0)));
        let card = |spec: &str| Sink::DeckLink(spec.into());
        assert!(card("0:1080p50").is(&card("0:1080p50")) && !card("0:1080p50").is(&card("0:1080p25")));
        let routes = [Route::program(card("0"), &"LED".into()), Route::program(window(2, 0), &"VIDEO".into()), Route::program(window(1, 0), &"LED".into()), Route::program(window(3, 0), &"LED".into())];
        assert_eq!(first_window(&routes, &"LED".into()).map(|(_, window)| window.id), Some(WindowId(1)));
        assert_eq!(first_window(&routes, &"KEY".into()), None);
        assert_eq!(free_window(&routes), WindowId(4));
    }

    #[test]
    fn parse_and_write_routes() {
        let r = route(json!({"decklink": "1:1080p50:fillkey", "me": "VIDEO", "feed": "dsks", "ftb": false}));
        let shows = Shown::Me { me: "VIDEO".into(), feed: Feed::Dsks, ftb: FadesWithFtb(false) };
        assert_eq!(r, Route { sink: Sink::DeckLink("1:1080p50:fillkey".into()), name: None, shows, trim: Brightness::FULL, section: None, surface: None, open: Open(true) });
        assert_eq!(json_of(&r), json!({"decklink": "1:1080p50:fillkey", "me": "VIDEO", "feed": "dsks", "ftb": false}));
        let w = serde_json::from_value::<RouteJson>(json!({"window": {"id": 1}, "feed": "clean"})).unwrap().route(Some(&"LED".into())).unwrap();
        assert_eq!((&w.sink, &w.shows), (&Sink::Window(OutputWindow::new(WindowId(1))), &Shown::Me { me: "LED".into(), feed: Feed::Clean, ftb: FadesWithFtb(true) }));
        assert_eq!(Feed::parse("dsk2"), Ok(Feed::Dsk(DskId(1))));
        assert_eq!(Feed::Dsk(DskId(1)).name(), "dsk2");
        assert!(Feed::parse("dsk3").is_ok());
        assert!(Feed::parse("dsk9").is_err());
        for wrong in [json!({"me": "x"}), json!({"window": {"id": 1}}), json!({"window": true, "me": "x"}), json!({"syphon": "a", "window": {"id": 1}, "me": "x"}), json!({"syphon": "a", "me": "x", "feed": "pgm"})] {
            assert!(serde_json::from_value::<Route>(wrong.clone()).is_err(), "{}", wrong);
        }
        let f = HashMap::from([("decklink".to_string(), "0:1080p50:fill, 1:1080p50:key".to_string()), ("syphon".to_string(), "".to_string())]);
        let flags = from_flags(&"KEY".into(), &f);
        assert_eq!(flags.len(), 3);
        assert_eq!(flags[1].sink, Sink::DeckLink("1:1080p50:key".into()));
        assert_eq!(flags[2].sink, Sink::Syphon("Laterna".into()));
        let mes = [MeName::from("VIDEO"), MeName::from("LED")];
        assert!(check(&[r.clone(), w.clone()], &mes).is_ok());
        let clash = Route { sink: Sink::DeckLink("1:1080p50:fill".into()), ..r.clone() };
        assert!(check(&[r.clone(), clash], &mes).unwrap_err().contains("twice"));
        assert!(check(&[r.with_me(&"NOPE".into())], &mes).is_err());
    }
}
