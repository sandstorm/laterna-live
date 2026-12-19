//! Compiling a shader into a GL program (cached by source), its uniform locations, and binding it for a draw.

use std::ffi::CString;
use laterna_base_gl::{self as gl, Gl, GLuint};
use crate::glm::{self, Mat4};
use super::definition::{Shader, ShaderId};
use super::super::*;
use super::uniforms::UniformValue;

impl Shader {
    pub(super) fn compile(&mut self, gl: &Gl, cache: &mut ProgramCache) {
        self.compile_count += 1;
        let (vs, fs) = self.assemble();
        // Many ops build identical shaders (e.g. one BasicMaterial per object). Like the
        // browser's program cache, link each distinct source pair only once.
        if let Some(&p) = cache.get(&(vs.clone(), fs.clone())) {
            self.program = Some(p);
            self.lookup_locations(gl, p);
            self.needs_compile = false;
            return;
        }
        gl::let_others();
        unsafe {
            let compile = |kind, src: &str| -> Result<GLuint, String> {
                let s = (gl.CreateShader)(kind);
                let c = CString::new(src).map_err(|e| e.to_string())?;
                (gl.ShaderSource)(s, 1, &c.as_ptr(), std::ptr::null());
                (gl.CompileShader)(s);
                let mut ok = 0;
                (gl.GetShaderiv)(s, gl::COMPILE_STATUS, &mut ok);
                if ok == 0 {
                    let mut log = vec![0u8; 4096];
                    let mut len = 0;
                    (gl.GetShaderInfoLog)(s, 4096, &mut len, log.as_mut_ptr() as *mut _);
                    (gl.DeleteShader)(s);
                    return Err(String::from_utf8_lossy(&log[..len as usize]).into_owned());
                }
                Ok(s)
            };
            let result = compile(gl::VERTEX_SHADER, &vs).and_then(|v| match compile(gl::FRAGMENT_SHADER, &fs) {
                Ok(f) => Ok((v, f)),
                Err(e) => {
                    (gl.DeleteShader)(v);
                    Err(e)
                }
            });
            let (v, f) = match result {
                Ok(x) => x,
                Err(e) => {
                    self.compile_error = Some(format!("shader {}: {}", self.name, e));
                    self.needs_compile = false;
                    return;
                }
            };
            let p = (gl.CreateProgram)();
            (gl.AttachShader)(p, v);
            (gl.AttachShader)(p, f);
            for (a, slot) in ATTRIBUTES.iter() {
                let c = CString::new(*a).unwrap();
                (gl.BindAttribLocation)(p, *slot, c.as_ptr());
            }
            (gl.LinkProgram)(p);
            let mut ok = 0;
            (gl.GetProgramiv)(p, gl::LINK_STATUS, &mut ok);
            if ok == 0 {
                let mut log = vec![0u8; 4096];
                let mut len = 0;
                (gl.GetProgramInfoLog)(p, 4096, &mut len, log.as_mut_ptr() as *mut _);
                self.compile_error = Some(format!("shader {} link: {}", self.name, String::from_utf8_lossy(&log[..len as usize])));
            }
            (gl.DeleteShader)(v);
            (gl.DeleteShader)(f);
            cache.insert((vs, fs), p);
            self.program = Some(p);
            self.lookup_locations(gl, p);
            self.needs_compile = false;
        }
    }

    fn lookup_locations(&mut self, gl: &Gl, p: GLuint) {
        let loc = |n: &str| unsafe { (gl.GetUniformLocation)(p, CString::new(n).unwrap().as_ptr()) };
        self.locs = [loc("projMatrix"), loc("viewMatrix"), loc("modelMatrix"), loc("normalMatrix")];
        self.loc_cam_pos = loc("camPos");
        self.loc_mv = loc("mvMatrix");
        for u in &mut self.uniforms {
            u.loc = loc(&u.name);
            u.uploaded = None;
        }
        self.p_state = u64::MAX;
        self.v_state = u64::MAX;
    }

    /// shader.bind(): program, changed uniforms, matrices. Like CGL, the projection and view
    /// matrices are only uploaded when their state counter changed; the model matrix always.
    pub(in crate::cgl) fn bind(&mut self, id: ShaderId, gl: &Gl, st: &mut GlState, cache: &mut ProgramCache, p: &Mat4, v: &Mat4, m: &Mat4) -> bool {
        if self.needs_compile {
            self.compile(gl, cache);
        }
        let Some(prog) = self.program else { return false };
        // Programs are shared between shaders with identical source, so uniform values on the
        // program may belong to another shader: re-upload everything when the owner changes.
        if st.uniform_owner.get(&prog) != Some(&id) {
            st.uniform_owner.insert(prog, id);
            for u in &mut self.uniforms {
                u.uploaded = None;
            }
            self.p_state = u64::MAX;
            self.v_state = u64::MAX;
        }
        unsafe {
            if st.program != prog {
                (gl.UseProgram)(prog);
                st.program = prog;
            }
            for u in &mut self.uniforms {
                if u.loc < 0 || u.uploaded.as_ref() == Some(&u.value) {
                    continue;
                }
                match &u.value {
                    UniformValue::F1(x) => (gl.Uniform1f)(u.loc, *x),
                    UniformValue::F2(c) => (gl.Uniform2f)(u.loc, c[0], c[1]),
                    UniformValue::F3(c) => (gl.Uniform3f)(u.loc, c[0], c[1], c[2]),
                    UniformValue::F4(c) => (gl.Uniform4f)(u.loc, c[0], c[1], c[2], c[3]),
                    UniformValue::Tex(i) | UniformValue::I1(i) => (gl.Uniform1i)(u.loc, *i),
                    UniformValue::Bool(b) => (gl.Uniform1i)(u.loc, *b as i32),
                    UniformValue::I2(c) => (gl.Uniform2i)(u.loc, c[0], c[1]),
                    UniformValue::FArr(v) => {
                        if !v.is_empty() {
                            (gl.Uniform1fv)(u.loc, v.len() as i32, v.as_ptr())
                        }
                    }
                    UniformValue::M4Arr(v) => {
                        if v.len() >= 16 {
                            (gl.UniformMatrix4fv)(u.loc, (v.len() / 16) as i32, 0, v.as_ptr())
                        }
                    }
                }
                u.uploaded = Some(u.value.clone());
            }
            if self.locs[0] >= 0 && self.p_state != st.p_state {
                (gl.UniformMatrix4fv)(self.locs[0], 1, 0, p.as_ptr());
                self.p_state = st.p_state;
            }
            if self.locs[1] >= 0 && self.v_state != st.v_state {
                (gl.UniformMatrix4fv)(self.locs[1], 1, 0, v.as_ptr());
                self.v_state = st.v_state;
            }
            if self.locs[2] >= 0 {
                (gl.UniformMatrix4fv)(self.locs[2], 1, 0, m.as_ptr());
            }
            if self.locs[1] < 0 && self.loc_mv >= 0 {
                let mv = glm::multiply(v, m);
                (gl.UniformMatrix4fv)(self.loc_mv, 1, 0, mv.as_ptr());
            }
            if self.locs[3] >= 0 {
                let n = glm::transpose(&glm::invert(m).unwrap_or(glm::identity()));
                (gl.UniformMatrix4fv)(self.locs[3], 1, 0, n.as_ptr());
            }
            if self.loc_cam_pos >= 0 {
                let inv = glm::invert(v).unwrap_or(glm::identity());
                (gl.Uniform3f)(self.loc_cam_pos, inv[12], inv[13], inv[14]);
            }
            // _bindTextures: unit i for stack entry i. The sampler value is only set here, so
            // (as in cables) it is uploaded with the next bind.
            for (i, (name, tex)) in self.textures.iter().enumerate() {
                if let Some(u) = self.uniforms.iter_mut().find(|u| &u.name == name) {
                    u.value = UniformValue::Tex(i as i32);
                }
                (gl.ActiveTexture)(gl::TEXTURE0 + i as u32);
                (gl.BindTexture)(tex.target, tex.tex);
            }
        }
        true
    }
}

pub type ProgramCache = std::collections::HashMap<(String, String), GLuint>;
