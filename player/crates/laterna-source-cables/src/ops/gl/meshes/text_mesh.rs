//! Ops.Gl.Meshes.TextMesh_*: text as a mesh of glyph quads on a font atlas. The browser draws glyphs with
//! canvas 2D fillText; here the font is found by family name in the system font folders and rasterized with
//! ab_glyph (see fonts.rs). Layout follows the JavaScript ops step by step, so glyph positions and atlas
//! coordinates match; only the anti-aliasing of the glyph edges differs.

use crate::cgl::{attribute_slot, Geometry, Mesh, Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::texture::{Filter, PixelFormat, Texture, Wrap};
use crate::{fonts, glm};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

// Shared glyph atlas per font (CABLES.OpTextureMeshCanvas) ------------------------------------------

const ATLAS_SIZE: usize = 1024;

#[derive(Clone, Copy)]
struct AtlasChar {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

#[derive(Default)]
pub(crate) struct Atlas {
    characters: Vec<char>,
    chars: HashMap<char, AtlasChar>,
    texture: Option<Rc<Texture>>,
    filter: Option<Filter>,
    /// font.lastChange: bumped on every re-render so other ops sharing the atlas rebuild meshes
    version: u64,
}

impl Atlas {
    /// printChars(fontSize, simulate): lays out (and with a buffer, draws) all characters.
    fn print_chars(&mut self, font: Option<&fonts::LoadedFont>, font_size: f32, buf: Option<&mut [f32]>) -> bool {
        let size = ATLAS_SIZE as f32;
        let line_height = font_size * 1.4;
        let (mut posx, mut posy) = (0.0f32, 0.0f32);
        let mut buf = buf;
        if buf.is_some() {
            self.chars.clear();
        }
        for &ch in &self.characters {
            let s = ch.to_string();
            let w = font.map(|f| fonts::measure(f, font_size, &s)).unwrap_or(font_size * 0.5);
            if posx + w >= size {
                posy += line_height + 2.0;
                posx = 0.0;
            }
            if let Some(b) = buf.as_deref_mut() {
                self.chars.insert(ch, AtlasChar { x: posx / size, y: posy / size, w: w / size, h: line_height / size });
                if let Some(f) = font {
                    fonts::fill_text(f, font_size, &s, posx, posy + font_size, b, ATLAS_SIZE, ATLAS_SIZE);
                }
            }
            posx += w + 12.0;
        }
        posy <= size - line_height
    }

    /// generateTexture(): adds missing characters, finds the largest size that fits, uploads.
    fn generate(&mut self, e: &mut Engine, family: &str, text: &str, filter: Filter) {
        for ch in text.chars() {
            if !self.characters.contains(&ch) {
                self.characters.push(ch);
            }
        }
        let font = e.cgl.fonts.get(family);
        let mut font_size = 320.0 + 40.0;
        while !self.print_chars(font.as_deref(), font_size, None) && font_size > 5.0 {
            font_size -= 5.0;
        }
        let mut coverage = vec![0f32; ATLAS_SIZE * ATLAS_SIZE];
        self.print_chars(font.as_deref(), font_size, Some(&mut coverage));
        // white text on a transparent canvas, uploaded premultiplied and flipped (UNPACK_FLIP_Y)
        let mut rgba = vec![0u8; ATLAS_SIZE * ATLAS_SIZE * 4];
        for y in 0..ATLAS_SIZE {
            let src = &coverage[(ATLAS_SIZE - 1 - y) * ATLAS_SIZE..][..ATLAS_SIZE];
            for (x, c) in src.iter().enumerate() {
                let v = (c * 255.0).round() as u8;
                rgba[(y * ATLAS_SIZE + x) * 4..][..4].copy_from_slice(&[v, v, v, v]);
            }
        }
        if let Some(t) = self.texture.take() {
            if self.filter == Some(filter) {
                t.upload(&rgba);
                self.texture = Some(t);
            }
        }
        if self.texture.is_none() {
            self.texture = Some(Texture::new(&e.cgl.gl, ATLAS_SIZE as i32, ATLAS_SIZE as i32, filter, Wrap::ClampToEdge, PixelFormat::Rgba8, Some(&rgba)));
            self.filter = Some(filter);
        }
        self.version += 1;
    }
}

fn filter_from(s: &str) -> Filter {
    match s {
        "nearest" => Filter::Nearest,
        "linear" => Filter::Linear,
        _ => Filter::Mipmap,
    }
}

// Ops.Gl.Meshes.TextMesh_v2 ----------------------------------------------------------------------

struct TextMeshV2 {
    text: PortId,
    scale_text: PortId,
    scale: PortId,
    font: PortId,
    align: PortId,
    valign: PortId,
    line_height: PortId,
    letter_space: PortId,
    filter: PortId,
    mul_tex: PortId,
    mul_mask: PortId,
    rgba: [PortId; 4],
    next: PortId,
    texture_out: PortId,
    out_lines: PortId,
    out_width: PortId,
    loaded: PortId,
    shader: ShaderId,
    mesh: Option<Mesh>,
    instances: i32,
    height: f64,
    create_mesh: bool,
    create_texture: bool,
    last_version: u64,
    // --- text ---
    /// TextMesh_v3: Width is the widest line times Scale times Scale Text, updated when they change
    v3: bool,
    max_width: f64,
    /// FontDb::version seen last ("fontLoaded" rebuilds the atlas)
    font_version: u64,
}

pub fn text_mesh_v2(b: &mut Builder) -> Box<dyn Op> {
    text_mesh(b, false)
}

pub fn text_mesh_v3(b: &mut Builder) -> Box<dyn Op> {
    text_mesh(b, true)
}

fn text_mesh(b: &mut Builder, v3: bool) -> Box<dyn Op> {
    b.in_trigger("Render");
    let text = b.in_string("Text", "cables");
    let scale_text = b.in_float("Scale Text", 1.0);
    let scale = b.in_float("Scale", 1.0);
    let font = b.in_string("Font", "Arial");
    let align = b.in_string("align", "center");
    let valign = b.in_string("vertical align", "Middle");
    let line_height = b.in_float("Line Height", 1.0);
    let letter_space = b.in_float("Letter Spacing", 0.0);
    let filter = b.in_string("filter", "mipmap");
    b.in_string("Anisotropic", "0");
    let mul_tex = b.in_texture("Texture Color");
    let mul_mask = b.in_texture("Texture Mask");
    let next = b.out_trigger("Next");
    let texture_out = b.out_texture("texture");
    b.hide(texture_out);
    let out_lines = b.out_number("Total Lines");
    let out_width = b.out_number("Width");
    let loaded = b.out_number("Font Available");

    let mut s = Shader::new(
        "TextMesh",
        shader!("ops/Ops.Gl.Meshes.TextMesh_v2/att_textmesh.vert"),
        shader!("ops/Ops.Gl.Meshes.TextMesh_v2/att_textmesh.frag"),
    );
    s.add_uniform(Stage::Frag, "tex", UniformValue::Tex(0));
    s.add_uniform(Stage::Frag, "texMul", UniformValue::Tex(1));
    s.add_uniform(Stage::Frag, "texMulMask", UniformValue::Tex(2));
    s.add_uniform(Stage::Vert, "scale", UniformValue::F1(1.0));
    let rgba = [b.in_float("r", 1.0), b.in_float("g", 1.0), b.in_float("b", 1.0), b.in_float("a", 1.0)];
    for n in ["r", "g", "b", "a"] {
        s.add_uniform(Stage::Frag, n, UniformValue::F1(1.0));
    }
    let shader = b.e.cgl.add_shader(s);
    Box::new(TextMeshV2 {
        text, scale_text, scale, font, align, valign, line_height, letter_space, filter, mul_tex, mul_mask, rgba,
        next, texture_out, out_lines, out_width, loaded, shader,
        mesh: None, instances: 0, height: 0.0, create_mesh: true, create_texture: true, last_version: u64::MAX,
        v3, max_width: 0.0, font_version: 0,
    })
}

impl TextMeshV2 {
    fn atlas(&self, e: &mut Engine) -> Rc<RefCell<Atlas>> {
        let font = e.get(self.font).as_str();
        e.cgl.atlases.entry(font).or_default().clone()
    }

    fn generate_texture(&mut self, e: &mut Engine) {
        let atlas = self.atlas(e);
        let family = e.get(self.font).as_str();
        let text = e.get(self.text).as_str();
        let filter = filter_from(&e.get(self.filter).as_str());
        atlas.borrow_mut().generate(e, &family, &text, filter);
        let tex = atlas.borrow().texture.clone();
        e.set_texture(self.texture_out, tex);
        self.create_mesh = true;
        self.create_texture = false;
    }

    fn generate_mesh(&mut self, e: &mut Engine) {
        if e.texture(self.texture_out).is_none() {
            return;
        }
        let atlas = self.atlas(e);
        if self.mesh.is_none() {
            let mut g = Geometry::default();
            g.vertices = vec![1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
            g.tex_coords = vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0];
            g.indices = vec![0, 1, 2, 2, 1, 3];
            self.mesh = Some(Mesh::new(&e.cgl.gl, &g));
            e.cgl.state.vao = 0;
        }
        let text = e.get(self.text).as_str();
        let lines: Vec<Vec<char>> = text.split('\n').map(|l| l.chars().collect()).collect();
        e.set_num(self.out_lines, lines.len() as f64);
        let (lh, ls) = (e.num(self.line_height), e.num(self.letter_space));
        let align = e.get(self.align).as_str();
        let (mut mats, mut offs, mut sizes, mut tpos) = (vec![], vec![], vec![], vec![]);
        let mut max_width = 0f64;
        self.max_width = 0.0;
        self.create_texture = false;
        let a = atlas.borrow();
        for (s, line) in lines.iter().enumerate() {
            let mut width = 0.0;
            for c in line {
                if let Some(ch) = a.chars.get(c) {
                    width += (ch.w / ch.h) as f64 + ls;
                }
            }
            width -= ls;
            self.max_width = self.max_width.max(width);
            let off_x = match align.as_str() { "left" => 0.0, "right" => width, _ => width / 2.0 };
            self.height = (s + 1) as f64 * lh;
            let mut pos = 0.0f64;
            for c in line {
                let Some(ch) = a.chars.get(c) else {
                    self.create_texture = true;
                    return;
                };
                let row = if lines.len() > 1 { 1.0 - s as f64 / (lines.len() - 1) as f64 } else { f64::NAN };
                tpos.extend([(pos / width * 0.99 + 0.005) as f32, (row * 0.99 + 0.005) as f32]);
                offs.extend([ch.x, 1.0 - ch.y - ch.h]);
                sizes.extend([ch.w, ch.h]);
                let m = glm::translate(&glm::identity(), [(pos - off_x) as f32, (-(s as f64) * lh) as f32, 0.0]);
                mats.extend_from_slice(&m);
                pos += (ch.w / ch.h) as f64 + ls;
                max_width = max_width.max(pos - off_x);
            }
        }
        drop(a);
        self.instances = (mats.len() / 16) as i32;
        if self.instances == 0 {
            return;
        }
        if self.v3 {
            self.update_size(e);
        } else {
            e.set_num(self.out_width, max_width * e.num(self.scale));
        }
        let gl = &e.cgl.gl;
        let mesh = self.mesh.as_mut().unwrap();
        for (name, data, n) in [("instMat", &mats, 16), ("attrTexOffsets", &offs, 2), ("attrTexSize", &sizes, 2), ("attrTexPos", &tpos, 2)] {
            mesh.set_instanced(gl, attribute_slot(name).unwrap(), data, n);
        }
        mesh.instances = self.instances;
        e.cgl.state.vao = 0;
        self.create_mesh = false;
        if self.create_texture {
            self.generate_texture(e);
        }
    }
}

impl TextMeshV2 {
    /// TextMesh_v3 updateSize()
    fn update_size(&self, e: &mut Engine) {
        let w = self.max_width * e.num(self.scale) * e.num(self.scale_text);
        e.set_num(self.out_width, w);
    }
}

impl Op for TextMeshV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if self.v3 && (p == self.scale || p == self.scale_text) {
            self.update_size(e);
        }
        if p == self.text || p == self.align || p == self.line_height || p == self.letter_space {
            self.create_mesh = true;
        }
        if p == self.font || p == self.filter {
            self.create_texture = true;
            self.create_mesh = true;
        }
    }

    fn patch_loaded(&mut self, e: &mut Engine) {
        // document.fonts.check(): a system font resolves immediately
        let ok = e.cgl.fonts.get(&e.get(self.font).as_str()).is_some();
        e.set_num(self.loaded, if ok { 1.0 } else { 0.0 });
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // --- text --- patch event "fontLoaded" (a FontFile added or removed a font)
        if e.cgl.fonts.version() != self.font_version {
            self.font_version = e.cgl.fonts.version();
            self.create_texture = true;
            self.create_mesh = true;
        }
        let version = self.atlas(e).borrow().version;
        if version != self.last_version {
            self.create_mesh = true;
            self.last_version = version;
        }
        if self.create_texture {
            self.generate_texture(e);
        }
        if self.create_mesh {
            self.generate_mesh(e);
        }
        if let (Some(mesh), true) = (&self.mesh, self.instances > 0) {
            let Some(tex) = e.texture(self.texture_out) else { return };
            let mul = e.texture(self.mul_tex);
            let mask = e.texture(self.mul_mask);
            {
                let rgba = self.rgba.map(|p| e.num(p) as f32);
                let scale = e.num(self.scale) as f32;
                let sh = &mut e.cgl.shaders[self.shader];
                sh.toggle_define("DO_MULTEX", mul.is_some());
                sh.toggle_define("DO_MULTEX_MASK", mask.is_some());
                sh.set_uniform("scale", UniformValue::F1(scale));
                for (n, v) in ["r", "g", "b", "a"].iter().zip(rgba) {
                    sh.set_uniform(n, UniformValue::F1(v));
                }
            }
            e.cgl.push_blend_mode_normal(true);
            e.cgl.push_shader(self.shader);
            e.cgl.set_texture(0, tex.tex);
            if let Some(t) = &mul {
                e.cgl.set_texture(1, t.tex);
            }
            if let Some(t) = &mask {
                e.cgl.set_texture(2, t.tex);
            }
            let lh = e.num(self.line_height);
            let mut y = match e.get(self.valign).as_str().as_str() {
                "Bottom" => self.height,
                "Top" => 0.0,
                _ => self.height / 2.0,
            };
            y -= lh;
            let st = e.num(self.scale_text) as f32;
            e.cgl.push_model_matrix();
            e.cgl.transform_model(&glm::translate(&glm::identity(), [0.0, y as f32, 0.0]));
            e.cgl.scale_model([st, st, st]);
            e.cgl.draw(mesh);
            e.cgl.pop_model_matrix();
            e.cgl.set_texture(0, 0);
            e.cgl.pop_shader();
            e.cgl.pop_blend_mode();
        }
        e.trigger(self.next);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Meshes.TextMesh_v2", text_mesh_v2);
    r.insert("Ops.Gl.Meshes.TextMesh_v3", text_mesh_v3);
}
