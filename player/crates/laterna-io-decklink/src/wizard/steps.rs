//! The wizard's steps in order: connectors (identify.rs), video format, what should come out, and switching the
//! card's profile when it does not fit (then the connectors again).

use super::card::{Card, Device};
use super::identify::identify;
use super::model::{profile_label, usable};
use super::outcome::{Goal, Outcome};
use super::questions::{item, Screen, Ui};
use super::report::state_lines;

/// Asks everything through `ui`; `out_dir`: where a simulated card's test pattern goes.
pub(super) fn wizard(out_dir: Option<&str>, card: &mut Card, mut ui: Ui) -> Result<Outcome, String> {
    let simulated = matches!(card, Card::Sim { .. });
    let driver = if simulated {
        "Simulated card: nothing is sent to hardware.".to_string()
    } else {
        match crate::driver_version() {
            Some(version) => format!("Desktop Video driver {}", version),
            None => return Err("no DeckLink driver: install Blackmagic Desktop Video, then run this again".into()),
        }
    };
    let mut devices = card.devices();
    if devices.is_empty() {
        return Err("no DeckLink device found. Check:\n  - the card is seated and powered (Thunderbolt / PCIe chassis on)\n  \
                    - Blackmagic Desktop Video Setup lists it (then it is a driver or permission problem)\n  \
                    - macOS: System Settings > Privacy & Security allows the Blackmagic system extension"
            .into());
    }

    let first_intro = intro(driver, &devices);
    let mut map = identify(card, &devices, &mut ui, out_dir, simulated, "Step 1 of 3: Connectors", &first_intro)?;

    let modes = card.modes(devices.iter().find(|d| usable(d)).unwrap());
    let mode = ask_format(&mut ui, &modes)?;
    let keyer_mode = modes.iter().find(|(name, _)| name.eq_ignore_ascii_case(&mode)).map_or(true, |(_, keyer)| *keyer);

    let goal = ask_goal(&mut ui, &mode, keyer_mode)?;
    if goal == Goal::Keyer && !keyer_mode {
        return Err(format!("fill + key by the card is not possible in {}; choose two separate outputs or another format", mode));
    }

    if let Some(profile) = profile_needed(goal, &devices) {
        let profile = profile.ok_or("the card offers no configuration for this; check Blackmagic Desktop Video Setup")?;
        devices = switch(card, &mut ui, &devices, profile)?;
        if goal == Goal::Keyer {
            check_keyer(card, &devices, &mode)?;
        }
        let again = intro(format!("Switched to \"{}\".", profile), &devices);
        map = identify(card, &devices, &mut ui, out_dir, simulated, "Connectors again (new configuration)", &again)?;
    }
    Outcome::new(map, mode, goal, &devices)
}

/// The text above the first question: a heading line, the card's configuration, a blank line.
fn intro(heading: String, devices: &[Device]) -> Vec<String> {
    let mut intro = vec![heading];
    intro.extend(state_lines(devices));
    intro.push(String::new());
    intro
}

/// Step 2: the video format; it decides whether the card's keyer can be used.
fn ask_format(ui: &mut Ui, modes: &[(String, bool)]) -> Result<String, String> {
    let text = vec![
        "Every device on an SDI line has to run the same format: check what your mixer, recorder or monitor is set to. p = progressive (full frames), i = interlaced (half frames).".to_string(),
        "Formats with the keyer can make fill + key on the card itself (frame-exact). Without it (1080p50/59.94/60 on the Duo 2), fill + key goes out as two separate outputs, which works too.".to_string(),
    ];
    let items = modes
        .iter()
        .map(|(name, keyer)| item(name.clone(), if *keyer { "keyer possible" } else { "no keyer: fill + key as two outputs" }))
        .collect();
    let initial = modes.iter().position(|(name, _)| name == "1080p50").unwrap_or(0);
    let screen = Screen { step: "Step 2 of 3: Video format".into(), text, pic: None, prompt: "Format:".into(), items, initial, arrows: false };
    let picked = ui.pick(&screen)?;
    Ok(modes[picked].0.clone())
}

/// Step 3: what should come out; the keyer only in a format it takes.
fn ask_goal(ui: &mut Ui, mode: &str, keyer_mode: bool) -> Result<Goal, String> {
    let text = vec![
        format!("Format: {}", mode),
        String::new(),
        "Fill = the picture itself. Key = a black-and-white picture of the transparency: white where the graphic is visible, black where it is transparent. A keyer or vision mixer combines both over the camera picture. Fill + key always needs two SDI cables; the question is who makes the key signal.".to_string(),
    ];
    let mut keyer = item("fill + key from the card's keyer", "2 SDI cables, always frame-exact");
    if !keyer_mode {
        keyer.disabled = Some(format!(
            "Not in {}: the card takes it only without alpha. Take the next option, or run again with a keyer format (e.g. 1080p25).",
            mode
        ));
    }
    let items = vec![
        keyer,
        item("fill + key as two separate outputs", "2 SDI cables, every format, both start on the same frame"),
        item("only the picture, no transparency", "1 SDI cable"),
    ];
    let initial = if keyer_mode { 0 } else { 1 };
    let screen = Screen { step: "Step 3 of 3: What should come out".into(), text, pic: None, prompt: "Output:".into(), items, initial, arrows: false };
    Ok(Goal::ALL[ui.pick(&screen)?])
}

/// The profile the card must be switched to for the goal: None when it fits, Some(None) when the card offers none.
fn profile_needed(goal: Goal, devices: &[Device]) -> Option<Option<&'static str>> {
    let offers = |profile: &&str| devices[0].profiles.iter().any(|(id, _)| id == profile);
    let keyers = devices.iter().filter(|d| d.ext_key && usable(d)).count();
    let outputs = devices.iter().filter(|d| usable(d)).count();
    match goal {
        Goal::Keyer if keyers == 0 => Some(["2dfd", "1dfd"].into_iter().find(offers)),
        Goal::Separate if outputs < 2 => Some(["4dhd", "2dhd"].into_iter().find(offers)),
        _ => None,
    }
}

/// Asks, then switches the card to `profile`; the devices as they are now.
fn switch(card: &mut Card, ui: &mut Ui, devices: &[Device], profile: &str) -> Result<Vec<Device>, String> {
    let text = vec![
        format!("For this the card has to be switched to \"{}\": {}.", profile, profile_label(profile)),
        "That changes the card for every application; close other apps using it first.".to_string(),
        "The connectors change with it, so the wizard asks once more what is where.".to_string(),
    ];
    let items = vec![item("Switch the card now", ""), item("Cancel", "switch it yourself in Desktop Video Setup")];
    let screen = Screen { step: "Card configuration".into(), text, pic: None, prompt: "Switch?".into(), items, initial: 0, arrows: false };
    if ui.pick(&screen)? != 0 {
        return Err("not switched".into());
    }
    card.set_profile(&devices[0], profile)?;
    Ok(card.devices())
}

/// After switching for the keyer: the device with the keyer takes the format with alpha.
fn check_keyer(card: &Card, devices: &[Device], mode: &str) -> Result<(), String> {
    let Some(keyer) = devices.iter().find(|d| d.ext_key && usable(d)) else {
        return Ok(());
    };
    if card.modes(keyer).iter().any(|(name, with_keyer)| *with_keyer && name.eq_ignore_ascii_case(mode)) {
        Ok(())
    } else {
        Err(format!("after switching, {} still can't use the keyer in {}; choose two separate outputs or another format", keyer.name, mode))
    }
}
