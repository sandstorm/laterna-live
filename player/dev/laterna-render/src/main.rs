//! laterna-render: Laterna Live's development binary. Renders frames of a cables patch, an ISF or a Shadertoy shader
//! to PNG on the protocol clock (docs/protocol.md), times frames, lists the ported ops. Callers: the conformance
//! harness, the switcher's thumbnails, tutorial stills, ProRes renders, the corpus op table. It links only the
//! source crates, not the switcher.

mod bench;
mod cli;
mod frames;
mod json;
mod render;
mod sound;

/// What a folder holds and how it becomes a source: shared with the switcher.
#[allow(dead_code)] // the switcher's part of it
#[path = "../../../src/wiring/source_kinds.rs"]
mod source_kinds;

use clap::Parser;
use laterna_source_cables::ops;

use cli::{Cli, Command};

fn main() {
    let result = match Cli::parse().command {
        Command::ListOps => list_ops(),
        Command::Render(args) => render::render(&args),
        Command::Bench(args) => bench::bench(&args),
    };
    if let Err(e) = result {
        eprintln!("error: {}", e);
        std::process::exit(1);
    }
}

/// The ported ops as a JSON array of names, sorted.
fn list_ops() -> Result<(), String> {
    let mut names: Vec<_> = ops::registry().keys().copied().collect();
    names.sort();
    println!("[{}]", names.iter().map(|n| format!("\"{}\"", n)).collect::<Vec<_>>().join(","));
    Ok(())
}
