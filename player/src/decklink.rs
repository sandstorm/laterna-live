//! DeckLink glue: the device list for `laterna devices` and for Setup, and the wizard Setup runs. Without the
//! "decklink" feature (or on another OS) each says so or finds nothing.

/// `laterna devices --specs`: one "<device>:<mode>" per line, nothing without driver or devices.
pub fn print_specs() {
    #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
    if laterna_io_decklink::driver_version().is_some() {
        for spec in laterna_io_decklink::specs() {
            println!("{}", spec);
        }
    }
}

#[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
pub fn list() -> Result<(), String> {
    match laterna_io_decklink::driver_version() {
        None => Err("no DeckLink driver: install Blackmagic Desktop Video".into()),
        Some(v) => {
            println!("Desktop Video {}", v);
            print!("{}", laterna_io_decklink::list());
            laterna_io_decklink::wizard::print_card();
            Ok(())
        }
    }
}

#[cfg(not(all(any(target_os = "macos", target_os = "linux"), feature = "decklink")))]
pub fn list() -> Result<(), String> {
    Err("built without the \"decklink\" feature".into())
}

/// The DeckLink wizard in Setup (laterna-switcher's switcher::setup), remembering the connectors in
/// ~/.config/laterna/decklink-connectors.json.
#[cfg(all(feature = "live", any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
pub fn wizard(simulate: bool, ask: &mut dyn FnMut(serde_json::Value) -> Result<serde_json::Value, String>) -> Result<serde_json::Value, String> {
    laterna_io_decklink::wizard::page(simulate, crate::paths::config_file("decklink-connectors.json").as_deref(), ask)
}

/// The DeckLink devices (index, name, output modes) for Setup; none without the driver.
#[cfg(feature = "live")]
pub fn devices() -> Vec<(String, String, Vec<String>)> {
    #[allow(unused_mut)]
    let mut out: Vec<(String, String, Vec<String>)> = vec![];
    #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
    if laterna_io_decklink::driver_version().is_some() {
        for line in laterna_io_decklink::list().lines() {
            match line.split_once(": ").filter(|_| !line.starts_with(' ')) {
                Some((i, name)) => out.push((i.to_string(), name.trim().to_string(), vec![])),
                None => {
                    if let (Some(d), Some(mode)) = (out.last_mut(), line.split_whitespace().next()) {
                        d.2.push(mode.to_string());
                    }
                }
            }
        }
    }
    out
}
