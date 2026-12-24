//! One patch's picture, rendered by laterna-render in a process of its own (laterna_render.rs).

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::picture::{contrast, small, Picture};
use crate::laterna_render::render;

/// a render that takes longer is ended
const AT_MOST: Duration = Duration::from_secs(90);
/// at 60 a second: the clearest of them is taken (some patches fade in, some flash)
const FRAMES: [u32; 3] = [40, 90, 200];

/// How a shot shares the GPU with the show.
#[derive(Clone, Copy)]
pub enum Pace {
    /// a pause after each frame (laterna-render's --pace, ms): the show comes first
    Gentle(u32),
    /// as fast as it renders (somebody asked for it)
    Full,
}

/// The patch's picture as a PNG.
pub fn shot(exe: &Path, patch: &Path, (w, h): (i32, i32), pace: Pace, stop: &AtomicBool) -> Result<Vec<u8>, String> {
    // (more than picture::WIDTH: fine lines stay)
    let part = (w / 480).max(1);
    let frames = FRAMES.map(|f| f.to_string()).join(",");
    let pace = match pace {
        Pace::Gentle(ms) => ms,
        Pace::Full => 0,
    };
    let args = ["--seed", "7", "--frames", &frames, "--width", &(w / part).to_string(), "--height", &(h / part).to_string(), "--pace", &pace.to_string()];
    let mut args: Vec<_> = args.into_iter().map(Into::into).collect();
    args.extend(["--patch".into(), patch.into()]);
    let (rendered, ended) = render(exe, &args, AT_MOST, stop);
    let pictures: Vec<Picture> = FRAMES.iter().filter_map(|&f| rendered.rgba(f)).map(|image| small(image.width, image.height, &image.data)).collect();
    // (too slow for all of them: what there is)
    let best = pictures.into_iter().map(|p| (contrast(&p), p)).max_by(|a, b| a.0.total_cmp(&b.0));
    match (best, ended) {
        (Some((c, p)), _) if c > 2.0 => Ok(laterna_base_media::png::encode_rgba(p.0, p.1, &p.2)),
        (_, Err(why)) => Err(why),
        _ => Err("black".into()),
    }
}
