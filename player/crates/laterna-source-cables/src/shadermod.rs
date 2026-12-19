//! CGL.ShaderModifier (cgl_shadermodifier.js): ShaderEffects ops inject modules into whatever
//! material shader is current. For every shader it is bound on, the modifier keeps a copy of
//! that shader with its modules, prefixed defines and uniforms added, and pushes the copy while
//! its children render. The copy is rebuilt whenever the original changes (recompiles).

use crate::cgl::{Cgl, ShaderId, ShaderModule, Stage, UniformValue};
use crate::texture::Texture;
use std::cell::Cell;
use std::rc::Rc;

thread_local! {
    /// utils.simpleId: module groups get ids unique per process
    static NEXT_GROUP: Cell<u64> = const { Cell::new(1) };
}

/// One module as an op declares it (mod.addModule({title, name, srcHeadVert, ...})).
#[derive(Clone, Default)]
pub struct ModuleDef {
    pub title: String,
    pub name: &'static str,
    pub priority: i32,
    pub src_head_vert: String,
    pub src_body_vert: String,
    pub src_head_frag: String,
    pub src_body_frag: String,
}

struct Copy {
    orig: ShaderId,
    copy: ShaderId,
    /// the original's version when the copy was made (stands in for lastCompile)
    version: u64,
}

pub struct ShaderModifier {
    mods: Vec<ModuleDef>,
    prefix: String,
    /// (unprefixed name, stage, value), in addUniform order
    uniforms: Vec<(String, Stage, UniformValue)>,
    /// _definesToggled, in insertion order
    defines_toggled: Vec<(String, bool)>,
    /// _defines (define(name, value)), in insertion order; None: removeDefine
    defines: Vec<(String, Option<String>)>,
    copies: Vec<Copy>,
    /// pushTexture'd since the last bind: (unprefixed uniform name, texture)
    textures: Vec<(String, Rc<Texture>)>,
    needs_texture_push: bool,
    modules_changed: bool,
    bound: Option<ShaderId>,
}

/// A new module group prefix (cables: "mod" + simpleId() + "_"); only names, never pixels, depend on it.
pub fn module_prefix() -> String {
    let group = NEXT_GROUP.with(|g| {
        let id = g.get();
        g.set(id + 1);
        id
    });
    format!("mod{}_", group)
}

impl ShaderModifier {
    pub fn new() -> ShaderModifier {
        ShaderModifier {
            mods: vec![],
            prefix: module_prefix(),
            uniforms: vec![],
            defines_toggled: vec![],
            defines: vec![],
            copies: vec![],
            textures: vec![],
            needs_texture_push: false,
            modules_changed: false,
            bound: None,
        }
    }

    pub fn add_module(&mut self, m: ModuleDef) {
        self.mods.push(m);
        self.modules_changed = true;
    }

    /// removeModule(title)
    pub fn remove_module(&mut self, title: &str) {
        self.mods.retain(|m| m.title != title);
        self.modules_changed = true;
    }

    /// getPrefixedName: a leading "MOD_" becomes the group prefix
    pub fn prefixed(&self, name: &str) -> String {
        match name.strip_prefix("MOD_") {
            Some(rest) => format!("{}{}", self.prefix, rest),
            None => name.to_string(),
        }
    }

    /// addUniformVert / addUniformFrag / addUniformBoth (initial value)
    pub fn add_uniform(&mut self, stage: Stage, name: &str, value: UniformValue) {
        if !self.uniforms.iter().any(|(n, _, _)| n == name) {
            self.uniforms.push((name.into(), stage, value));
        }
    }

    /// setUniformValue / a port-bound uniform changing: updates every copy
    pub fn set_uniform(&mut self, cgl: &mut Cgl, name: &str, value: UniformValue) {
        if let Some(u) = self.uniforms.iter_mut().find(|(n, _, _)| n == name) {
            u.2 = value.clone();
        }
        let p = self.prefixed(name);
        for c in &self.copies {
            cgl.shaders[c.copy].set_uniform(&p, value.clone());
        }
    }

    /// setUniformValue exactly as cables: only the shader copies that exist get the value; a copy made
    /// later starts from the uniform's original value
    pub fn set_uniform_copies(&mut self, cgl: &mut Cgl, name: &str, value: UniformValue) {
        let p = self.prefixed(name);
        for c in &self.copies {
            cgl.shaders[c.copy].set_uniform(&p, value.clone());
        }
    }

    /// define(name, value)
    pub fn define(&mut self, name: &str, value: &str) {
        match self.defines.iter_mut().find(|(n, _)| n == name) {
            Some(d) => d.1 = Some(value.into()),
            None => self.defines.push((name.into(), Some(value.into()))),
        }
    }

    pub fn toggle_define(&mut self, name: &str, on: bool) {
        match self.defines_toggled.iter_mut().find(|(n, _)| n == name) {
            Some(d) => d.1 = on,
            None => self.defines_toggled.push((name.into(), on)),
        }
    }

    /// pushTexture: pushed onto the copy at the next bind (as in cables)
    pub fn push_texture(&mut self, name: &str, tex: Rc<Texture>) {
        self.textures.push((name.into(), tex));
        self.needs_texture_push = true;
    }

    fn build_copy(&self, cgl: &Cgl, orig: ShaderId) -> crate::cgl::Shader {
        let mut s = cgl.shaders[orig].copy();
        for m in &self.mods {
            s.add_module(ShaderModule {
                title: m.title.clone(),
                name: m.name.into(),
                priority: m.priority,
                prefix: self.prefix.clone(),
                src_head_vert: m.src_head_vert.clone(),
                src_body_vert: m.src_body_vert.clone(),
                src_head_frag: m.src_head_frag.clone(),
                src_body_frag: m.src_body_frag.clone(),
            });
        }
        for (name, stage, value) in &self.uniforms {
            let p = self.prefixed(name);
            if !s.has_uniform(&p) {
                s.add_uniform(*stage, &p, value.clone());
            }
        }
        s
    }

    /// bind(): copy of the current shader with the modules, pushed as current shader
    pub fn bind(&mut self, cgl: &mut Cgl) -> ShaderId {
        let orig = cgl.current_shader();
        let version = cgl.shaders[orig].version;
        let idx = self.copies.iter().position(|c| c.orig == orig);
        let stale = match idx {
            Some(i) => self.copies[i].version != version || self.modules_changed,
            None => true,
        };
        if stale {
            let copy = self.build_copy(cgl, orig);
            match idx {
                Some(i) => {
                    let id = self.copies[i].copy;
                    cgl.shaders[id] = copy;
                    self.copies[i].version = version;
                }
                None => {
                    let id = cgl.add_shader(copy);
                    self.copies.push(Copy { orig, copy: id, version });
                }
            }
            self.needs_texture_push = true;
        }
        let copy = self.copies.iter().find(|c| c.orig == orig).map(|c| c.copy).unwrap();
        // _updateDefines: values first, then the toggled ones
        for (name, v) in &self.defines {
            let p = self.prefixed(name);
            match v {
                Some(v) => cgl.shaders[copy].define(&p, v),
                None => cgl.shaders[copy].toggle_define(&p, false),
            }
        }
        for (name, on) in &self.defines_toggled {
            let p = self.prefixed(name);
            cgl.shaders[copy].toggle_define(&p, *on);
        }
        cgl.push_shader(copy);
        // copyUniformValues(orig): uniform values and the texture stack
        let values: Vec<(String, UniformValue)> = cgl.shaders[orig].uniforms.iter().map(|u| (u.name.clone(), u.value.clone())).collect();
        let stack = cgl.shaders[orig].texture_stack();
        let s = &mut cgl.shaders[copy];
        for (name, v) in values {
            s.set_uniform(&name, v);
        }
        s.pop_textures();
        for (i, (name, tex)) in stack.into_iter().enumerate() {
            s.set_uniform(&name, UniformValue::Tex(i as i32));
            s.push_texture(&name, tex);
        }
        if self.needs_texture_push {
            for (name, tex) in std::mem::take(&mut self.textures) {
                let p = self.prefixed(&name);
                if s.has_uniform(&p) {
                    s.push_texture(&p, tex);
                }
            }
            self.needs_texture_push = false;
        }
        self.modules_changed = false;
        self.bound = Some(copy);
        copy
    }

    /// unbind(): pops the copy
    pub fn unbind(&mut self, cgl: &mut Cgl) {
        if self.bound.take().is_some() {
            cgl.pop_shader();
        }
    }
}
