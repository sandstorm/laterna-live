# laterna-base-media

**Pictures and sound in and out: image files, PNG, a pixel font, live audio input, sound files, sound output, video files.**

Base: for any audio / video program. Images decode the way Chrome decodes them, so a picture looks the same as in a
browser.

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

**Sound** is samples: numbers between -1.0 and 1.0, e.g. 48,000 per second, mono (see `laterna-algo-audio-levels`'s README
for a picture). A **video** is a picture per moment in time.

## Core Idea: four separate tools

They share nothing; use the one you need.

```
 image  file bytes (PNG / JPEG / WebP) ──► image::decode ──► Rgba { width, height, data }   (ICC profile → sRGB)
 png    RGBA bytes ──► png::encode_rgba ──► PNG file bytes
 font   "TEXT" ──► pixelfont::text ──► drawn into your RGBA bytes (5×7 pixels a letter, scaled to fit a box)

 audio  sound card ──► (callback: mono mix ──► wait-free ring) ──► the last 32768 samples ──► AudioIn ──► latest(n) / since(seen)
                       one stream per device, shared by every reader; reopened when it comes back (by its id)

 video  file ──► Video::open(…, Decode) ──► (a decoder thread, frames ahead) ──► frame_at(t) ──► Frame { time, picture }
                                                                                          │
        Picture::Memory (YUV planes, or RGBA)  /  Picture::Gpu (in the GPU decoder's memory) ◄┘
                                                    │
                                         Drawer::draw ──► your RGBA8 texture (a shader converts YUV → RGB)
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

Input: which device. `input` opens it; a program that must be repeatable (a render) does not ask, and analyses
silence.

```rust
use laterna_base_media::audio;

for (name, channels) in audio::devices() {
    println!("{name}: {channels} channels");
}
let mic = audio::input("Default"); // Option<Arc<AudioIn>>: a device whose name contains this, else the system's
```

Output: mono samples, read whenever you like, from any thread.

```rust
if let Some(mic) = &mic {
    let rate: f64 = mic.sample_rate();                    // e.g. 48000.0
    let window: Vec<f32> = mic.latest(2048);              // the newest 2048, oldest first (zeros before enough came)
    let seen: u64 = mic.delivered();                      // a position in the stream…
    let (fresh, next): (Vec<f32>, u64) = mic.since(seen); // …only what came after it, and the position for next time
}
```

`audio::select(Some("USB:1,2"))` makes every reader hear that device (channels 1 and 2) from then on. The samples
are as the device delivered them; a reader that wants them louder or softer scales them itself.

### Sound files and sound out

A song is decoded whole (`SoundFile`: wav, aiff, mp3, flac, m4a, ogg; as many channels as it has). A `Speaker` is an open
output device with all its channels: whoever plays keeps a little queued and knows when a frame written now is heard.

```rust
use laterna_base_media::audio::{SoundFile, Speakers, SystemSpeakers};

let song = SoundFile::read(Path::new("song.mp3"))?;             // rate(), channels(), samples(), peaks(50) for a waveform
let mut speaker = SystemSpeakers.open("Fireface", 3)?;          // "": the system's output; at least 3 channels if it can
while speaker.queued() < 0.06 {
    speaker.write(&next_frames);                                // frame after frame, speaker.channels() samples each
}
let heard_in: f64 = speaker.ahead();                            // seconds until the next frame written is heard
```

`Loudness::of(&song)` measures a whole song: its integrated loudness (EBU R128, crate `ebur128`) and its peak.

`failed()` says that the device is gone; open it again then. Tests give a `Speakers` of their own.

## Video: `video` (feature `video`)

A video frame comes out of the decoder as **planes**, not RGBA: Y (brightness) at full size, U and V (colour) often at
half width and height (4:2:0), sometimes A (alpha). The numbers mean colours through a matrix (BT.601 or BT.709) and a
range (Y 16..235, or the full 0..255).

```
Y  ████████  w × h          U ████  w/2 × h/2      V ████  w/2 × h/2      (NV12: U and V interleaved in one plane)
   ████████                   ████                   ████
```

Input: the file, whether it loops, and where it decodes. `Decode::Software` gives the same frames on every machine
(renders); `Decode::Hardware` uses the GPU's decoder (VideoToolbox on macOS, VAAPI on Linux) where it has the codec,
else software. `keep_on_gpu` leaves the frames in the decoder's memory, for a `Drawer` that can bind it
(`Drawer::zero_copy`: IOSurfaces on ANGLE, dma-bufs on Linux EGL).

```rust
use laterna_base_gl::{OffscreenGlContext, RenderTarget};
use laterna_base_media::video::{Decode, Drawer, Video};

let ctx = OffscreenGlContext::new(1920, 1080)?;                      // GL, current on this thread
let mut drawer = Drawer::new(&ctx.gl);
let decode = Decode::Hardware { keep_on_gpu: drawer.zero_copy() };   // or Decode::Software
let mut clip = Video::open(std::path::Path::new("loop.mov"), true, decode)?; // looping
println!("{}×{}, {:.1} s", clip.width, clip.height, clip.duration);  // known at once
```

Output: the frame showing at a time, and its picture drawn into an RGBA8 texture of the video's size.

```rust
let target = RenderTarget::new(&ctx.gl, clip.width as i32, clip.height as i32)?; // an RGBA8 texture to draw into
if let Some(frame) = clip.frame_at(2.5) {                // blocks until that frame is decoded
    // flip: the top row at the texture's last row (the GL way up)
    let drawn = drawer.draw(&frame.picture, target.texture, true)?; // Drawn::Uploaded or Drawn::ZeroCopy
    println!("frame of {:.2} s, decoded on the GPU: {}, {drawn:?}", frame.time, frame.picture.decoded_on_gpu());
}
```

Times keep running when it loops (the second pass of a 2 s clip is 2..4 s); a time back, or more than 2 s ahead,
seeks. Alpha (ProRes 4444, VP9 through libvpx) is kept. The shader's RGBA is within 1 of swscale's; formats it does
not read (packed 4:2:2, palettes) go through swscale. `examples/video-probe.rs`: which path a file takes, and how long.

## Example: a level meter from the live input

```rust
use laterna_base_media::{audio, pixelfont, png};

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
Sound goes through cpal's default host: CoreAudio on macOS, ALSA on Linux (PipeWire and PulseAudio take ALSA clients).
Homebrew's FFmpeg is GPL (x264, x265); a build that ships should link an LGPL FFmpeg (no `--enable-gpl`): decoding
needs none of the GPL parts.
Errors are `Result<_, String>`, readable for the log.
