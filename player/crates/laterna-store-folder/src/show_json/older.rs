//! show.json as it was written before windows were outputs of their own, brought into today's shape: an ME's "window",
//! outputs with `"window": true`, the show's "multiview" window and "alwaysOnTop" become windows in "outputs".

use laterna_core::show::routing::display::DisplayId;
use laterna_core::show::routing::output_window::{OutputWindow, WindowId};
use laterna_core::show::settings::{FullScreen, KeepAfloat};
use serde::Deserialize;
use serde_json::{json, Value};

/// An ME's "window".
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MeWindow {
    display: Option<DisplayId>,
    #[serde(default)]
    fullscreen: bool,
}

/// The show's "multiview": full screen on a display, or a plain window.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MultiviewWindow {
    display: Option<DisplayId>,
    name: Option<String>,
    open: Option<bool>,
}

/// `show` in today's shape; a show that says nothing about the multiview gets it in a window kept afloat.
pub(super) fn upgrade(mut show: Value) -> Result<Value, String> {
    if !show.is_object() {
        return Ok(show);
    }
    let afloat = show.as_object_mut().and_then(|show| show.remove("alwaysOnTop")).and_then(|on_top| on_top.as_bool()).unwrap_or(true);
    let mut outputs = show["outputs"].as_array().cloned().unwrap_or_default();
    me_windows(&mut show, &mut outputs)?;
    multiview(&mut show, &mut outputs, KeepAfloat(afloat))?;
    if !outputs.is_empty() || show["outputs"].is_array() {
        show["outputs"] = Value::Array(outputs);
    } else if let Some(show) = show.as_object_mut() {
        show.remove("outputs");
    }
    Ok(show)
}

/// An ME's "window" to the place of its window output (one with its program if it had none). A window output whose ME
/// has no "window" was not open: it is a closed window.
fn me_windows(show: &mut Value, outputs: &mut Vec<Value>) -> Result<(), String> {
    let mes = show["mes"].as_array_mut();
    let only_me = mes.as_ref().filter(|mes| mes.len() == 1).map(|mes| mes[0]["name"].clone());
    for me in mes.into_iter().flatten() {
        let name = me["name"].clone();
        let Some(window) = me.as_object_mut().and_then(|me| me.remove("window")).filter(|window| !window.is_null()) else { continue };
        let MeWindow { display, fullscreen } = serde_json::from_value(window.clone()).map_err(|e| format!("ME {}: window {}: {}", name.as_str().unwrap_or_default(), window, e))?;
        let window = json!(OutputWindow { display, full_screen: FullScreen(fullscreen), ..OutputWindow::new(free(outputs)) });
        let of_me = |output: &&mut Value| output["window"] == json!(true) && (output["me"] == name || output.get("me").is_none() && only_me.is_some());
        match outputs.iter_mut().find(of_me) {
            Some(output) => output["window"] = window,
            None => outputs.push(json!({"window": window, "me": name, "feed": "program", "ftb": true})),
        }
    }
    for i in 0..outputs.len() {
        if outputs[i]["window"] == json!(true) {
            outputs[i]["window"] = json!(OutputWindow::new(free(outputs)));
            outputs[i]["open"] = json!(false);
        }
    }
    Ok(())
}

/// The show's "multiview" to an output; `false` stays: there is none.
fn multiview(show: &mut Value, outputs: &mut Vec<Value>, keep_afloat: KeepAfloat) -> Result<(), String> {
    let said = show.as_object_mut().and_then(|show| show.remove("multiview")).unwrap_or_default();
    let shown = outputs.iter().any(|output| output["multiview"] == json!(true));
    if said == json!(false) {
        if !shown {
            show["multiview"] = said;
        }
        return Ok(());
    }
    if said.is_null() && shown {
        return Ok(());
    }
    let MultiviewWindow { display, name, open } = match &said {
        Value::Null => MultiviewWindow { display: None, name: None, open: None },
        said => serde_json::from_value(said.clone()).map_err(|e| format!("multiview {}: {} (or false: no multiview)", said, e))?,
    };
    let window = OutputWindow { display, full_screen: FullScreen(display.is_some()), keep_afloat, ..OutputWindow::new(free(outputs)) };
    let mut output = json!({"window": window, "multiview": true});
    if let Some(name) = name {
        output["name"] = json!(name);
    }
    if open == Some(false) {
        output["open"] = json!(false);
    }
    outputs.push(output);
    Ok(())
}

/// A number no window of `outputs` has.
fn free(outputs: &[Value]) -> WindowId {
    let taken: Vec<WindowId> = outputs.iter().filter_map(|output| serde_json::from_value(output["window"]["id"].clone()).ok()).collect();
    WindowId::free(&taken)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn upgraded(show: Value) -> Value {
        let once = upgrade(show).unwrap();
        assert_eq!(upgrade(once.clone()).unwrap(), once, "today's shape stays as it is");
        once
    }

    #[test]
    fn windows_become_outputs() {
        let show = upgraded(json!({"alwaysOnTop": false, "x": 1, "multiview": {"display": 2, "name": "Desk"},
            "mes": [{"name": "LED", "window": {"display": 1, "fullscreen": true}}, {"name": "VIDEO", "window": {}}, {"name": "KEY"}],
            "outputs": [{"syphon": "led", "me": "LED"}, {"window": true, "me": "LED", "feed": "clean", "trim": 0.5}, {"window": true, "me": "KEY"}]}));
        assert_eq!(show, json!({"x": 1, "mes": [{"name": "LED"}, {"name": "VIDEO"}, {"name": "KEY"}], "outputs": [
            {"syphon": "led", "me": "LED"},
            {"window": {"id": 1, "display": 1, "fullScreen": true, "keepAfloat": false}, "me": "LED", "feed": "clean", "trim": 0.5},
            {"window": {"id": 3, "fullScreen": false, "keepAfloat": false}, "me": "KEY", "open": false},
            {"window": {"id": 2, "fullScreen": false, "keepAfloat": false}, "me": "VIDEO", "feed": "program", "ftb": true},
            {"window": {"id": 4, "display": 2, "fullScreen": true, "keepAfloat": false}, "multiview": true, "name": "Desk"}]}));
    }

    /// Without a word about it the multiview is in a window kept afloat; `false`: there is none.
    #[test]
    fn the_multiview() {
        let floating = json!([{"window": {"id": 1, "fullScreen": false, "keepAfloat": true}, "multiview": true}]);
        assert_eq!(upgraded(json!({"mes": [{"name": "A"}]}))["outputs"], floating);
        assert_eq!(upgraded(json!({"mes": [{"name": "A"}], "multiview": {}}))["outputs"], floating);
        assert_eq!(upgraded(json!({"mes": [{"name": "A"}], "alwaysOnTop": false}))["outputs"][0]["window"]["keepAfloat"], json!(false));
        assert_eq!(upgraded(json!({"mes": [{"name": "A"}], "multiview": {"open": false}}))["outputs"][0]["open"], json!(false));
        let none = json!({"mes": [{"name": "A"}], "multiview": false});
        assert_eq!(upgraded(none.clone()), none);
        let card = json!({"mes": [{"name": "A"}], "outputs": [{"decklink": "0:1080p50:fill", "multiview": true}]});
        assert_eq!(upgraded(card.clone()), card, "it is shown somewhere already");
    }

    /// An output without an "me" is the only ME's.
    #[test]
    fn the_only_me() {
        let show = upgraded(json!({"multiview": false, "mes": [{"name": "A", "window": {"display": 1, "fullscreen": true}}], "outputs": [{"window": true, "feed": "clean"}]}));
        assert_eq!(show["outputs"], json!([{"window": {"id": 1, "display": 1, "fullScreen": true, "keepAfloat": false}, "feed": "clean"}]));
    }

    #[test]
    fn mistakes_are_named() {
        assert!(upgrade(json!({"mes": [], "multiview": {"dsiplay": 1}})).unwrap_err().contains("multiview {\"dsiplay\":1}"));
        assert!(upgrade(json!({"mes": [{"name": "A", "window": {"dsiplay": 1}}]})).unwrap_err().contains("ME A: window"));
    }
}
