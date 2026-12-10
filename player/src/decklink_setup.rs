//! `decklink-setup`: an interactive wizard for DeckLink playout.
//!
//! Reads how the card is configured (devices, profile = connector mapping, keying support), asks what the output
//! should be, offers to switch the profile when it doesn't fit, draws which connector goes to which monitor, plays
//! an identification pattern on the chosen outputs and prints the `play` command.
//!
//! Flags (all optional): --goal fillkey|fillkey2|fill|all, --mode 1080p50, --yes (accept the profile switch),
//! --test <seconds> (0 = skip), --simulate duo2-4dhd|duo2-2dfd|none (no card: fake configuration; the test
//! pattern is written as PNG files to --out <dir> instead).
//!
//! Connector knowledge is per model. DeckLink Duo 2: profile "4dhd" = four half-duplex devices, device n on SDI n;
//! "2dfd" = two full-duplex devices on SDI 1+2 and SDI 3+4, keying with fill on the first and key on the second
//! connector of the pair. The test pattern names the connector each signal should come out of, so a wrong
//! assumption shows up on the monitor.

use std::collections::HashMap;
use std::ffi::{c_char, c_int, CStr, CString};
use std::io::{BufRead, Write};

use crate::decklink::{self, DeckLinkOutput};

extern "C" {
    fn cn_dl_describe() -> *mut c_char;
    fn cn_dl_set_profile(index: c_int, id: *const c_char, err: *mut c_char, errlen: c_int) -> c_int;
}

#[derive(Clone, Debug)]
struct Device {
    index: usize,
    name: String,
    model: String,
    sub: usize,
    duplex: String,
    profile: String,
    ext_key: bool,
    playback: bool,
    profiles: Vec<(String, bool)>,
}

fn profile_label(id: &str) -> &'static str {
    match id {
        "4dhd" => "four half-duplex devices (each SDI its own input or output)",
        "2dfd" => "two full-duplex devices (SDI 1 & 2, SDI 3 & 4: fill + key)",
        "2dhd" => "two half-duplex devices",
        "1dfd" => "one full-duplex device",
        "1dhd" => "one half-duplex device",
        _ => "unknown profile",
    }
}

/// Where the configuration comes from: the driver, or a simulated card for trying the wizard without hardware.
enum Source {
    Driver,
    Sim { profile: String, empty: bool },
}

impl Source {
    fn devices(&self) -> Vec<Device> {
        let text = match self {
            Source::Driver => unsafe {
                let p = cn_dl_describe();
                let s = CStr::from_ptr(p).to_string_lossy().into_owned();
                libc_free(p);
                s
            },
            Source::Sim { empty: true, .. } => String::new(),
            Source::Sim { profile, .. } => sim_describe(profile),
        };
        parse_describe(&text)
    }

    fn set_profile(&mut self, dev: &Device, id: &str) -> Result<(), String> {
        match self {
            Source::Sim { profile, .. } => {
                *profile = id.to_string();
                Ok(())
            }
            Source::Driver => {
                let c = CString::new(id).unwrap();
                let mut err = vec![0 as c_char; 256];
                if unsafe { cn_dl_set_profile(dev.index as c_int, c.as_ptr(), err.as_mut_ptr(), err.len() as c_int) } == 0 {
                    Ok(())
                } else {
                    Err(unsafe { CStr::from_ptr(err.as_ptr()) }.to_string_lossy().into_owned())
                }
            }
        }
    }
}

fn libc_free(p: *mut c_char) {
    extern "C" {
        fn cn_dl_free(p: *mut std::ffi::c_void);
    }
    unsafe { cn_dl_free(p as *mut std::ffi::c_void) }
}

fn sim_describe(profile: &str) -> String {
    let profiles = |dev: usize| {
        ["4dhd", "2dfd"].iter().map(|p| format!("profile\t{dev}\t{p}\t{}\n", (*p == profile) as u8)).collect::<String>()
    };
    let n = if profile == "2dfd" { 2 } else { 4 };
    (0..n)
        .map(|i| {
            let (duplex, ext) = if profile == "2dfd" { ("dxfu", 1) } else { ("dxha", 0) };
            format!("device\t{i}\tDeckLink Duo ({})\tDeckLink Duo 2\t{i}\t{n}\t{duplex}\t{profile}\t{ext}\t0\t1\t{}\n{}", i + 1, 1000 + i, profiles(i))
        })
        .collect()
}

fn parse_describe(text: &str) -> Vec<Device> {
    let mut devs: Vec<Device> = vec![];
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f.first() {
            Some(&"device") if f.len() >= 12 => devs.push(Device {
                index: f[1].parse().unwrap_or(0),
                name: f[2].into(),
                model: f[3].into(),
                sub: f[4].parse().unwrap_or(0),
                duplex: f[6].into(),
                profile: f[7].into(),
                ext_key: f[8] == "1",
                playback: f[10] == "1",
                profiles: vec![],
            }),
            Some(&"profile") if f.len() >= 4 => {
                if let Some(d) = devs.iter_mut().find(|d| d.index.to_string() == f[1]) {
                    d.profiles.push((f[2].into(), f[3] == "1"));
                }
            }
            _ => {}
        }
    }
    devs
}

// ---- model knowledge ------------------------------------------------------------------------------------------

fn is_duo2(d: &Device) -> bool {
    d.model.contains("Duo 2")
}

/// SDI connector numbers a device uses (first = fill, second = key when keying), if known for the model.
fn connectors(d: &Device) -> Option<Vec<u32>> {
    if !is_duo2(d) {
        return None;
    }
    match d.profile.as_str() {
        "4dhd" => Some(vec![d.sub as u32 + 1]),
        "2dfd" => Some(vec![d.sub as u32 * 2 + 1, d.sub as u32 * 2 + 2]),
        _ => None,
    }
}

/// The bracket as labelled on the DeckLink Duo 2 (top to bottom when the card stands in the machine).
const DUO2_BRACKET: [&str; 5] = ["4", "2", "3", "1", "clock"];

// ---- the plan ----------------------------------------------------------------------------------------------------

#[derive(Clone)]
struct Out {
    device: Device,
    kind: &'static str, // fill | key | fillkey
}

fn role_of(outs: &[Out], sdi: u32) -> Option<(&'static str, &Out)> {
    for o in outs {
        let c = connectors(&o.device)?;
        match o.kind {
            "fillkey" if c.first() == Some(&sdi) => return Some(("FILL", o)),
            "fillkey" if c.get(1) == Some(&sdi) => return Some(("KEY", o)),
            "fill" if c.first() == Some(&sdi) => return Some(("FILL", o)),
            "key" if c.first() == Some(&sdi) => return Some(("KEY", o)),
            _ => {}
        }
    }
    None
}

fn draw(outs: &[Out]) {
    let first = &outs[0].device;
    if !is_duo2(first) || outs.iter().any(|o| connectors(&o.device).is_none()) {
        println!("\n  Connections:");
        for o in outs {
            println!("    {}  ->  monitor showing {}", o.device.name, o.kind.to_uppercase());
        }
        return;
    }
    println!("\n  Back of the {} (connectors as labelled on the bracket):\n", first.model);
    println!("     ┌─────────┐");
    for label in DUO2_BRACKET {
        let sdi: Option<u32> = label.parse().ok();
        match sdi.and_then(|n| role_of(outs, n).map(|r| (n, r))) {
            Some((n, (role, o))) => {
                let what = if role == "KEY" { "white text on black" } else { "orange box" };
                println!("     │  {:<5}──┼────────────▶  {} monitor   shows  {} - SDI {}   ({})", label, role, role, n, what);
                let _ = o;
            }
            None if label == "clock" => println!("     │  {:<5}  │   (reference in: only for genlock / house sync, otherwise leave empty)", label),
            None => println!("     │  {:<5}  │   (not used)", label),
        }
    }
    println!("     └─────────┘");
}

// ---- prompts -----------------------------------------------------------------------------------------------------

struct Ask {
    lines: std::io::Lines<std::io::StdinLock<'static>>,
}

impl Ask {
    fn line(&mut self, q: &str, default: &str) -> String {
        print!("{} [{}]: ", q, default);
        std::io::stdout().flush().ok();
        match self.lines.next() {
            Some(Ok(l)) if !l.trim().is_empty() => l.trim().to_string(),
            Some(Ok(_)) => default.to_string(),
            _ => {
                println!("{}", default);
                default.to_string()
            }
        }
    }

    fn yes(&mut self, q: &str, default: bool) -> bool {
        let hint = if default { "Y/n" } else { "y/N" };
        let a = self.line(q, hint);
        if a == hint { default } else { a.to_lowercase().starts_with('y') }
    }
}

// ---- wizard --------------------------------------------------------------------------------------------------------

pub fn run(f: &HashMap<String, String>) -> Result<(), String> {
    let mut src = match f.get("simulate").map(|s| s.as_str()) {
        Some("none") => Source::Sim { profile: String::new(), empty: true },
        Some("duo2-2dfd") => Source::Sim { profile: "2dfd".into(), empty: false },
        Some(_) => Source::Sim { profile: "4dhd".into(), empty: false },
        None => Source::Driver,
    };
    let simulated = matches!(src, Source::Sim { .. });
    let mut ask = Ask { lines: std::io::stdin().lock().lines() };

    println!("DeckLink setup\n");
    if !simulated {
        match decklink::driver_version() {
            Some(v) => println!("  Desktop Video driver: {}", v),
            None => return Err("no DeckLink driver: install Blackmagic Desktop Video, then run this again".into()),
        }
    } else {
        println!("  (simulated card, nothing is sent to hardware)");
    }

    let mut devs = src.devices();
    if devs.is_empty() {
        println!("\n  No DeckLink device found. Check:");
        println!("    - the card is seated and powered (Thunderbolt / PCIe chassis on)");
        println!("    - Blackmagic Desktop Video Setup lists it (then it is a driver or permission problem)");
        println!("    - macOS: System Settings > Privacy & Security allows the Blackmagic system extension");
        return Err("no DeckLink device".into());
    }
    print_state(&devs);

    // goal
    let has_keyer_profile = devs.iter().any(|d| d.profiles.iter().any(|(p, _)| p == "2dfd" || p == "1dfd"));
    println!("\n  What should come out of the card?");
    println!("    1  fill + key with the card's keyer (for a keyer / vision mixer; frame-exact)");
    println!("    2  fill + key on two separate outputs (alpha as grey on the second)");
    println!("    3  fill only (one output, no alpha)");
    let goal = match f.get("goal").map(|s| s.as_str()) {
        Some("fillkey") => "1".to_string(),
        Some("fillkey2") => "2".to_string(),
        Some("fill") => "3".to_string(),
        _ => ask.line("  Choose", if has_keyer_profile { "1" } else { "3" }),
    };

    // profile fit
    let want_profile = match goal.as_str() {
        "1" => Some("2dfd"),
        "2" => Some("4dhd"),
        _ => None,
    };
    if let Some(want) = want_profile {
        let current = devs[0].profile.clone();
        let available = devs[0].profiles.iter().any(|(p, _)| p == want);
        if current != want && available {
            println!("\n  The card is set to \"{}\" ({}).", current, profile_label(&current));
            println!("  For this it needs \"{}\": {}.", want, profile_label(want));
            println!("  Switching changes the card for every application; close other apps using it first.");
            let yes = f.contains_key("yes") || ask.yes("  Switch the card now?", true);
            if !yes {
                return Err("profile not changed; you can switch it in Blackmagic Desktop Video Setup".into());
            }
            src.set_profile(&devs[0], want)?;
            devs = src.devices();
            println!("  Switched.");
            print_state(&devs);
        } else if current != want && goal == "1" && !devs.iter().any(|d| d.ext_key) {
            return Err("this card has no profile with external keying; use option 2 (two outputs)".into());
        }
    }

    let playable: Vec<&Device> = devs.iter().filter(|d| d.playback).collect();
    let outs: Vec<Out> = match goal.as_str() {
        "1" => {
            let d = playable.iter().find(|d| d.ext_key).ok_or("no device with external keying")?;
            vec![Out { device: (*d).clone(), kind: "fillkey" }]
        }
        "2" => {
            if playable.len() < 2 {
                return Err("needs two output devices".into());
            }
            vec![Out { device: playable[0].clone(), kind: "fill" }, Out { device: playable[1].clone(), kind: "key" }]
        }
        _ => vec![Out { device: playable.first().ok_or("no output device")?.to_owned().clone(), kind: "fill" }],
    };

    let mode = match f.get("mode") {
        Some(m) => m.clone(),
        None => ask.line("\n  Video mode (as the rest of the SDI chain, e.g. 1080p50, 1080i50, 1080p25, 720p50)", "1080p50"),
    };

    draw(&outs);
    if outs.len() == 2 || outs[0].kind == "fillkey" {
        println!("\n  The patch must clear to transparent (MainLoop / ClearColor alpha 0) for a useful key.");
        println!("  Fill is premultiplied: set the keyer to \"premultiplied\" / \"shaped\" fill.");
    }

    // identification pattern
    let secs: f64 = match f.get("test") {
        Some(s) => s.parse().map_err(|_| format!("bad --test: {}", s))?,
        None => {
            if ask.yes("\n  Show an identification pattern on the monitors now (20 s)?", true) { 20.0 } else { 0.0 }
        }
    };
    let specs: Vec<String> = outs.iter().map(|o| format!("{}:{}:{}", o.device.index, mode, o.kind)).collect();
    if secs > 0.0 {
        test_pattern(&outs, &specs, secs, simulated, f.get("out"))?;
        println!("\n  Each monitor should show the label of the connector it is plugged into.");
        println!("  Different number or role? Swap the cables to match the drawing.");
    }

    let flags: String = specs.iter().map(|s| format!(" --decklink {}", s)).collect();
    println!("\n  Play a patch with this setup:\n");
    println!("    mise r player:play --patch <patch.json> --no-window{}\n", flags);
    Ok(())
}

fn print_state(devs: &[Device]) {
    println!("\n  Card: {}   profile: {} ({})", devs[0].model, devs[0].profile, profile_label(&devs[0].profile));
    for d in devs {
        let conn = connectors(d).map(|c| c.iter().map(|n| format!("SDI {}", n)).collect::<Vec<_>>().join(" + "));
        println!(
            "    {}: {:<20} {}{}{}",
            d.index,
            d.name,
            conn.unwrap_or_default(),
            if d.ext_key { "   [keying]" } else { "" },
            if d.duplex == "dxin" { "   (inactive)" } else { "" }
        );
    }
}

fn test_pattern(outs: &[Out], specs: &[String], secs: f64, simulated: bool, out_dir: Option<&String>) -> Result<(), String> {
    let mut frames = vec![];
    for o in outs {
        let c = connectors(&o.device);
        let sdi = |i: usize| c.as_ref().and_then(|c| c.get(i)).map(|n| format!("SDI {}", n)).unwrap_or_else(|| o.device.name.to_uppercase());
        let (fill, key) = match o.kind {
            "fillkey" => (format!("FILL - {}", sdi(0)), format!("KEY - {}", sdi(1))),
            "key" => (String::new(), format!("KEY - {}", sdi(0))),
            _ => (format!("FILL - {}", sdi(0)), String::new()),
        };
        frames.push((fill, key));
    }
    if simulated {
        let dir = out_dir.cloned().unwrap_or_else(|| ".".into());
        for (o, (fill, key)) in outs.iter().zip(&frames) {
            let (w, h) = (1920, 1080);
            let bgra = pattern(w, h, fill, key);
            let rgba: Vec<u8> = bgra.chunks(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
            let keyimg: Vec<u8> = bgra.chunks(4).flat_map(|p| [p[3], p[3], p[3], 255]).collect();
            let base = format!("{}/decklink-test-{}", dir, o.device.index);
            if o.kind != "key" {
                std::fs::write(format!("{}-fill.png", base), crate::png::encode_rgba(w as u32, h as u32, &rgba)).map_err(|e| e.to_string())?;
            }
            if o.kind != "fill" {
                std::fs::write(format!("{}-key.png", base), crate::png::encode_rgba(w as u32, h as u32, &keyimg)).map_err(|e| e.to_string())?;
            }
        }
        println!("\n  (simulated: pattern written to {}/decklink-test-*.png)", dir);
        return Ok(());
    }
    let mut opened = vec![];
    for spec in specs {
        opened.push(DeckLinkOutput::open(spec)?);
    }
    let (w, h) = opened[0].size_cpu();
    let images: Vec<Vec<u8>> = frames.iter().map(|(fill, key)| pattern(w, h, fill, key)).collect();
    let n = (secs * opened[0].fps_cpu()).ceil() as u64;
    println!("\n  Showing the pattern for {} s …", secs);
    for _ in 0..n {
        for (o, img) in opened.iter_mut().zip(&images) {
            o.send_cpu(img, w as usize * 4)?;
        }
    }
    Ok(())
}

// ---- pattern -------------------------------------------------------------------------------------------------------

/// BGRA, top row first, premultiplied: an orange box with `fill` on the left (opaque), `key` on the right as opaque
/// black text: invisible in the fill signal, white in the key signal. Transparent elsewhere.
pub fn pattern(w: i32, h: i32, fill: &str, key: &str) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let mut px = vec![0u8; w * h * 4];
    let rect = |px: &mut Vec<u8>, x0: usize, y0: usize, x1: usize, y1: usize, c: [u8; 4]| {
        for y in y0..y1.min(h) {
            for x in x0..x1.min(w) {
                px[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&c);
            }
        }
    };
    if !fill.is_empty() {
        rect(&mut px, w * 4 / 100, h * 30 / 100, w * 48 / 100, h * 70 / 100, [0, 140, 255, 255]);
        text(&mut px, w, fill, w * 6 / 100, h * 30 / 100, w * 40 / 100, h * 40 / 100, [255, 255, 255, 255]);
    }
    if !key.is_empty() {
        text(&mut px, w, key, w * 52 / 100, h * 30 / 100, w * 44 / 100, h * 40 / 100, [0, 0, 0, 255]);
    }
    px
}

/// Draws `s` with the 5x7 font, scaled to fit (x, y, bw, bh), centred.
fn text(px: &mut [u8], w: usize, s: &str, x: usize, y: usize, bw: usize, bh: usize, c: [u8; 4]) {
    let n = s.chars().count().max(1);
    let scale = (bw / (n * 6)).min(bh / 8).max(1);
    let (tw, th) = (n * 6 * scale, 7 * scale);
    let (ox, oy) = (x + bw.saturating_sub(tw) / 2, y + bh.saturating_sub(th) / 2);
    for (i, ch) in s.chars().enumerate() {
        let rows = glyph(ch);
        for (r, row) in rows.iter().enumerate() {
            for (col, b) in row.bytes().enumerate() {
                if b != b'#' {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        let (px_x, px_y) = (ox + (i * 6 + col) * scale + dx, oy + r * scale + dy);
                        let o = (px_y * w + px_x) * 4;
                        if o + 4 <= px.len() {
                            px[o..o + 4].copy_from_slice(&c);
                        }
                    }
                }
            }
        }
    }
}

fn glyph(c: char) -> [&'static str; 7] {
    match c.to_ascii_uppercase() {
        'A' => [" ### ", "#   #", "#   #", "#####", "#   #", "#   #", "#   #"],
        'B' => ["#### ", "#   #", "#   #", "#### ", "#   #", "#   #", "#### "],
        'C' => [" ####", "#    ", "#    ", "#    ", "#    ", "#    ", " ####"],
        'D' => ["#### ", "#   #", "#   #", "#   #", "#   #", "#   #", "#### "],
        'E' => ["#####", "#    ", "#    ", "#### ", "#    ", "#    ", "#####"],
        'F' => ["#####", "#    ", "#    ", "#### ", "#    ", "#    ", "#    "],
        'G' => [" ####", "#    ", "#    ", "#  ##", "#   #", "#   #", " ### "],
        'H' => ["#   #", "#   #", "#   #", "#####", "#   #", "#   #", "#   #"],
        'I' => [" ### ", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### "],
        'J' => ["  ###", "    #", "    #", "    #", "    #", "#   #", " ### "],
        'K' => ["#   #", "#  # ", "# #  ", "##   ", "# #  ", "#  # ", "#   #"],
        'L' => ["#    ", "#    ", "#    ", "#    ", "#    ", "#    ", "#####"],
        'M' => ["#   #", "## ##", "# # #", "#   #", "#   #", "#   #", "#   #"],
        'N' => ["#   #", "##  #", "# # #", "#  ##", "#   #", "#   #", "#   #"],
        'O' => [" ### ", "#   #", "#   #", "#   #", "#   #", "#   #", " ### "],
        'P' => ["#### ", "#   #", "#   #", "#### ", "#    ", "#    ", "#    "],
        'Q' => [" ### ", "#   #", "#   #", "#   #", "# # #", "#  # ", " ## #"],
        'R' => ["#### ", "#   #", "#   #", "#### ", "# #  ", "#  # ", "#   #"],
        'S' => [" ####", "#    ", "#    ", " ### ", "    #", "    #", "#### "],
        'T' => ["#####", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", "  #  "],
        'U' => ["#   #", "#   #", "#   #", "#   #", "#   #", "#   #", " ### "],
        'V' => ["#   #", "#   #", "#   #", "#   #", "#   #", " # # ", "  #  "],
        'W' => ["#   #", "#   #", "#   #", "#   #", "# # #", "## ##", "#   #"],
        'X' => ["#   #", "#   #", " # # ", "  #  ", " # # ", "#   #", "#   #"],
        'Y' => ["#   #", "#   #", " # # ", "  #  ", "  #  ", "  #  ", "  #  "],
        'Z' => ["#####", "    #", "   # ", "  #  ", " #   ", "#    ", "#####"],
        '0' => [" ### ", "#   #", "#  ##", "# # #", "##  #", "#   #", " ### "],
        '1' => ["  #  ", " ##  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### "],
        '2' => [" ### ", "#   #", "    #", "   # ", "  #  ", " #   ", "#####"],
        '3' => ["#### ", "    #", "    #", " ### ", "    #", "    #", "#### "],
        '4' => ["   # ", "  ## ", " # # ", "#  # ", "#####", "   # ", "   # "],
        '5' => ["#####", "#    ", "#### ", "    #", "    #", "#   #", " ### "],
        '6' => [" ### ", "#    ", "#    ", "#### ", "#   #", "#   #", " ### "],
        '7' => ["#####", "    #", "   # ", "  #  ", " #   ", " #   ", " #   "],
        '8' => [" ### ", "#   #", "#   #", " ### ", "#   #", "#   #", " ### "],
        '9' => [" ### ", "#   #", "#   #", " ####", "    #", "    #", " ### "],
        '-' => ["     ", "     ", "     ", " ### ", "     ", "     ", "     "],
        '(' => ["   # ", "  #  ", " #   ", " #   ", " #   ", "  #  ", "   # "],
        ')' => [" #   ", "  #  ", "   # ", "   # ", "   # ", "  #  ", " #   "],
        _ => ["     "; 7],
    }
}
