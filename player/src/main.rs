//! laterna (Laterna Live): live video and shader player; runs cables patches, ISF and Shadertoy shaders without a
//! browser or JavaScript engine. `laterna --help` lists the commands; renders for conformance, thumbnails and stills
//! are made by the laterna-render binary (player/dev/laterna-render), diagnostics are cargo examples (examples/).
//!
//! This file parses the command line (cli.rs) and hands it to the switcher (wiring/run_switcher.rs) or `laterna devices`; a show
//! runs in a process of its own, started again when it crashes (process/supervisor/, process/crash_report/).

mod cli;
mod display;
#[cfg(target_os = "macos")]
mod menu;
mod process;
mod shell;
mod window;
mod wiring;

use clap::{CommandFactory, Parser};

use cli::{Cli, Command};
use process::{crash_report, supervisor};
use wiring::run_switcher::{self, measure_settings};
use wiring::devices;

fn main() {
    let cli = Cli::parse();
    if supervisor::wanted(&cli) {
        if let Some(code) = supervisor::run() {
            std::process::exit(code);
        }
    }
    crash_report::install();
    let result = match cli.command {
        Some(Command::Measure(m)) => {
            let settings = measure_settings(m.each, m.only, m.out);
            run_switcher::run(m.show, &m.switcher, Some(settings))
        }
        Some(Command::Devices(d)) => devices::devices(&d),
        None => match cli.show {
            Some(show) => run_switcher::run(show, &cli.switcher, None),
            None => {
                let _ = Cli::command().print_help();
                std::process::exit(2);
            }
        },
    };
    if let Err(e) = result {
        eprintln!("error: {}", e);
        std::process::exit(1);
    }
}
