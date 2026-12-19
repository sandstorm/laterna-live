//! Routing: which output shows what. Every ME makes feeds from its program (`Feed`: all of it, without its keys,
//! the keys alone), each with or without FTB. An output (`Sink`: a DeckLink connector or pair, a Syphon server, a
//! PNG sequence, the ME's output window) takes one feed of one ME, as an ATEM's aux outputs do (`Route`).

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

/// What an ME sends out.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Feed {
    /// everything: the PGM/PVW mix and the keys over it
    Program,
    /// the mix without the keys
    Clean,
    /// downstream key k alone, on transparent
    Key(usize),
    /// all keys, on transparent
    Keys,
}

impl Feed {
    pub fn parse(s: &str) -> Result<Feed, String> {
        match s {
            "" | "program" | "pgm" => Ok(Feed::Program),
            "clean" => Ok(Feed::Clean),
            "keys" => Ok(Feed::Keys),
            key if key.starts_with("key") => match key[3..].parse::<usize>() {
                Ok(n) if (1..=crate::show::config::MAX_KEYS).contains(&n) => Ok(Feed::Key(n - 1)),
                _ => Err(format!("feed {}: key1..key{}", s, crate::show::config::MAX_KEYS)),
            },
            _ => Err(format!("feed {}: program, clean, key1, key2, … or keys", s)),
        }
    }
    pub fn name(self) -> String {
        match self {
            Feed::Program => "program".into(),
            Feed::Clean => "clean".into(),
            Feed::Key(k) => format!("key{}", k + 1),
            Feed::Keys => "keys".into(),
        }
    }
}

/// Where an output goes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Sink {
    /// a `--decklink` spec (device:mode:signal)
    DeckLink(String),
    Syphon(String),
    /// a PNG sequence: these frames into this folder (tests)
    Png(String, Vec<u64>),
    /// the ME's output window (HDMI; opened from the multiview or show.json "window")
    Window,
}

impl Sink {
    /// The sink an output's JSON names (None: none).
    fn parse(fields: &serde_json::Map<String, Value>) -> Option<Sink> {
        let text = |key: &str| fields.get(key).and_then(|value| value.as_str());
        if let Some(spec) = text("decklink") {
            Some(Sink::DeckLink(spec.trim().to_string()))
        } else if let Some(name) = text("syphon") {
            Some(Sink::Syphon(name.to_string()))
        } else if let Some(dir) = text("png") {
            let frames = fields.get("frames").and_then(|f| f.as_array()).map(|list| list.iter().filter_map(|n| n.as_u64()).collect()).unwrap_or_default();
            Some(Sink::Png(dir.to_string(), frames))
        } else if fields.get("window").and_then(|w| w.as_bool()) == Some(true) {
            Some(Sink::Window)
        } else {
            None
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "RouteJson"))]
pub struct Route {
    pub sink: Sink,
    /// the ME by name
    pub me: String,
    pub feed: Feed,
    /// fades with FTB
    pub ftb: bool,
    /// the output's brightness 0..1 (times the ME's): evens out an LED wall against a monitor
    pub trim: f64,
    /// false: switched off, its settings kept; nothing is opened for it
    pub on: bool,
}

impl Route {
    /// An output as show.json has it: `{"decklink": "0:1080p50:fill", "me": "VIDEO", "feed": "clean", "ftb": true}`.
    /// The sink: `"decklink"` (a `--decklink` spec: device, mode, fill | key | fillkey | internal), `"syphon": name`,
    /// `"png": dir, "frames": [n, ...]` or `"window": true`. `feed`: program (default), clean, key1, key2, keys;
    /// `ftb`: fades with FTB (default true); `trim`: its own brightness 0..1 (default 1, after the ME's); `on`
    /// (default true). Without "me": `default_me`.
    pub fn parse(json: &Value, default_me: Option<&str>) -> Result<Route, String> {
        let fields = json.as_object().ok_or("an output is not an object")?;
        let text = |key: &str| fields.get(key).and_then(|value| value.as_str());
        let flag = |key: &str| fields.get(key).and_then(|value| value.as_bool());
        let sink = Sink::parse(fields).ok_or_else(|| format!("output {}: needs \"decklink\", \"syphon\", \"png\" or \"window\": true", json))?;
        let me = text("me").or(default_me).ok_or(format!("output {}: which \"me\"?", json))?.to_string();
        let feed = Feed::parse(text("feed").unwrap_or(""))?;
        let trim = fields.get("trim").and_then(|t| t.as_f64()).unwrap_or(1.0).clamp(0.0, 1.0);
        Ok(Route { sink, me, feed, ftb: flag("ftb").unwrap_or(true), trim, on: flag("on").unwrap_or(true) })
    }

    /// A program feed with FTB, on.
    fn program(sink: Sink, me: &str) -> Route {
        Route { sink, me: me.to_string(), feed: Feed::Program, ftb: true, trim: 1.0, on: true }
    }

    pub fn to_json(&self) -> Value {
        let mut v = match &self.sink {
            Sink::DeckLink(d) => json!({"decklink": d}),
            Sink::Syphon(n) => json!({"syphon": n}),
            Sink::Png(d, f) => json!({"png": d, "frames": f}),
            Sink::Window => json!({"window": true}),
        };
        v["me"] = json!(self.me);
        v["feed"] = json!(self.feed.name());
        v["ftb"] = json!(self.ftb);
        if self.trim < 1.0 {
            v["trim"] = json!(self.trim);
        }
        if !self.on {
            v["on"] = json!(false);
        }
        v
    }

    /// Switched on (true) or off, its settings kept.
    pub fn with_on(self, on: bool) -> Route {
        Route { on, ..self }
    }

    /// The DeckLink device of the route (its spec's first part), for clash checks.
    pub fn decklink_device(&self) -> Option<&str> {
        match &self.sink {
            Sink::DeckLink(spec) => Some(spec.split(':').next().unwrap_or("0")),
            _ => None,
        }
    }
}

/// As `to_json` writes it.
impl serde::Serialize for Route {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.to_json().serialize(s)
    }
}

/// Route's JSON, for TypeScript: one of "decklink", "syphon", "png" (with "frames") or "window"; "trim" only below 1,
/// "on" only when off.
#[cfg(feature = "ts")]
#[derive(ts_rs::TS)]
#[ts(optional_fields)]
#[allow(dead_code)]
pub struct RouteJson {
    decklink: Option<String>,
    syphon: Option<String>,
    png: Option<String>,
    frames: Option<Vec<u64>>,
    window: Option<bool>,
    me: String,
    /// program, clean, key1.., keys
    feed: String,
    ftb: bool,
    trim: Option<f64>,
    on: Option<bool>,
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
/// at most one window route per ME.
pub fn check(routes: &[Route], mes: &[String]) -> Result<(), String> {
    let mut devices = HashSet::new();
    let mut windows = HashSet::new();
    for route in routes {
        if !mes.contains(&route.me) {
            return Err(format!("output {}: there is no ME \"{}\" (there are: {})", describe(route), route.me, mes.join(", ")));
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

/// The output in words, for messages: "DeckLink 0:1080p50:fill", "LED output window".
pub fn describe(route: &Route) -> String {
    match &route.sink {
        Sink::DeckLink(spec) => format!("DeckLink {}", spec),
        Sink::Syphon(name) => format!("Syphon \"{}\"", name),
        Sink::Png(dir, _) => format!("PNG {}", dir),
        Sink::Window => format!("{} output window", route.me),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_is_written_only_when_set() {
        let r = Route::parse(&json!({"syphon": "wall", "me": "LED", "trim": 0.7}), None).unwrap();
        assert_eq!(r.trim, 0.7);
        assert_eq!(r.to_json()["trim"], json!(0.7));
        assert_eq!(Route::parse(&r.to_json(), None).unwrap(), r);
        let full = Route::parse(&json!({"syphon": "wall", "me": "LED"}), None).unwrap();
        assert_eq!(full.trim, 1.0);
        assert!(full.to_json().get("trim").is_none() && full.to_json().get("on").is_none());
        let off = Route { on: false, ..full };
        assert_eq!(Route::parse(&off.to_json(), None).unwrap(), off);
        assert_eq!(Route::parse(&json!({"syphon": "w", "me": "LED", "trim": 3}), None).unwrap().trim, 1.0, "clamped");
    }

    #[test]
    fn parse_and_write_routes() {
        let r = Route::parse(&json!({"decklink": "1:1080p50:fillkey", "me": "VIDEO", "feed": "keys", "ftb": false}), None).unwrap();
        assert_eq!(r, Route { sink: Sink::DeckLink("1:1080p50:fillkey".into()), me: "VIDEO".into(), feed: Feed::Keys, ftb: false, trim: 1.0, on: true });
        assert_eq!(Route::parse(&r.to_json(), None).unwrap(), r);
        let w = Route::parse(&json!({"window": true, "feed": "clean"}), Some("LED")).unwrap();
        assert_eq!((&w.sink, w.me.as_str(), w.feed, w.ftb), (&Sink::Window, "LED", Feed::Clean, true));
        assert_eq!(Feed::parse("key2"), Ok(Feed::Key(1)));
        assert_eq!(Feed::Key(1).name(), "key2");
        assert!(Feed::parse("key3").is_ok());
        assert!(Feed::parse("key9").is_err());
        assert!(Route::parse(&json!({"me": "x"}), None).is_err());
        let f = HashMap::from([("decklink".to_string(), "0:1080p50:fill, 1:1080p50:key".to_string()), ("syphon".to_string(), "".to_string())]);
        let flags = from_flags("KEY", &f);
        assert_eq!(flags.len(), 3);
        assert_eq!(flags[1].sink, Sink::DeckLink("1:1080p50:key".into()));
        assert_eq!(flags[2].sink, Sink::Syphon("Laterna".into()));
        let mes = vec!["VIDEO".to_string(), "LED".to_string()];
        assert!(check(&[r.clone(), w.clone()], &mes).is_ok());
        let clash = Route { sink: Sink::DeckLink("1:1080p50:fill".into()), ..r.clone() };
        assert!(check(&[r.clone(), clash], &mes).unwrap_err().contains("twice"));
        assert!(check(&[Route { me: "NOPE".into(), ..r }], &mes).is_err());
    }
}
