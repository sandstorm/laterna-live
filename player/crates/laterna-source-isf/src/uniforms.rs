//! Uniforms: locations looked up once, the inputs' values set each frame, the samplers bound to their units.

use std::ffi::CString;

use laterna_base_gl::{self as gl, GLint, GLuint};

use crate::doc::Kind;
use crate::Isf;

impl Isf {
    /// The location of uniform `name` (-1 when the shader does not use it).
    pub(crate) fn loc(&mut self, name: &str) -> GLint {
        if let Some(l) = self.locs.get(name) {
            return *l;
        }
        let c = CString::new(name).unwrap();
        let l = unsafe { (self.g.GetUniformLocation)(self.program, c.as_ptr()) };
        self.locs.insert(name.to_string(), l);
        l
    }

    /// Every input but images and audio as its uniform (events: true for the one frame after they fired).
    pub(crate) fn set_inputs(&mut self) {
        let inputs: Vec<(String, Kind)> = self.doc.inputs.iter().filter(|i| !i.is_image()).map(|i| (i.name.clone(), i.kind)).collect();
        for (name, kind) in inputs {
            let l = self.loc(&name);
            if l < 0 {
                continue;
            }
            let n = self.values.get(&name).map(|v| v.numbers()).unwrap_or_default();
            let num = n.first().copied().unwrap_or(0.0);
            let arr = |k: usize| n.get(k).copied().unwrap_or(0.0) as f32;
            let g = &self.g;
            unsafe {
                match kind {
                    Kind::Event => (g.Uniform1i)(l, self.fired.contains(&name) as i32),
                    Kind::Bool => (g.Uniform1i)(l, (num != 0.0) as i32),
                    Kind::Long => (g.Uniform1i)(l, num.round() as i32),
                    Kind::Float => (g.Uniform1f)(l, num as f32),
                    Kind::Point2D => (g.Uniform2f)(l, arr(0), arr(1)),
                    Kind::Color => (g.Uniform4f)(l, arr(0), arr(1), arr(2), if n.len() > 3 { arr(3) } else { 1.0 }),
                    _ => {}
                }
            }
        }
    }

    /// Binds every sampler (images, the targets as the passes so far left them) with its size.
    pub(crate) fn bind_images(&mut self) {
        let mut list: Vec<(String, GLuint)> = self.images.iter().map(|(n, t)| (n.clone(), t.tex)).collect();
        list.extend(self.targets.iter().map(|t| (t.name.clone(), t.read)));
        for (name, tex) in list {
            let Some(unit) = self.units.get(&name).copied() else { continue };
            let ls = self.loc(&name);
            let g = &self.g;
            unsafe {
                (g.ActiveTexture)(gl::TEXTURE0 + unit as u32);
                (g.BindTexture)(gl::TEXTURE_2D, tex);
                (g.Uniform1i)(ls, unit);
            }
        }
        unsafe { (self.g.ActiveTexture)(gl::TEXTURE0) };
    }
}
