//! syphon-grab (macOS): connects to a Syphon server and writes its next frame as PNG; checks `--syphon` (or a
//! Syphon route of the switcher) from another process.
//!
//!   cargo run --release --example syphon-grab -- [--server <name | app/name>] --out <file.png> [--timeout <s>]
//!   (mise r syphon:grab builds and runs it)

#![allow(dead_code)] // syphon.rs and output.rs are the switcher's; the grab uses their client side

use clap::Parser;
#[cfg(target_os = "macos")]
use laterna_base_gl as gl;
#[cfg(target_os = "macos")]
use laterna_base_media::png;
#[cfg(target_os = "macos")]
use std::time::Instant;

// the laterna binary's Syphon adapter, until it is a crate of its own
#[cfg(target_os = "macos")]
#[path = "../src/output.rs"]
mod output;
#[cfg(target_os = "macos")]
#[path = "../src/syphon.rs"]
mod syphon;

/// Grabs one frame from a Syphon server as PNG.
#[derive(Parser)]
struct Args {
    /// server name or app/name (default: the first)
    #[arg(long, default_value = "", hide_default_value = true)]
    server: String,
    /// PNG to write
    #[arg(long)]
    out: String,
    /// seconds to wait for the server and its frame
    #[arg(long, default_value_t = 5.0)]
    timeout: f64,
}

fn main() {
    let a = Args::parse();
    #[cfg(target_os = "macos")]
    let r = grab(&a);
    #[cfg(not(target_os = "macos"))]
    let r: Result<(), String> = Err(format!("Syphon needs macOS (--server {})", a.server));
    if let Err(e) = r {
        eprintln!("error: {}", e);
        std::process::exit(1);
    }
}

#[cfg(target_os = "macos")]
fn grab(a: &Args) -> Result<(), String> {
    let start = Instant::now();
    let client = loop {
        syphon::pump(0.1);
        if let Some(c) = syphon::SyphonClient::connect(&a.server) {
            break c;
        }
        if start.elapsed().as_secs_f64() > a.timeout {
            return Err(format!("no Syphon server matching \"{}\"", a.server));
        }
    };
    while !client.has_new_frame() {
        syphon::pump(0.02);
        if start.elapsed().as_secs_f64() > a.timeout {
            return Err("Syphon server sent no frame".into());
        }
    }
    let (w, h, rgba) = client.read_rgba().ok_or("Syphon server has no surface")?;
    std::fs::write(&a.out, png::encode_rgba(w, h, &rgba)).map_err(|e| format!("{}: {}", a.out, e))?;
    eprintln!("{}x{} -> {}", w, h, a.out);
    Ok(())
}
