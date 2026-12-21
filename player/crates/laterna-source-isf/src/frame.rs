//! `Isf` as a `Source`: one frame is the per-frame uniforms, then each pass drawn into its target (or the output),
//! then the last target's picture to the output when the last pass drew into a buffer.

use laterna_base_gl::{self as gl, GLuint};
use laterna_source::{Param, ParamValue, Source};

use crate::date::date_now;
use crate::doc::Kind;
use crate::params::params;
use crate::Isf;

impl Isf {
    /// GL state for drawing, TIME, TIMEDELTA, DATE, FRAMEINDEX and the inputs.
    fn begin_frame(&mut self, time: f64) {
        self.now = time;
        let dt = self.last_time.map_or(0.0, |l| (time - l).max(0.0));
        self.last_time = Some(time);
        self.update_audio();
        let g = self.g;
        unsafe {
            (g.UseProgram)(self.program);
            (g.BindVertexArray)(self.vao);
            (g.Disable)(gl::BLEND);
            (g.Disable)(gl::DEPTH_TEST);
            (g.Disable)(gl::CULL_FACE);
            (g.Disable)(gl::SCISSOR_TEST);
            (g.ColorMask)(1, 1, 1, 1);
        }
        let (time_loc, delta_loc) = (self.loc("TIME"), self.loc("TIMEDELTA"));
        let (date_loc, frame_loc) = (self.loc("DATE"), self.loc("FRAMEINDEX"));
        let date = date_now();
        unsafe {
            (g.Uniform1f)(time_loc, time as f32);
            (g.Uniform1f)(delta_loc, dt as f32);
            (g.Uniform4f)(date_loc, date[0], date[1], date[2], date[3]);
            (g.Uniform1i)(frame_loc, self.frame_index);
        }
        self.set_inputs();
    }

    /// Pass `k` drawn into its target or into `fbo`; the target it drew into.
    fn draw_pass(&mut self, k: usize, fbo: GLuint) -> Option<usize> {
        let g = self.g;
        let (pw, ph) = self.pass_size(k);
        let pass = self.doc.passes[k].clone();
        let to = pass.target.as_ref().map(|t| self.target(t, pw, ph, pass.float, pass.persistent));
        self.bind_images();
        let (pass_loc, size_loc) = (self.loc("PASSINDEX"), self.loc("RENDERSIZE"));
        unsafe {
            (g.Uniform1i)(pass_loc, k as i32);
            (g.Uniform2f)(size_loc, pw as f32, ph as f32);
            match to {
                Some(t) => {
                    let t = &self.targets[t];
                    (g.BindFramebuffer)(gl::FRAMEBUFFER, t.fbo);
                    (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, t.write, 0);
                    (g.Viewport)(0, 0, t.w, t.h);
                    if !t.persistent {
                        (g.ClearColor)(0.0, 0.0, 0.0, 0.0);
                        (g.Clear)(gl::COLOR_BUFFER_BIT);
                    }
                }
                None => {
                    (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
                    (g.Viewport)(0, 0, self.w, self.h);
                    (g.ClearColor)(0.0, 0.0, 0.0, 0.0);
                    (g.Clear)(gl::COLOR_BUFFER_BIT);
                }
            }
            (g.DrawArrays)(gl::TRIANGLES, 0, 3);
        }
        if let Some(t) = to {
            self.targets[t].swap(&g);
        }
        to
    }

    /// The last pass drew into a buffer: that is the picture, scaled to the output.
    fn blit_to_output(&self, target: usize, fbo: GLuint) {
        let g = &self.g;
        let t = &self.targets[target];
        unsafe {
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, t.fbo);
            (g.FramebufferTexture2D)(gl::READ_FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, t.read, 0);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, fbo);
            (g.BlitFramebuffer)(0, 0, t.w, t.h, 0, 0, self.w, self.h, gl::COLOR_BUFFER_BIT, gl::LINEAR as u32);
        }
    }
}

impl Source for Isf {
    fn set_audio_level(&mut self, level: f32) {
        self.level = level;
    }

    fn set_sound_follow(&mut self, follow: Option<laterna_source::SoundFollow>) {
        self.sound_follow = follow;
    }

    fn frame(&mut self, time: f64, fbo: GLuint) {
        self.begin_frame(time);
        let mut last_target = None;
        for k in 0..self.doc.passes.len() {
            last_target = self.draw_pass(k, fbo);
        }
        if let Some(target) = last_target {
            self.blit_to_output(target, fbo);
        }
        unsafe {
            (self.g.BindVertexArray)(0);
            (self.g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
        }
        self.fired.clear();
        self.frame_index += 1;
    }

    fn params(&self) -> Vec<Param> {
        params(&self.doc)
    }

    fn set_param(&mut self, name: &str, v: &ParamValue) {
        let Some(i) = self.doc.inputs.iter().find(|i| i.name == name) else { return };
        if i.kind == Kind::Event {
            if *v != ParamValue::Bool(false) {
                self.fired.push(name.to_string());
            }
        } else {
            self.values.insert(name.to_string(), v.clone());
        }
    }

    fn take_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }

    fn note(&self) -> Option<String> {
        self.note.clone()
    }
}
