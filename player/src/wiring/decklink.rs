//! DeckLink glue: the device list for `laterna devices` and for Setup, and the wizard Setup runs. Without the
//! "decklink" feature (or on another OS) each says so or finds nothing.

/// `laterna devices --specs`: one "<device>:<mode>" per line, nothing without driver or devices.
pub fn print_specs() {
    #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
    if laterna_io_decklink::driver_version().is_some() {
        for device in laterna_io_decklink::devices() {
            for mode in &device.modes {
                println!("{}:{}", device.index, mode.in_spec());
            }
        }
    }
}

#[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
pub fn list() -> Result<(), String> {
    match laterna_io_decklink::driver_version() {
        None => Err("no DeckLink driver: install Blackmagic Desktop Video".into()),
        Some(v) => {
            println!("Desktop Video {}", v);
            laterna_io_decklink::devices().iter().for_each(|device| print!("{}", device));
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
#[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
pub fn wizard(simulate: bool, ask: &mut dyn FnMut(serde_json::Value) -> Result<serde_json::Value, String>) -> Result<serde_json::Value, String> {
    laterna_io_decklink::wizard::page(simulate, crate::process::paths::config_file("decklink-connectors.json").as_deref(), ask)
}

/// The DeckLink devices (index, name, output modes) for Setup; none without the driver.
pub fn devices() -> Vec<(String, String, Vec<String>)> {
    #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
    return laterna_io_decklink::devices().iter().map(|device| (device.index.to_string(), device.label(), device.modes.iter().map(|mode| mode.in_spec().to_string()).collect())).collect();
    #[cfg(not(all(any(target_os = "macos", target_os = "linux"), feature = "decklink")))]
    vec![]
}
