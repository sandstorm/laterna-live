//! laterna (Laterna Live): live video and shader player; runs cables patches, ISF and Shadertoy shaders without a
//! browser or JavaScript engine. `laterna --help` lists the commands; renders for conformance, thumbnails and stills
//! are made by the laterna-render binary (player/dev/laterna-render), diagnostics are cargo examples (examples/).
//!
//! This file parses the command line (cli.rs) and hands it to the switcher (run_switcher.rs) or `laterna devices`.

#[cfg(feature = "live")]
mod beat_listener;
mod cli;
mod decklink;
mod devices;
mod display;
#[cfg(feature = "live")]
mod logger;
#[cfg(feature = "live")]
mod outputs;
mod paths;
mod png_sequence;
#[cfg(feature = "live")]
mod restart;
mod run_switcher;
#[cfg(feature = "live")]
mod shell;
#[cfg(feature = "live")]
mod show_folder;
mod source_kinds;
#[cfg(feature = "live")]
mod source_loader;
mod stop;
#[cfg(feature = "live")]
mod surfaces;
#[cfg(feature = "live")]
mod thumbnails;
mod window;

use clap::{CommandFactory, Parser};

use cli::{Cli, Command};
use run_switcher::{measure_settings, ShowDir};

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Some(Command::Measure(m)) => {
            let settings = measure_settings(m.each, m.only, m.out);
            run_switcher::run(ShowDir::Show(m.show), &m.switcher, Some(settings))
        }
        Some(Command::Devices(d)) => devices::devices(&d),
        None => match cli.show {
            Some(show) => run_switcher::run(ShowDir::Show(show), &cli.switcher, None),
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
