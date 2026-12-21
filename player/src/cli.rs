//! The command line: the show folder and the switcher's flags, `laterna measure`, `laterna devices`.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use laterna_core::show::config::Reference;
use laterna_core::show::settings::{EditorReload, TransitionRate};
use laterna_core::FrameRate;
use laterna_core::show::automix::{Gap, Take};

#[derive(Parser)]
#[command(name = "laterna", version, args_conflicts_with_subcommands = true)]
#[command(about = "Laterna Live: the live switcher for cables patches, ISF and Shadertoy shaders (ATEM-style PVW / PGM, CUT, AUTO, FTB; web control page + multiview window)")]
#[command(after_help = "Put the show folder first: `laterna shows/x --web 8600`. Renders: laterna-render.")]
pub struct Cli {
    /// the show: a folder with show.json (its MEs and outputs), or a folder with one subfolder per patch (one ME)
    pub show: Option<PathBuf>,
    #[command(flatten)]
    pub switcher: SwitcherArgs,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Every patch of a show on air in turn (on the show's real outputs), then a table, the worst first
    Measure(MeasureArgs),
    /// What is connected: DeckLink devices and their modes, Syphon servers, audio inputs
    Devices(DevicesArgs),
}

/// The switcher's settings. Output flags (--width … --decklink) apply to a folder without show.json (show.json has
/// them per ME).
#[derive(Args)]
pub struct SwitcherArgs {
    /// the control page on [host:]port (default 0.0.0.0:8600)
    #[arg(long, value_name = "[HOST:]PORT", num_args = 0..=1, default_missing_value = "")]
    pub web: Option<String>,
    /// no control page (and no editor)
    #[arg(long)]
    pub no_web: bool,
    /// the control page's PIN, remembered for later starts (default: the remembered one, or a random one)
    #[arg(long)]
    pub pin: Option<String>,
    /// no editor links on the page
    #[arg(long)]
    pub no_edit: bool,
    /// a scene saved in the editor reloads on preview only, or on program too
    #[arg(long, value_name = "preview|program", default_value = "program", value_parser = editor_reload)]
    pub editor_reload: EditorReload,
    /// the multiview's window is not kept afloat (a folder without show.json; else its "keepAfloat")
    #[arg(long)]
    pub no_always_on_top: bool,
    /// start black, with nothing selected (default: what was on air when the show last ran)
    #[arg(long)]
    pub fresh: bool,
    /// how long an AUTO, an FTB or a DSK's fade takes, in seconds
    #[arg(long, value_name = "SECONDS", default_value = "1")]
    pub transition_rate: TransitionRate,
    /// every scene holds its first frame on preview and starts from it when taken (default: keys only)
    #[arg(long)]
    pub auto_restart: bool,
    /// what drives the show clock: internal, or an ME's name (default: show.json "reference", else the ME with a DeckLink output)
    #[arg(long, value_name = "internal|ME", value_parser = |s: &str| Ok::<_, String>(Reference::parse(s)))]
    pub reference: Option<Reference>,
    /// live audio input for the WebAudio ops: <device name part>[:<channels>] or default (laterna devices audio)
    #[arg(long, value_name = "SPEC")]
    pub audio_in: Option<String>,
    /// Math.random seed (default: from the clock, as a browser)
    #[arg(long)]
    pub seed: Option<u32>,
    /// open an output window at start (else O opens it)
    #[arg(long)]
    pub output_window: bool,
    /// the output window full screen
    #[arg(long)]
    pub fullscreen: bool,
    /// display index for the output window
    #[arg(long)]
    pub display: Option<usize>,
    /// render width (default 1920, or the DeckLink mode)
    #[arg(long)]
    pub width: Option<i32>,
    /// render height (default 1080, or the DeckLink mode)
    #[arg(long)]
    pub height: Option<i32>,
    /// frame rate: 50, 59.94, 60000/1001 (default 60, or show.json "frameRate")
    #[arg(long)]
    pub fps: Option<FrameRate>,
    /// the ME's downstream keys (DSKs)
    #[arg(long)]
    pub dsks: Option<usize>,
    #[arg(long)]
    pub no_vsync: bool,
    /// publish the program as Syphon server (macOS; default name Laterna)
    #[arg(long, value_name = "NAME", num_args = 0..=1, default_missing_value = "")]
    pub syphon: Option<String>,
    /// <device>:<mode>[:fill|key|fillkey|internal][:psf], repeatable or separated by commas (laterna devices decklink)
    #[arg(long, value_name = "SPEC")]
    pub decklink: Vec<String>,
    /// frames a DeckLink card holds, 2 to 8 (default 3): fewer, and the picture is out sooner; more, and a slow frame is seen less
    #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
    #[arg(long, value_name = "FRAMES", default_value = "3", hide_default_value = true)]
    pub decklink_frames: laterna_io_decklink::CardFrames,
    /// automix on every ME, the show runs by itself: a take every so many beats (1, 2 or a multiple of 4), or a
    /// random count of them for each take ("2-16")
    #[arg(long, value_name = "BEATS")]
    pub automix: Option<Gap>,
    /// how automix takes: cut, auto (starts on the beat) or random (picked for each take)
    #[arg(long, value_name = "TAKE", default_value = "auto", requires = "automix")]
    pub automix_take: Take,
    /// where P saves a screenshot of the multiview (screenshot_1.png, …)
    #[arg(long, value_name = "DIR", hide = true)]
    pub screenshots: Option<PathBuf>,
    /// test: quit after this long
    #[arg(long, hide = true)]
    pub seconds: Option<f64>,
    /// no windows: outputs only
    #[arg(long)]
    pub headless: bool,
}

#[derive(Args)]
pub struct MeasureArgs {
    /// the show (a folder with show.json, or one subfolder per patch)
    pub show: PathBuf,
    /// seconds each patch is measured (plus about 2 to load and settle)
    #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u64).range(1..))]
    pub each: u64,
    /// only patches whose name contains one of these (separated by commas)
    #[arg(long, value_delimiter = ',')]
    pub only: Vec<String>,
    /// the table goes to this file too
    #[arg(long)]
    pub out: Option<PathBuf>,
    #[command(flatten)]
    pub switcher: SwitcherArgs,
}

#[derive(Args)]
pub struct DevicesArgs {
    /// only this kind
    #[arg(value_enum)]
    pub kind: Option<DeviceKind>,
    /// DeckLink only, for shell completion of --decklink: one "<device>:<mode>" per line (nothing without driver)
    #[arg(long)]
    pub specs: bool,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
pub enum DeviceKind {
    Decklink,
    Syphon,
    Audio,
}


fn editor_reload(s: &str) -> Result<EditorReload, String> {
    match s {
        "preview" => Ok(EditorReload::PreviewOnly),
        "program" => Ok(EditorReload::AlsoProgram),
        _ => Err("preview or program".into()),
    }
}

/// --decklink specs: repeated, or separated by commas.
pub fn decklink_specs(v: &[String]) -> Vec<&str> {
    v.iter().flat_map(|s| s.split(',')).map(|s| s.trim()).filter(|s| !s.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(a: &str) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("laterna").chain(a.split_whitespace()))
    }

    #[test]
    fn unknown_flags_are_errors() {
        assert!(parse("shows/x --fullscreen --display 1").is_ok());
        assert!(parse("play --patch p.json").is_err(), "play is gone");
        assert!(parse("shows/x --fullscren").is_err());
        assert!(parse("shows/x --edit 8600").is_err(), "--web, not --edit");
    }

    #[test]
    fn the_show_and_its_flags() {
        let c = parse("shows/x --web 8600 --pin 1234 --decklink 0:1080p50:fill,1:1080p50:key --decklink 2:1080p50 --syphon --automix 2-16 --automix-take random").unwrap();
        assert!(c.command.is_none());
        assert_eq!(c.show, Some(PathBuf::from("shows/x")));
        let f = &c.switcher;
        assert_eq!((f.web.as_deref(), f.pin.as_deref(), f.syphon.as_deref()), (Some("8600"), Some("1234"), Some("")));
        assert_eq!((f.automix, f.automix_take), (Some("2-16".parse().unwrap()), Take::Random));
        assert_eq!(parse("shows/x --automix 8").unwrap().switcher.automix_take, Take::Auto);
        for wrong in ["shows/x --automix 6", "shows/x --automix 16-2", "shows/x --automix-take cut", "shows/x --demo"] {
            assert!(parse(wrong).is_err(), "{}", wrong);
        }
        assert_eq!(decklink_specs(&f.decklink), vec!["0:1080p50:fill", "1:1080p50:key", "2:1080p50"]);
        assert!(parse("live --show s").is_err(), "live is gone");
        let Some(Command::Measure(m)) = parse("measure tutorial/show --each 5 --only 16i2,16c2 --headless").unwrap().command else { panic!() };
        assert_eq!((m.each, m.only.len(), m.switcher.headless), (5, 2, true));
        assert!(parse("measure s --each 0").is_err());
        assert!(matches!(parse("devices decklink --specs").unwrap().command, Some(Command::Devices(DevicesArgs { kind: Some(DeviceKind::Decklink), specs: true }))));
    }
}
