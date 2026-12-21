//! Routing: which output shows what. Every ME makes feeds from its program (`Feed`: all of it, without its DSKs,
//! the DSKs alone), each with or without FTB. An output (`Sink`: a DeckLink connector or pair, a Syphon server, the ME's
//! output window) takes one feed of one ME, as an ATEM's aux outputs do (`Route`). The multiview goes to a window of its
//! own, on a display or floating.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::api::command::DskId;
use crate::show::config::MeName;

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
                Ok(n) if (1..=crate::show::config::MAX_DSKS).contains(&n) => Ok(Feed::Dsk(DskId(n as u8 - 1))),
                _ => Err(format!("feed {}: dsk1..dsk{}", s, crate::show::config::MAX_DSKS)),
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
    /// a `--decklink` spec (device:mode:signal)
    DeckLink(String),
    Syphon(String),
    /// the ME's output window (HDMI; opened from the multiview or show.json "window")
    Window,
    /// the multiview's window: it shows the multiview, not a feed of an ME
    MultiviewWindow,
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

/// An output: one feed of one ME to a sink, or the multiview to its window. As JSON: `RouteJson`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(try_from = "RouteJson", into = "RouteJson")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "RouteJson"))]
pub struct Route {
    pub sink: Sink,
    pub name: Option<OutputName>,
    /// the ME by name (empty: the multiview's window)
    pub me: MeName,
    pub feed: Feed,
    /// fades with FTB
    pub ftb: bool,
    /// the output's brightness 0..1 (times the ME's): evens out an LED wall against a monitor
    pub trim: f64,
    /// false: switched off, its settings kept; nothing is opened for it
    pub open: bool,
}

impl Route {
    /// A program feed with FTB, on.
    fn program(sink: Sink, me: &str) -> Route {
        Route { sink, name: None, me: me.into(), feed: Feed::Program, ftb: true, trim: 1.0, open: true }
    }

    /// The multiview to its window, on.
    pub fn multiview() -> Route {
        Route::program(Sink::MultiviewWindow, "")
    }

    pub fn with_name(self, name: Option<OutputName>) -> Route {
        Route { name, ..self }
    }

    /// Open (true) or switched off, its settings kept.
    pub fn with_open(self, open: bool) -> Route {
        Route { open, ..self }
    }

    /// The DeckLink device of the route (its spec's first part), for clash checks.
    pub fn decklink_device(&self) -> Option<&str> {
        match &self.sink {
            Sink::DeckLink(spec) => Some(spec.split(':').next().unwrap_or("0")),
            _ => None,
        }
    }
}

/// An output as show.json and the pages have it: `{"decklink": "0:1080p50:fill", "me": "VIDEO", "feed": "clean",
/// "ftb": true}`. The sink, one of: `"decklink"` (a `--decklink` spec: device, mode, fill | key | fillkey | internal),
/// `"syphon": name` or `"window": true`. `feed`: program (default), clean, dsk1, dsk2, dsks; `ftb`: fades with FTB
/// (default true); `trim`: its own brightness 0..1 (default 1, after the ME's; written only below 1); `open` (default
/// true, written only when off); `name`: what the operator calls it (default: none). "me" may be left out where there
/// is only one ME (`route`).
///
/// The multiview's window: `{"window": true, "multiview": true}`; it has no "me" and no feed.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
pub struct RouteJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decklink: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub syphon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<bool>,
    /// the window shows the multiview
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multiview: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// empty: left out, or the multiview's window
    #[serde(default)]
    pub me: MeName,
    #[serde(default)]
    pub feed: Feed,
    pub ftb: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trim: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
}

impl RouteJson {
    /// The route; without "me" the ME `only_me` (the show's only one), else an error.
    pub fn route(self, only_me: Option<&MeName>) -> Result<Route, String> {
        let described = || serde_json::to_string(&self).unwrap_or_default();
        let name = self.name.as_deref().and_then(OutputName::new);
        if self.multiview == Some(true) {
            if self.decklink.is_some() || self.syphon.is_some() || self.window != Some(true) {
                return Err(format!("output {}: the multiview goes to a display or a floating window (\"window\": true), not to DeckLink or Syphon", described()));
            }
            return Ok(Route::multiview().with_name(name).with_open(self.open.unwrap_or(true)));
        }
        let sink = match (&self.decklink, &self.syphon, self.window) {
            (Some(spec), None, None) => Sink::DeckLink(spec.trim().to_string()),
            (None, Some(name), None) => Sink::Syphon(name.clone()),
            (None, None, Some(true)) => Sink::Window,
            _ => return Err(format!("output {}: needs one of \"decklink\", \"syphon\" or \"window\": true", described())),
        };
        let me = match (&self.me, only_me) {
            (me, _) if !me.is_empty() => me.clone(),
            (_, Some(only)) => only.clone(),
            _ => return Err(format!("output {}: which \"me\"?", described())),
        };
        let trim = self.trim.filter(|t| t.is_finite()).unwrap_or(1.0).clamp(0.0, 1.0);
        Ok(Route { sink, name, me, feed: self.feed, ftb: self.ftb.unwrap_or(true), trim, open: self.open.unwrap_or(true) })
    }
}

impl TryFrom<RouteJson> for Route {
    type Error = String;

    fn try_from(json: RouteJson) -> Result<Route, String> {
        json.route(None)
    }
}

impl From<Route> for RouteJson {
    fn from(route: Route) -> RouteJson {
        let (decklink, syphon, window) = match &route.sink {
            Sink::DeckLink(spec) => (Some(spec.clone()), None, None),
            Sink::Syphon(name) => (None, Some(name.clone()), None),
            Sink::Window | Sink::MultiviewWindow => (None, None, Some(true)),
        };
        let multiview = (route.sink == Sink::MultiviewWindow).then_some(true);
        let name = route.name.map(|name| name.0);
        let trim = (route.trim < 1.0).then_some(route.trim);
        let open = (!route.open).then_some(false);
        RouteJson { decklink, syphon, window, multiview, name, me: route.me, feed: route.feed, ftb: Some(route.ftb), trim, open }
    }
}

/// The routes of the command line's output flags for a folder without show.json (`decklink`: specs separated by
/// commas or lines, `syphon`: a name, or empty / "true" for "Laterna"): program feeds with FTB.
pub fn from_flags(me: &str, flags: &HashMap<String, String>) -> Vec<Route> {
    let decklink_specs = flags.get("decklink").into_iter().flat_map(|list| list.split(['\n', ','])).map(str::trim).filter(|spec| !spec.is_empty());
    let mut routes: Vec<Route> = decklink_specs.map(|spec| Route::program(Sink::DeckLink(spec.to_string()), me)).collect();
    if let Some(name) = flags.get("syphon") {
        let name = if name.is_empty() || name == "true" { "Laterna".to_string() } else { name.clone() };
        routes.push(Route::program(Sink::Syphon(name), me));
    }
    routes
}

/// Checks a routing against the MEs: every ME exists, no DeckLink device is used twice, no Syphon name twice,
/// at most one window route per ME and one of the multiview.
pub fn check(routes: &[Route], mes: &[MeName]) -> Result<(), String> {
    let mut devices = HashSet::new();
    let mut windows = HashSet::new();
    for route in routes {
        if route.sink == Sink::MultiviewWindow {
            // (it has no ME)
            if !windows.insert(route.me.clone()) {
                return Err("the multiview has an output already (one display or floating window)".into());
            }
            continue;
        }
        if !mes.contains(&route.me) {
            return Err(format!("output {}: there is no ME \"{}\" (there are: {})", describe(route), route.me, mes.iter().map(MeName::as_str).collect::<Vec<_>>().join(", ")));
        }
        let device = match &route.sink {
            Sink::DeckLink(_) => route.decklink_device().map(|d| format!("decklink {}", d)),
            Sink::Syphon(name) => Some(format!("syphon {}", name)),
            _ => None,
        };
        if let Some(device) = device {
            if !devices.insert(device.clone()) {
                return Err(format!("{} is routed twice", device));
            }
        }
        if route.sink == Sink::Window && !windows.insert(route.me.clone()) {
            return Err(format!("ME {}: two window routes", route.me));
        }
    }
    Ok(())
}

/// The output in words, for messages: "DeckLink 0:1080p50:fill", "LED output window"; with its name: "Beamer (DeckLink
/// 0:1080p50:fill)".
pub fn describe(route: &Route) -> String {
    let device = match &route.sink {
        Sink::DeckLink(spec) => format!("DeckLink {}", spec),
        Sink::Syphon(name) => format!("Syphon \"{}\"", name),
        Sink::Window => format!("{} output window", route.me),
        Sink::MultiviewWindow => "multiview window".into(),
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
        assert_eq!(r.trim, 0.7);
        assert_eq!(json_of(&r)["trim"], json!(0.7));
        assert_eq!(route(json_of(&r)), r);
        let full = route(json!({"syphon": "wall", "me": "LED"}));
        assert_eq!(full.trim, 1.0);
        assert!(json_of(&full).get("trim").is_none() && json_of(&full).get("open").is_none());
        let off = Route { open: false, ..full };
        assert_eq!(route(json_of(&off)), off);
        assert_eq!(route(json!({"syphon": "w", "me": "LED", "trim": 3})).trim, 1.0, "clamped");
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

    /// The multiview's window has no ME; there is at most one, and it is no DeckLink or Syphon output.
    #[test]
    fn the_multiview_as_an_output() {
        let multiview = route(json!({"window": true, "multiview": true, "me": "", "feed": "program", "ftb": true, "open": true}));
        assert_eq!(multiview, Route::multiview());
        assert_eq!(json_of(&multiview), json!({"window": true, "multiview": true, "me": "", "feed": "program", "ftb": true}));
        assert_eq!(route(json_of(&multiview)), multiview);
        let off = multiview.clone().with_name(OutputName::new("Regie")).with_open(false);
        assert_eq!(route(json_of(&off)), off);
        assert_eq!(route(json!({"window": true, "multiview": false, "me": "LED"})).sink, Sink::Window);
        for card in [json!({"decklink": "0", "multiview": true}), json!({"syphon": "x", "multiview": true}), json!({"syphon": "x", "window": true, "multiview": true})] {
            let refused = serde_json::from_value::<Route>(card).unwrap_err().to_string();
            assert!(refused.contains("not to DeckLink or Syphon"), "{}", refused);
        }
        let window = route(json!({"window": true, "me": "LED"}));
        assert_eq!(check(&[multiview.clone(), window], &["LED".into()]), Ok(()));
        assert!(check(&[multiview.clone(), multiview], &["LED".into()]).unwrap_err().contains("already"));
    }

    #[test]
    fn parse_and_write_routes() {
        let r = route(json!({"decklink": "1:1080p50:fillkey", "me": "VIDEO", "feed": "dsks", "ftb": false}));
        assert_eq!(r, Route { sink: Sink::DeckLink("1:1080p50:fillkey".into()), name: None, me: "VIDEO".into(), feed: Feed::Dsks, ftb: false, trim: 1.0, open: true });
        assert_eq!(json_of(&r), json!({"decklink": "1:1080p50:fillkey", "me": "VIDEO", "feed": "dsks", "ftb": false}));
        let w = serde_json::from_value::<RouteJson>(json!({"window": true, "feed": "clean"})).unwrap().route(Some(&"LED".into())).unwrap();
        assert_eq!((&w.sink, w.me.as_str(), w.feed, w.ftb), (&Sink::Window, "LED", Feed::Clean, true));
        assert_eq!(Feed::parse("dsk2"), Ok(Feed::Dsk(DskId(1))));
        assert_eq!(Feed::Dsk(DskId(1)).name(), "dsk2");
        assert!(Feed::parse("dsk3").is_ok());
        assert!(Feed::parse("dsk9").is_err());
        for wrong in [json!({"me": "x"}), json!({"window": true}), json!({"syphon": "a", "window": true, "me": "x"}), json!({"syphon": "a", "me": "x", "feed": "pgm"})] {
            assert!(serde_json::from_value::<Route>(wrong.clone()).is_err(), "{}", wrong);
        }
        let f = HashMap::from([("decklink".to_string(), "0:1080p50:fill, 1:1080p50:key".to_string()), ("syphon".to_string(), "".to_string())]);
        let flags = from_flags("KEY", &f);
        assert_eq!(flags.len(), 3);
        assert_eq!(flags[1].sink, Sink::DeckLink("1:1080p50:key".into()));
        assert_eq!(flags[2].sink, Sink::Syphon("Laterna".into()));
        let mes = [MeName::from("VIDEO"), MeName::from("LED")];
        assert!(check(&[r.clone(), w.clone()], &mes).is_ok());
        let clash = Route { sink: Sink::DeckLink("1:1080p50:fill".into()), ..r.clone() };
        assert!(check(&[r.clone(), clash], &mes).unwrap_err().contains("twice"));
        assert!(check(&[Route { me: "NOPE".into(), ..r }], &mes).is_err());
    }
}
