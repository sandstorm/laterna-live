# laterna-base-media

**Pictures and sound in and out: image files, PNG, a pixel font, live audio input, video files.**

Base: for any audio / video program; it knows nothing of shows or patches. Images decode the way Chrome decodes
them, so a patch looks the same as in the browser.

## Pictures and sound, briefly

A **picture** here is always RGBA8: 4 bytes per pixel (red, green, blue, alpha, each 0..255), row after row, the
top row first. Alpha is straight (not multiplied into the colours).

```
Rgba { width: 3, height: 2, data }        data: Vec<u8>, 3 × 2 × 4 = 24 bytes
┌───────┬───────┬───────┐
│ red   │ green │ blue  │   row 0: [255,0,0,255,  0,255,0,255,  0,0,255,255,
├───────┼───────┼───────┤
│ black │ white │ clear │   row 1:   0,0,0,255,  255,255,255,255,  0,0,0,0 ]
└───────┴───────┴───────┘
```

```rust
use laterna_base_media::image::Rgba;

let picture = Rgba {
    width: 3,
    height: 2,
    data: vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 0],
};
```

**Sound** is samples: numbers between -1.0 and 1.0, e.g. 48,000 per second, mono (see `laterna-algo-beat`'s README
for a picture). A **video** is a picture per moment in time.

In Laterna Live, patches load their textures with `image::decode` and their sound with `audio::input`
(`laterna-content-cables`, `laterna-content-isf`), the switcher's beat thread (`player/src/live/beat.rs`) reads the
audio input, and frames and thumbnails are saved with `png::encode_rgba`.

## Core Idea: four separate tools

They share nothing; use the one you need.

```
 image  file bytes (PNG / JPEG / WebP) ──► image::decode ──► Rgba { width, height, data }   (ICC profile → sRGB)
 png    RGBA bytes ──► png::encode_rgba ──► PNG file bytes
 font   "TEXT" ──► pixelfont::text ──► drawn into your RGBA bytes (5×7 pixels a letter, scaled to fit a box)

 audio  sound card ──► (a thread per device, mono, the last 32768 samples) ──► AudioIn ──► latest(n) / since(&mut seen)
                       opened once, shared by every reader; reopened when it comes back

 video  file ──► Video::open ──► (a decoder thread, frames ahead) ──► frame_at(t) ──► Frame { time, rgba }
```

## Pictures: `image`, `png`, `pixelfont`

```rust
use laterna_base_media::{image, pixelfont, png};

let bytes: Vec<u8> = std::fs::read("photo.jpg")?;            // what it is comes from the bytes, not the name
let mut photo = image::decode(&bytes)?;                       // Result<Rgba, String>
let (w, h) = (photo.width as usize, photo.height as usize);
pixelfont::text(&mut photo.data, w, "CAM 1", 0, 0, w, h / 4, [255, 255, 255, 255]); // white, in the top quarter
let file: Vec<u8> = png::encode_rgba(photo.width, photo.height, &photo.data);
```

## Sound: `audio`

Input: which device. Devices open only in a live program (`audio::LIVE`); otherwise `input` gives `None` and readers
analyse silence (renders must be repeatable).

```rust
use laterna_base_media::audio;

audio::LIVE.store(true, std::sync::atomic::Ordering::Relaxed); // once at startup (the switcher does)
for (name, channels) in audio::devices() {
    println!("{name}: {channels} channels");
}
let mic = audio::input("Default"); // Option<Arc<AudioIn>>: a device whose name contains this, else the system's
```

Output: mono samples, read whenever you like, from any thread.

```rust
if let Some(mic) = &mic {
    let rate: f64 = mic.sample_rate();       // e.g. 48000.0
    let window: Vec<f32> = mic.latest(2048); // the newest 2048, oldest first (zeros before enough came)
    let mut seen = mic.delivered();           // a position in the stream…
    let fresh: Vec<f32> = mic.since(&mut seen); // …and only what came after it (moves `seen` on)
}
```

`audio::select(Some("USB:1,2"))` makes every reader hear that device (channels 1 and 2) from then on;
`audio::set_level(x)` scales what `latest` gives on the calling thread.

## Video: `video` (feature `video`)

```rust
use laterna_base_media::video::Video;

let mut clip = Video::open(std::path::Path::new("loop.mov"), true)?; // looping
println!("{}×{}, {:.1} s", clip.width, clip.height, clip.duration);  // known at once
if let Some(frame) = clip.frame_at(2.5) {                           // blocks until that frame is decoded
    println!("frame of {:.2} s: {} bytes of RGBA", frame.time, frame.rgba.len());
}
```

Times keep running when it loops (the second pass of a 2 s clip is 2..4 s); a time back, or more than 2 s ahead,
seeks. Alpha (ProRes 4444, VP9) is kept.

## Example: a level meter from the live input

```rust
use laterna_base_media::{audio, pixelfont, png};

audio::LIVE.store(true, std::sync::atomic::Ordering::Relaxed);
let Some(mic) = audio::input("Default") else { return Err("no audio input".into()) };
// the last 50 ms of sound: how loud was it at most?
let n = (mic.sample_rate() * 0.05) as usize;
let peak = mic.latest(n).iter().fold(0.0f32, |m, s| m.max(s.abs())); // 0..1
// draw it: a bar as wide as the peak, and the number as text, on a black 200 × 40 picture
let (w, h) = (200usize, 40usize);
let mut px = [0u8, 0, 0, 255].repeat(w * h);
for y in 30..h {
    for x in 0..(peak * w as f32) as usize {
        px[(y * w + x) * 4..][..4].copy_from_slice(&[0, 255, 0, 255]);
    }
}
pixelfont::text(&mut px, w, &format!("{:.2}", peak), 0, 0, w, 28, [255, 255, 255, 255]);
std::fs::write("level.png", png::encode_rgba(w as u32, h as u32, &px))?;
```

Feature `video` (default) links the system's FFmpeg (`brew install ffmpeg`; Linux: the `libav*-dev` packages).
Errors are `Result<_, String>`, readable for the log.
