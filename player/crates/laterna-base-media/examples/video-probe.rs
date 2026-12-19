//! video-probe: how a video file decodes and reaches a texture here, three ways: software decoding, GPU decoding
//! copied to memory, GPU decoding drawn without a copy. Per way: which path the frames really took, the time waiting
//! for the decoder and the time drawing (upload + conversion, until the GPU is done) per frame, and a PNG of the
//! middle frame to compare the colours.
//!
//!   cargo run --release -p laterna-base-media --example video-probe -- <video file> [frames, default 120] [PNG folder, default .]

use std::path::Path;
use std::time::{Duration, Instant};

use laterna_base_gl::{OffscreenGlContext, RenderTarget};
use laterna_base_media::png;
use laterna_base_media::video::{Decode, Drawer, Drawn, Video};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(file) = args.first() else {
        eprintln!("usage: video-probe <video file> [frames] [PNG folder]");
        std::process::exit(2);
    };
    let frames: usize = args.get(1).and_then(|n| n.parse().ok()).unwrap_or(120);
    let out = Path::new(args.get(2).map(String::as_str).unwrap_or("."));
    let ways = [("software", Decode::Software), ("gpu-copy", Decode::Hardware { keep_on_gpu: false }), ("gpu-zero-copy", Decode::Hardware { keep_on_gpu: true })];
    for (name, decode) in ways {
        match probe(Path::new(file), frames, decode, &out.join(format!("video-probe-{name}.png"))) {
            Ok(report) => println!("{name:>14}: {report}"),
            Err(e) => println!("{name:>14}: failed: {e}"),
        }
    }
}

fn probe(file: &Path, frames: usize, decode: Decode, png_path: &Path) -> Result<String, String> {
    let mut video = Video::open(file, false, decode)?;
    let (w, h) = (video.width, video.height);
    let ctx = OffscreenGlContext::new(w as i32, h as i32)?;
    let g = &ctx.gl;
    let target = RenderTarget::new(g, w as i32, h as i32)?;
    let mut drawer = Drawer::new(g);
    if matches!(decode, Decode::Hardware { keep_on_gpu: true }) && !drawer.zero_copy() {
        println!("  (this GL cannot bind decoder memory: GPU frames are copied when drawn)");
    }
    let (mut waited, mut drawn) = (Duration::ZERO, Duration::ZERO);
    let (mut count, mut on_gpu, mut zero_copy) = (0, 0, 0);
    let mut t = 0.0;
    let mut last = f64::NEG_INFINITY;
    while count < frames {
        let start = Instant::now();
        let Some(frame) = video.frame_at(t) else { break };
        if frame.time <= last {
            if video.at_end() {
                break;
            }
            t += 1.0 / 240.0;
            continue;
        }
        waited += start.elapsed();
        last = frame.time;
        let start = Instant::now();
        let how = drawer.draw(&frame.picture, target.texture, true)?;
        unsafe { (g.Finish)() };
        drawn += start.elapsed();
        on_gpu += frame.picture.decoded_on_gpu() as usize;
        zero_copy += (how == Drawn::ZeroCopy) as usize;
        count += 1;
        if count == frames / 2 || count == 1 {
            std::fs::write(png_path, png::encode_rgba(w as u32, h as u32, &ctx.read_rgba_from(target.fbo))).map_err(|e| e.to_string())?;
        }
        t = frame.time + 1.0 / 240.0;
    }
    drop(drawer);
    target.delete(g);
    if count == 0 {
        return Err("no frames".into());
    }
    let ms = |d: Duration| d.as_secs_f64() * 1000.0 / count as f64;
    Ok(format!(
        "{count} frames {w}×{h}, decoded on the GPU {on_gpu}, drawn without a copy {zero_copy}; per frame: waiting for the decoder {:.2} ms, drawing {:.2} ms; {}",
        ms(waited),
        ms(drawn),
        png_path.display()
    ))
}
