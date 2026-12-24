//! `laterna devices`: DeckLink devices and modes, Syphon servers, audio inputs.

use laterna_base_media::audio;

use crate::cli::{DeviceKind, DevicesArgs};
use crate::wiring::decklink;

/// A heading per kind when all are shown; `--specs`: one "<device>:<mode>" per line for shell completion.
pub fn devices(args: &DevicesArgs) -> Result<(), String> {
    if args.specs {
        decklink::print_specs();
        return Ok(());
    }
    let kinds: [(DeviceKind, &str, fn() -> Result<(), String>); 3] = [
        (DeviceKind::Decklink, "DeckLink", decklink::list),
        (DeviceKind::Syphon, "Syphon servers", syphon_list),
        (DeviceKind::Audio, "Audio inputs", audio::list),
    ];
    let mut first = true;
    for (kind, heading, list) in kinds {
        if args.kind.is_some_and(|k| k != kind) {
            continue;
        }
        if args.kind.is_none() {
            println!("{}== {} ==", if first { "" } else { "\n" }, heading);
            first = false;
        }
        if let Err(e) = list() {
            if args.kind.is_some() {
                return Err(e);
            }
            println!("{}", e);
        }
    }
    Ok(())
}

#[cfg(all(target_os = "macos", feature = "syphon"))]
fn syphon_list() -> Result<(), String> {
    laterna_io_syphon::pump(1.0); // discovery answers arrive as notifications
    for (app, name, uuid) in laterna_io_syphon::list() {
        println!("{}\t{}\t{}", app, name, uuid);
    }
    Ok(())
}

#[cfg(not(all(target_os = "macos", feature = "syphon")))]
fn syphon_list() -> Result<(), String> {
    Err("Syphon needs macOS and the \"syphon\" feature".into())
}
