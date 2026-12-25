//! `Flash`: the delay test's white frames (`OutputCommand::DelayTest`). An output shows one in place of all it shows (keys, the test
//! image) for the one frame of the show clock it is for; a click on the PA is planned for the same frame (`sound/click.rs`).

use laterna_base_gl::{self as gl, Gl, Picture, RenderTarget};
use laterna_show_types::time::ShowSeconds;
use laterna_core::show::routing::route::{Route, Sink};

use crate::clock::FrameRate;

/// The flashes waiting for their frame on this thread's outputs, and the white picture they show.
#[derive(Default)]
pub struct Flash {
    /// an output, and the moment of the frame it is white in
    waiting: Vec<(Sink, ShowSeconds)>,
    /// the outputs white in this frame
    now: Vec<Sink>,
    white: Option<White>,
}

struct White {
    size: (i32, i32),
    target: RenderTarget,
}

impl Flash {
    /// `sink` is white in the frames at `times`; `size`: the pictures' here.
    pub fn add(&mut self, g: &Gl, sink: Sink, times: Vec<ShowSeconds>, size: (i32, i32)) -> Result<(), String> {
        self.waiting.extend(times.into_iter().map(|at| (sink.clone(), at)));
        if self.white.as_ref().is_some_and(|white| white.size != size) {
            self.clear(g);
        }
        if self.white.is_none() {
            let target = RenderTarget::new(g, size.0, size.1)?;
            unsafe {
                (g.BindFramebuffer)(gl::FRAMEBUFFER, target.fbo);
                (g.Disable)(gl::SCISSOR_TEST);
                (g.ClearColor)(1.0, 1.0, 1.0, 1.0);
                (g.Clear)(gl::COLOR_BUFFER_BIT);
                (g.ClearColor)(0.0, 0.0, 0.0, 0.0);
            }
            self.white = Some(White { size, target });
        }
        Ok(())
    }

    /// The frame at `time` begins: the outputs whose flash is in it are white. Past ones are forgotten;
    /// once none waits, the white picture goes.
    pub fn frame(&mut self, g: &Gl, time: ShowSeconds, rate: FrameRate) {
        if self.waiting.is_empty() && self.now.is_empty() {
            return;
        }
        let half = rate.period().as_secs_f64() / 2.0;
        self.now = self.waiting.iter().filter(|(_, at)| is_frame_of(time, *at, half)).map(|(sink, _)| sink.clone()).collect();
        self.waiting.retain(|(_, at)| *at > time + half);
        if self.waiting.is_empty() && self.now.is_empty() {
            self.clear(g);
        }
    }

    /// The white picture, if `route`'s output flashes in this frame: as large as its picture (its section's, else the ME's).
    pub fn of(&self, route: &Route) -> Option<Picture> {
        let white = self.white.as_ref().filter(|_| self.now.iter().any(|sink| sink.is(&route.sink)))?;
        let side = |v: f64, most: i32| (v.round() as i32).clamp(1, most);
        let (w, h) = route.section.map_or(white.size, |section| (side(section.size().0, white.size.0), side(section.size().1, white.size.1)));
        Some(Picture::whole(white.target.fbo, (w, h)))
    }

    pub fn clear(&mut self, g: &Gl) {
        if let Some(white) = self.white.take() {
            white.target.delete(g);
        }
    }
}

/// A flash for `at` is in the frame at `time`: the one nearest to it (`half`: half a frame's seconds).
fn is_frame_of(time: ShowSeconds, at: ShowSeconds, half: f64) -> bool {
    (time - at).abs() < half
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::FrameTime;

    /// Of the frames of a rate, exactly one is that of a flash planned on the same rate, even at 59.94 and far into the show.
    #[test]
    fn one_frame_per_flash() {
        for rate in [FrameRate::per_second(50), FrameRate::new(60000, 1001), FrameRate::per_second(25)] {
            let half = rate.period().as_secs_f64() / 2.0;
            for planned in [10, 123_456, 9_999_999] {
                let at = ShowSeconds(FrameTime::new(planned, rate).seconds());
                let white: Vec<i64> = (planned - 3..planned + 3).filter(|n| is_frame_of(ShowSeconds(FrameTime::new(*n, rate).seconds()), at, half)).collect();
                assert_eq!(white, [planned], "{rate}");
            }
        }
    }
}
