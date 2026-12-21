//! laterna (Laterna Live): live video and shader player; runs cables patches, ISF and Shadertoy shaders without a
//! browser or JavaScript engine. `laterna --help` lists the commands; renders for conformance, thumbnails and stills
//! are made by the laterna-render binary (player/dev/laterna-render), diagnostics are cargo examples (examples/).
//!
//! This file parses the command line (cli.rs) and hands it to the switcher (run_switcher.rs) or `laterna devices`; a show
//! runs in a process of its own, started again when it crashes (supervisor/, crash_report/).

mod audio_gains;
mod beat_listener;
mod cli;
mod crash_report;
mod decklink;
mod devices;
mod display;
mod laterna_render;
mod logger;
#[cfg(target_os = "macos")]
mod menu;
mod outputs;
mod paths;
mod renders;
mod restart;
mod run_switcher;
mod setup_folder;
mod shell;
mod show_folder;
mod source_kinds;
mod source_loader;
mod stop;
mod supervisor;
mod surfaces;
mod terminal;
mod thumbnails;
mod window;

use clap::{CommandFactory, Parser};

use cli::{Cli, Command};
use run_switcher::measure_settings;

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
