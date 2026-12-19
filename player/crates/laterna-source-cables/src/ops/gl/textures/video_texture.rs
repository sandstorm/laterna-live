//! Ops.Gl.Textures.VideoTexture_v4: a video file as a texture (decoding: laterna_base_media::video, FFmpeg).
//!
//! The browser plays the <video> element on the wall clock once it can; here the video runs on the patch clock
//! (`Engine::now`, the same clock as the patch's timers and animations), from when `play` turned on, at `speed`,
//! from `set time`. So renders are exact, and a patch loaded again starts it again. While paused it shows the frame at
//! the paused time (the browser shows nothing until the video has played once). Audio is not played (the op's
//! default is muted). Live (`Engine::hardware_video`) the GPU decodes where it can; a clip opened while the patch
//! loaded is opened again for that on the first live frame.

use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::gl::textures::texture::resolve_asset;
use crate::texture::{Filter, PixelFormat, Texture, Wrap};
use laterna_base_media::video::{Decode, Drawer, Video};
use std::rc::Rc;

pub struct VideoTexture {
    exec: PortId,
    file: PortId,
    play: PortId,
    looping: PortId,
    filter: PortId,
    wrap: PortId,
    flip: PortId,
    speed: PortId,
    time: PortId,
    rewind: PortId,
    next: PortId,
    out: PortId,
    duration: PortId,
    progress: PortId,
    current: PortId,
    playing: PortId,
    can_play: PortId,
    ended: PortId,
    updated: PortId,
    width: PortId,
    height: PortId,
    aspect: PortId,
    has_error: PortId,
    error: PortId,
    video: Option<Video>,
    loaded_file: Option<(String, bool, Decode)>,
    /// draws the video's pictures into `tex`
    drawer: Option<Drawer>,
    tex: Option<Rc<Texture>>,
    /// the video's time at `started` (patch clock); while paused, the time shown
    base: f64,
    started: Option<f64>,
    /// the speed since `started`
    rate: f64,
    /// (seek generation, frame time) of the uploaded frame
    shown: Option<f64>,
    ended_fired: bool,
    ready: bool,
}

pub fn video_texture_v4(b: &mut Builder) -> Box<dyn Op> {
    let exec = b.in_trigger("Update");
    let file = b.in_string("file", "");
    let play = b.in_bool("play", false);
    let looping = b.in_bool("loop", true);
    b.in_float("Volume", 1.0);
    b.in_bool("mute", true);
    let filter = b.in_string("Filter", "linear");
    let wrap = b.in_string("Wrap", "clamp to edge");
    let flip = b.in_bool("flip", true);
    let speed = b.in_float("speed", 1.0);
    let time = b.in_float("set time", 0.0);
    let rewind = b.in_trigger("Rewind");
    b.in_bool("Preload", true);
    b.in_bool("Show Interaction needed Button", true);
    let op = VideoTexture {
        exec, file, play, looping, filter, wrap, flip, speed, time, rewind,
        next: b.out_trigger("Next"),
        out: b.out_texture("texture"),
        duration: b.out_number("duration"),
        progress: b.out_number("progress"),
        current: {
            b.out_number("Interaction Needed");
            b.out_number("CurrentTime")
        },
        playing: {
            b.out_number("Loading");
            b.out_number("Playing")
        },
        can_play: b.out_number("Can Play Through"),
        ended: b.out_trigger("Ended"),
        updated: b.out_trigger("Texture Updated"),
        width: b.out_number("Width"),
        height: b.out_number("Height"),
        aspect: b.out_number("Aspect Ratio"),
        has_error: b.out_number("Has Error"),
        error: b.out_string("Error Message"),
        video: None,
        loaded_file: None,
        drawer: None,
        tex: None,
        base: 0.0,
        started: None,
        rate: 1.0,
        shown: None,
        ended_fired: false,
        ready: false,
    };
    let empty = b.e.cgl.empty_texture();
    b.e.set_texture(op.out, Some(empty));
    Box::new(op)
}

impl VideoTexture {
    fn open(&mut self, e: &mut Engine) {
        let name = e.get(self.file).as_str();
        let looping = e.bool(self.looping);
        let drawer = self.drawer.get_or_insert_with(|| Drawer::new(&e.cgl.gl));
        let decode = if e.hardware_video { Decode::Hardware { keep_on_gpu: drawer.zero_copy() } } else { Decode::Software };
        if self.loaded_file.as_ref() == Some(&(name.clone(), looping, decode)) {
            return;
        }
        self.loaded_file = Some((name.clone(), looping, decode));
        self.video = None;
        self.shown = None;
        e.set_num(self.has_error, 0.0);
        e.set(self.error, Value::Str("".into()));
        e.set_num(self.can_play, 0.0);
        if name.len() <= 1 {
            return;
        }
        let opened = resolve_asset(e, &name).ok_or_else(|| format!("file not found: {}", name)).and_then(|p| Video::open(&p, looping, decode));
        match opened {
            Ok(v) => {
                e.set_num(self.duration, v.duration);
                e.set_num(self.can_play, 1.0);
                self.video = Some(v);
            }
            Err(err) => {
                e.log.push(format!("video {}: {}", name, err));
                e.set_num(self.has_error, 1.0);
                e.set(self.error, Value::Str(err.into()));
            }
        }
    }

    /// the video's time now (unwrapped while looping)
    fn video_time(&self, e: &Engine) -> f64 {
        match self.started {
            Some(s) => self.base + (e.now - s) * self.rate,
            None => self.base,
        }
    }

    /// keep the time where it is and count on from now (speed changed, paused, played)
    fn rebase(&mut self, e: &Engine) {
        self.base = self.video_time(e);
        self.started = e.bool(self.play).then_some(e.now);
        self.rate = e.num(self.speed);
    }

    fn update(&mut self, e: &mut Engine) {
        self.open(e);
        let mut t = self.video_time(e);
        let Some(video) = self.video.as_mut() else {
            if self.tex.take().is_some() || e.get(self.file).as_str().len() <= 1 {
                let empty = e.cgl.empty_texture();
                e.set_texture(self.out, Some(empty));
            }
            return;
        };
        let looping = e.bool(self.looping);
        let d = video.duration;
        if !looping && d > 0.0 && t >= d {
            t = d;
        }
        let at_end_before = video.at_end();
        let (w, h) = (video.width, video.height);
        let Some(frame) = video.frame_at(t) else {
            return;
        };
        let fresh = self.shown != Some(frame.time);
        if fresh {
            let tex = match &self.tex {
                Some(tex) if tex.width == w as i32 && tex.height == h as i32 => tex.clone(),
                _ => {
                    let filter = if e.get(self.filter).as_str() == "nearest" { Filter::Nearest } else { Filter::Linear };
                    let wrap = match e.get(self.wrap).as_str().as_str() {
                        "repeat" => Wrap::Repeat,
                        "mirrored repeat" => Wrap::MirroredRepeat,
                        _ => Wrap::ClampToEdge,
                    };
                    let tex = Texture::new(&e.cgl.gl, w as i32, h as i32, filter, wrap, PixelFormat::Rgba8, None);
                    self.tex = Some(tex.clone());
                    tex
                }
            };
            let drawer = self.drawer.get_or_insert_with(|| Drawer::new(&e.cgl.gl));
            if let Err(err) = drawer.draw(&frame.picture, tex.tex, e.bool(self.flip)) {
                e.log.push(format!("video: {}", err));
            }
            self.shown = Some(frame.time);
        }
        e.set_num(self.width, w as f64);
        e.set_num(self.height, h as f64);
        e.set_num(self.aspect, w as f64 / h as f64);
        let shown_t = if looping && d > 0.0 { t.rem_euclid(d) } else { t };
        e.set_num(self.current, shown_t);
        if d > 0.0 {
            e.set_num(self.progress, shown_t / d);
        }
        if fresh {
            let tex = self.tex.clone();
            e.set_texture(self.out, tex);
            e.trigger(self.updated);
        }
        // the end of a clip that does not loop: "ended" once, then paused there
        let ended = !looping && d > 0.0 && t >= d && (video.at_end() || at_end_before);
        if ended && !self.ended_fired {
            self.ended_fired = true;
            e.trigger(self.ended);
        }
    }
}

impl Op for VideoTexture {
    fn patch_loaded(&mut self, e: &mut Engine) {
        self.ready = true;
        self.base = e.num(self.time);
        self.started = e.bool(self.play).then_some(e.now);
        self.rate = e.num(self.speed);
        self.open(e);
    }
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if !self.ready {
            return;
        }
        if p == self.play {
            if e.bool(self.play) {
                // play: from "set time"
                self.base = e.num(self.time);
                self.started = Some(e.now);
                self.rate = e.num(self.speed);
                self.ended_fired = false;
            } else {
                self.rebase(e);
            }
        } else if p == self.time {
            self.base = e.num(self.time);
            self.started = e.bool(self.play).then_some(e.now);
            self.ended_fired = false;
        } else if p == self.speed {
            // the time so far ran at the old speed: count on from here at the new one
            self.rebase(e);
        } else if p == self.filter || p == self.wrap {
            self.tex = None;
            self.shown = None;
        } else if p == self.flip {
            self.shown = None;
        } else if p == self.file || p == self.looping {
            self.open(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.rewind {
            self.base = 0.0;
            self.started = e.bool(self.play).then_some(e.now);
            self.ended_fired = false;
            let empty = e.cgl.empty_texture();
            e.set_texture(self.out, Some(empty));
            self.shown = None;
            return;
        }
        if p != self.exec {
            return;
        }
        self.update(e);
        let playing = self.started.is_some() && self.video.is_some() && !self.ended_fired;
        e.set_num(self.playing, playing as u8 as f64);
        e.trigger(self.next);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Textures.VideoTexture_v4", video_texture_v4);
}
