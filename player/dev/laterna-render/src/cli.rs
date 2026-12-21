//! The command line: `render`, `bench`, `list-ops`; the flags as the conformance harness passes them.

use clap::{Args, Parser, Subcommand};

#[derive(Parser)]
#[command(name = "laterna-render", version, about = "Frames of a patch or shader as PNG on the protocol clock, frame times, the ported ops (docs/protocol.md)")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// The ported ops as a JSON array of names.
    ListOps,
    /// Frames as frame_NNNN.png plus report.json; frame k runs at 10 s + k/60 s.
    Render(RenderArgs),
    /// Renders frames as fast as possible and writes per-frame timings as JSON.
    Bench(BenchArgs),
}

#[derive(Args)]
pub struct RenderArgs {
    /// patch.json, an ISF .fs or a Shadertoy image.glsl
    #[arg(long)]
    pub patch: String,
    /// folder for frame_NNNN.png and report.json
    #[arg(long)]
    pub out: String,
    #[arg(long, default_value_t = 640)]
    pub width: i32,
    #[arg(long, default_value_t = 360)]
    pub height: i32,
    /// "1,30,60" or "1-180" (inclusive) or both
    #[arg(long, default_value = "1,30,60,120")]
    pub frames: String,
    /// folder the patch's files resolve against (default: the patch file's folder)
    #[arg(long)]
    pub assets: Option<String>,
    /// frames the reference ran at t=0 while its loading looked stalled (meta.json loadFrames)
    #[arg(long, default_value_t = 0)]
    pub load_frames: u64,
    /// run the ops, skip the draw calls
    #[arg(long)]
    pub no_draw: bool,
    /// Math.random seed (default: the protocol's fixed one)
    #[arg(long)]
    pub seed: Option<u32>,
    /// a shader's controls before the first frame: '{"name": value}'
    #[arg(long)]
    pub params: Option<String>,
    /// a pause after each frame of at least this many ms and five times the frame's time (the GPU stays free for a show)
    #[arg(long, default_value_t = 0)]
    pub pace: u64,
    #[command(flatten)]
    pub hearing: Hearing,
}

/// What the scene hears (default: silence).
#[derive(Args, Default)]
pub struct Hearing {
    /// a sound file the scene hears as its sound input, frame k the file at k/60 s
    #[arg(long)]
    pub sound: Option<String>,
    /// where in the sound file frame 0 is, in seconds (past a quiet intro)
    #[arg(long, default_value_t = 0.0)]
    pub sound_start: f64,
    /// how strongly the scene hears it (its "audio" fader: 1 as it is, 0 silence)
    #[arg(long, default_value_t = 1.0)]
    pub audio_level: f32,
    /// spectrums follow the sound as live: "attack,release" in seconds (the show's default: 0.01,0.25)
    #[arg(long)]
    pub sound_follow: Option<String>,
}

#[derive(Args)]
pub struct BenchArgs {
    #[arg(long)]
    pub patch: String,
    /// the JSON file to write
    #[arg(long)]
    pub out: String,
    #[arg(long, default_value_t = 640)]
    pub width: i32,
    #[arg(long, default_value_t = 360)]
    pub height: i32,
    /// frames measured
    #[arg(long, default_value_t = 600)]
    pub frames: u64,
    /// frames run before measuring
    #[arg(long, default_value_t = 60)]
    pub warmup: u64,
    #[arg(long)]
    pub assets: Option<String>,
    #[arg(long)]
    pub no_draw: bool,
    #[command(flatten)]
    pub hearing: Hearing,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_as_the_harness_passes_them() {
        let c = Cli::try_parse_from(["laterna-render", "render", "--patch", "a", "--out", "o", "--width", "1", "--height", "1", "--frames", "1", "--params", "{}", "--no-draw"]).unwrap();
        let Command::Render(r) = c.command else { panic!() };
        assert_eq!((r.width, r.no_draw, r.params.as_deref(), r.pace), (1, true, Some("{}"), 0));
        assert!(Cli::try_parse_from(["laterna-render", "render", "--patch", "a", "--out", "o", "--fullscreen"]).is_err(), "unknown flags are errors");
        assert!(Cli::try_parse_from(["laterna-render", "bench", "--patch", "a", "--out", "o.json", "--frames", "10", "--warmup", "2", "--no-draw"]).is_ok());
        let c = Cli::try_parse_from(["laterna-render", "render", "--patch", "a", "--out", "o", "--sound", "s.wav", "--audio-level", "0.5", "--sound-follow", "0.01,0.25"]).unwrap();
        let Command::Render(r) = c.command else { panic!() };
        assert_eq!((r.hearing.sound.as_deref(), r.hearing.audio_level, r.hearing.sound_follow.as_deref()), (Some("s.wav"), 0.5, Some("0.01,0.25")));
    }
}
