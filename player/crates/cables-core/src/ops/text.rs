//! Text ops. The browser draws glyphs with canvas 2D fillText; here the font is found by family
//! name in the system font folders and rasterized with ab_glyph (see fonts.rs). Layout follows
//! the JavaScript ops step by step, so glyph positions and atlas coordinates match; only the
//! anti-aliasing of the glyph edges differs.

use crate::cgl::{attribute_slot, Geometry, Mesh, Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::fonts;
use crate::glm;
use crate::texture::{Filter, PixelFormat, Texture, Wrap};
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
struct Atlas {
    characters: Vec<char>,
    chars: HashMap<char, AtlasChar>,
    texture: Option<Rc<Texture>>,
    filter: Option<Filter>,
    /// font.lastChange: bumped on every re-render so other ops sharing the atlas rebuild meshes
    version: u64,
}

thread_local! {
    static ATLASES: RefCell<HashMap<String, Rc<RefCell<Atlas>>>> = RefCell::new(HashMap::new());
}

fn atlas_for(font: &str) -> Rc<RefCell<Atlas>> {
    ATLASES.with(|a| a.borrow_mut().entry(font.to_string()).or_default().clone())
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

// --- text ---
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
        include_str!("../../shaders/ops/Ops.Gl.Meshes.TextMesh_v2/att_textmesh.vert"),
        include_str!("../../shaders/ops/Ops.Gl.Meshes.TextMesh_v2/att_textmesh.frag"),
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
    fn atlas(&self, e: &Engine) -> Rc<RefCell<Atlas>> {
        atlas_for(&e.get(self.font).as_str())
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
        if e.cgl.fonts.version != self.font_version {
            self.font_version = e.cgl.fonts.version;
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

// Ops.Gl.Textures.TextTexture_v6 -----------------------------------------------------------------

struct TextTextureV6 {
    text: PortId,
    draw_mesh: PortId,
    mesh_scale: PortId,
    size_mode: PortId,
    man_width: PortId,
    man_height: PortId,
    auto_height: PortId,
    auto_breaks: PortId,
    font: PortId,
    weight: PortId,
    font_size: PortId,
    align: PortId,
    valign: PortId,
    letter_spacing: PortId,
    line_height_add: PortId,
    pad_top: PortId,
    pad_bottom: PortId,
    pad_x: PortId,
    filter: PortId,
    wrap: PortId,
    rgba: [PortId; 4],
    bg: [PortId; 4],
    next: PortId,
    out_ratio: PortId,
    texture_out: PortId,
    out_aspect: PortId,
    out_lines: PortId,
    reuse: PortId,
    shader: ShaderId,
    mesh: Option<Mesh>,
    needs_refresh: bool,
    /// bg/colour changes only redraw when the texture is used outside the op's own mesh
    color_ports: Vec<PortId>,
    // --- text --- FontDb::version seen last (document.fonts.onloadingdone / "fontLoaded")
    font_version: u64,
}

pub fn text_texture_v6(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let text = b.in_string("text", "cables");
    let draw_mesh = b.in_bool("Draw Mesh", true);
    let mesh_scale = b.in_float("Scale Mesh", 0.5);
    let size_mode = b.in_string("Size", "Auto");
    let man_width = b.in_float("Width", 512.0);
    let man_height = b.in_float("Height", 512.0);
    let auto_height = b.in_bool("Auto Height", true);
    let auto_breaks = b.in_bool("Auto Line Breaks", true);
    let font = b.in_string("font", "Arial");
    let weight = b.in_string("weight", "normal");
    let font_size = b.in_float("fontSize", 100.0);
    let align = b.in_string("align", "center");
    let valign = b.in_string("Vertical align", "Top");
    let letter_spacing = b.in_float("Letter Spacing", 0.0);
    let line_height_add = b.in_float("Line Height Add", 0.0);
    let pad_top = b.in_float("Padding Y Top", 3.0);
    let pad_bottom = b.in_float("Padding Y Bottom", 3.0);
    let pad_x = b.in_float("Padding X", 0.0);
    let filter = b.in_string("filter", "linear");
    let wrap = b.in_string("Wrap", "clamp to edge");
    b.in_string("Anisotropic", "0");
    let reuse = b.in_bool("Reuse Texture", true);
    b.in_bool("Show Debug", false);
    b.in_bool("Redraw On Font Load", true);
    let rgba = [b.in_float("r", 1.0), b.in_float("g", 1.0), b.in_float("b", 1.0), b.in_float("Opacity", 1.0)];
    let bg = [b.in_float("background R", 0.0), b.in_float("background G", 0.0), b.in_float("background B", 0.0), b.in_float("background A", 1.0)];
    b.in_trigger("Force Redraw");
    let next = b.out_trigger("Next");
    let out_ratio = b.out_number("Ratio");
    let texture_out = b.out_texture("texture");
    b.out_object("Canvas");
    let out_aspect = b.out_number("Aspect");
    let out_lines = b.out_number("Num Lines");

    let mut s = Shader::new(
        "texttexture",
        include_str!("../../shaders/ops/Ops.Gl.Textures.TextTexture_v6/att_text.vert"),
        include_str!("../../shaders/ops/Ops.Gl.Textures.TextTexture_v6/att_text.frag"),
    );
    s.add_uniform(Stage::Frag, "tex", UniformValue::Tex(0));
    s.add_uniform(Stage::Vert, "aspect", UniformValue::F1(0.0));
    s.add_uniform(Stage::Frag, "a", UniformValue::F1(1.0));
    s.add_uniform(Stage::Frag, "color", UniformValue::F4([1.0; 4]));
    let shader = b.e.cgl.add_shader(s);
    let color_ports = rgba.iter().chain(bg.iter()).copied().collect();
    Box::new(TextTextureV6 {
        text, draw_mesh, mesh_scale, size_mode, man_width, man_height, auto_height, auto_breaks, font, weight, font_size,
        align, valign, letter_spacing, line_height_add, pad_top, pad_bottom, pad_x, filter, wrap, rgba, bg,
        next, out_ratio, texture_out, out_aspect, out_lines, reuse, shader, mesh: None, needs_refresh: true, color_ports, font_version: 0,
    })
}

/// JavaScript String.prototype.trim whitespace (close enough: Unicode White_Space + line terminators)
fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

impl TextTextureV6 {
    /// refresh(): draws the text into a canvas-sized RGBA buffer and uploads it.
    fn refresh(&mut self, e: &mut Engine) {
        self.needs_refresh = false;
        let family = {
            let f = e.get(self.font).as_str();
            if f.is_empty() { "arial".to_string() } else { f }
        };
        let weight = fonts::css_weight(&e.get(self.weight).as_str());
        let font = e.cgl.fonts.get_weight(&family, weight);
        let n = |p: PortId| e.num(p);
        let font_size = n(self.font_size) as f32;
        let ls = n(self.letter_spacing) as f32;
        let measure = |s: &str| font.as_ref().map(|f| fonts::measure_spaced(f, font_size, s, ls)).unwrap_or(0.0);
        let manual = e.get(self.size_mode).as_str() == "Manual";

        let raw = e.get(self.text).as_str().replace("<br/>", "\n");
        let mut lines: Vec<String> = js_trim(&raw).split('\n').map(String::from).collect();
        if manual && e.bool(self.auto_breaks) && n(self.man_width) > 128.0 {
            // autoLineBreaks(): greedy word wrap at the manual width
            let max = n(self.man_width) as f32;
            let mut out = String::new();
            for line in &lines {
                if line.is_empty() {
                    out.push('\n');
                    continue;
                }
                let mut sum = 0.0;
                for w in line.split(' ').filter(|w| !w.is_empty()) {
                    let ww = measure(&format!("{w} "));
                    sum += ww;
                    if sum > max {
                        out.push('\n');
                        sum = ww;
                    }
                    out.push_str(w);
                    out.push(' ');
                }
                out.push('\n');
            }
            lines = out.split('\n').map(String::from).collect();
            if lines.last().map(|l| l.is_empty()).unwrap_or(false) {
                lines.pop();
            }
        }

        let lh_add = n(self.line_height_add) as f32;
        let (asc, desc, top) = match &font {
            Some(f) => {
                let (a, d) = f.ascent_descent(font_size);
                (a, d, f.top_baseline(font_size))
            }
            None => (font_size, 0.0, font_size),
        };
        // measureText with textBaseline "top": bounding box relative to the em box top
        let line_height = (asc - top).ceil() + (desc + top).ceil() + lh_add;
        let (pad_y, pad_y_bot, pad_x) = (n(self.pad_top).max(0.0) as f32, n(self.pad_bottom).max(0.0) as f32, n(self.pad_x).max(0.0) as f32);
        let mut auto_w = lines.iter().map(|l| measure(l).ceil()).fold(0.0f32, f32::max) + pad_x * 2.0;
        let mut auto_h = line_height * lines.len() as f32;
        if lh_add < 0.0 {
            auto_h += -lh_add / 2.0;
        }
        let calc_h = auto_h;
        if manual {
            auto_w = n(self.man_width) as f32 + pad_x * 2.0;
            if !e.bool(self.auto_height) {
                auto_h = n(self.man_height) as f32;
            }
        }
        let max_tex = e.cgl.max_tex_size as f32;
        let (w, mut h) = (auto_w.ceil().min(max_tex), auto_h.ceil().min(max_tex));
        let mut posy = match e.get(self.valign).as_str().as_str() {
            "Middle" => (h - calc_h) / 2.0,
            "Bottom" => h - calc_h,
            _ => 0.0,
        };
        posy += pad_y;
        h += pad_y + pad_y_bot;
        let (w, h) = ((w as usize).max(1), (h as usize).max(1));

        let mut cov = vec![0f32; w * h];
        let align = e.get(self.align).as_str();
        if let Some(f) = &font {
            for line in &lines {
                let lw = measure(line);
                let mut x = match align.as_str() {
                    "center" => w as f32 / 2.0 - lw / 2.0,
                    "right" => w as f32 - pad_x - lw,
                    _ => pad_x,
                };
                if manual {
                    x += ls;
                }
                fonts::fill_text_spaced(f, font_size, line, ls, x, posy + top, &mut cov, w, h);
                posy += line_height;
            }
        }

        // canvas: fillRect(background) then fillText(colour), stored premultiplied, uploaded
        // un-premultiplied (unpackAlpha false) and flipped
        let q = |v: f64| ((v * 255.0).floor().clamp(0.0, 255.0) / 255.0) as f32;
        let bg = [q(n(self.bg[0])), q(n(self.bg[1])), q(n(self.bg[2])), n(self.bg[3]).clamp(0.0, 1.0) as f32];
        let fg = [q(n(self.rgba[0])), q(n(self.rgba[1])), q(n(self.rgba[2])), n(self.rgba[3]).clamp(0.0, 1.0) as f32];
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            let src = &cov[(h - 1 - y) * w..][..w];
            for (x, c) in src.iter().enumerate() {
                let a = c * fg[3];
                let out_a = a + bg[3] * (1.0 - a);
                let px = &mut rgba[(y * w + x) * 4..][..4];
                for i in 0..3 {
                    let premul = fg[i] * a + bg[i] * bg[3] * (1.0 - a);
                    px[i] = if out_a > 0.0 { (premul / out_a * 255.0).round() as u8 } else { 0 };
                }
                px[3] = (out_a * 255.0).round() as u8;
            }
        }
        let filter = filter_from_linear(&e.get(self.filter).as_str());
        let wrap = match e.get(self.wrap).as_str().as_str() {
            "repeat" => Wrap::Repeat,
            "mirrored repeat" => Wrap::MirroredRepeat,
            _ => Wrap::ClampToEdge,
        };
        // cables re-creates the texture (createFromImage, a new uuid) only without "Reuse Texture" or
        // when the size changed; otherwise initTexture uploads into the existing one
        let same_size = e.texture(self.texture_out).is_some_and(|t| t.width == w as i32 && t.height == h as i32);
        let tex = if e.bool(self.reuse) && same_size {
            Texture::resized(&e.cgl.gl, w as i32, h as i32, filter, wrap, PixelFormat::Rgba8, Some(&rgba))
        } else {
            Texture::new(&e.cgl.gl, w as i32, h as i32, filter, wrap, PixelFormat::Rgba8, Some(&rgba))
        };
        e.set_num(self.out_aspect, w as f64 / h as f64);
        e.set_num(self.out_ratio, h as f64 / w as f64);
        e.set_num(self.out_lines, lines.len() as f64);
        e.set_texture(self.texture_out, Some(tex));
    }
}

fn filter_from_linear(s: &str) -> Filter {
    match s {
        "nearest" => Filter::Nearest,
        "mipmap" => Filter::Mipmap,
        _ => Filter::Linear,
    }
}

impl Op for TextTextureV6 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if self.color_ports.contains(&p) {
            if !e.bool(self.draw_mesh) || e.is_linked(self.texture_out) {
                self.needs_refresh = true;
            }
        } else if p != self.draw_mesh && p != self.mesh_scale {
            self.needs_refresh = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.cgl.fonts.version != self.font_version {
            self.font_version = e.cgl.fonts.version;
            self.needs_refresh = true;
        }
        if self.needs_refresh {
            self.refresh(e);
        }
        if e.bool(self.draw_mesh) {
            if self.mesh.is_none() {
                let mut g = Geometry::default();
                g.vertices = vec![1.0, 1.0, 0.0, -1.0, 1.0, 0.0, 1.0, -1.0, 0.0, -1.0, -1.0, 0.0];
                g.tex_coords = vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0];
                g.indices = vec![0, 1, 2, 2, 1, 3];
                g.normals = vec![0.0; 12];
                self.mesh = Some(Mesh::new(&e.cgl.gl, &g));
                e.cgl.state.vao = 0;
            }
            let s = e.num(self.mesh_scale) as f32;
            let aspect = e.num(self.out_aspect) as f32;
            e.cgl.shaders[self.shader].set_uniform("aspect", UniformValue::F1(aspect));
            e.cgl.push_blend_mode_normal(false);
            e.cgl.push_model_matrix();
            e.cgl.scale_model([s, s, s]);
            if let Some(t) = e.texture(self.texture_out) {
                e.cgl.set_texture(0, t.tex);
            }
            e.cgl.push_shader(self.shader);
            e.cgl.draw(self.mesh.as_ref().unwrap());
            e.cgl.pop_shader();
            e.cgl.pop_blend_mode();
            e.cgl.pop_model_matrix();
        }
        e.trigger(self.next);
    }
}

// --- text ----------------------------------------------------------------------------------------
// Canvas 2D stand-in for the older TextTexture versions: what they draw with fillRect, fillText
// and stroke, composited source-over like the browser canvas (premultiplied).

/// A canvas bitmap: premultiplied RGBA, row 0 at the top. `Canvas::new` is `canvas.width = w`
/// (transparent black).
struct Canvas {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

/// "rgba(" + Math.floor(r * 255) + "," ... + a + ")" as the ops build their fillStyle (straight alpha)
fn css_rgba(r: f64, g: f64, b: f64, a: f64) -> [f32; 4] {
    let c = |v: f64| ((v * 255.0).floor().clamp(0.0, 255.0) / 255.0) as f32;
    [c(r), c(g), c(b), a.clamp(0.0, 1.0) as f32]
}

const WHITE: [f32; 4] = [1.0; 4];
const DEBUG_RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

/// length of [a0, a1] inside the pixel [p, p + 1]
fn overlap(a0: f32, a1: f32, p: usize) -> f32 {
    (a1.min(p as f32 + 1.0) - a0.max(p as f32)).max(0.0)
}

impl Canvas {
    fn new(w: usize, h: usize) -> Canvas {
        Canvas { w, h, px: vec![[0.0; 4]; w * h] }
    }

    fn composite(&mut self, i: usize, cov: f32, color: [f32; 4]) {
        let a = color[3] * cov;
        let p = &mut self.px[i];
        for k in 0..3 {
            p[k] = color[k] * a + p[k] * (1.0 - a);
        }
        p[3] = a + p[3] * (1.0 - a);
    }

    /// pixel coverage of the axis-aligned rect [x0, x1] x [y0, y1], added into `cov` times `sign`
    fn rect_coverage(&self, x0: f32, y0: f32, x1: f32, y1: f32, cov: &mut [f32], sign: f32) {
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (px0, py0) = (x0.floor().max(0.0) as usize, y0.floor().max(0.0) as usize);
        let (px1, py1) = ((x1.ceil().max(0.0) as usize).min(self.w), (y1.ceil().max(0.0) as usize).min(self.h));
        for y in py0..py1 {
            let fy = overlap(y0, y1, y);
            for x in px0..px1 {
                cov[y * self.w + x] += sign * fy * overlap(x0, x1, x);
            }
        }
    }

    fn fill_coverage(&mut self, cov: &[f32], color: [f32; 4]) {
        for (i, &c) in cov.iter().enumerate() {
            if c > 0.0 {
                self.composite(i, c.min(1.0), color);
            }
        }
    }

    /// ctx.fillRect (also a stroked horizontal line with butt caps)
    fn fill_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, color: [f32; 4]) {
        let mut cov = vec![0f32; self.w * self.h];
        self.rect_coverage(x0, y0, x1, y1, &mut cov, 1.0);
        self.fill_coverage(&cov, color);
    }

    /// ctx.rect(x, y, w, h) + ctx.stroke() with lineWidth `lw` (miter joins: the outer box is square)
    fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, lw: f32, color: [f32; 4]) {
        let hw = lw / 2.0;
        let mut cov = vec![0f32; self.w * self.h];
        self.rect_coverage(x - hw, y - hw, x + w + hw, y + h + hw, &mut cov, 1.0);
        self.rect_coverage(x + hw, y + hw, x + w - hw, y + h - hw, &mut cov, -1.0);
        self.fill_coverage(&cov, color);
    }

    /// ctx.fillText(text, x, y) with textAlign `align`, `y` being the alphabetic baseline
    #[allow(clippy::too_many_arguments)]
    fn fill_text(&mut self, f: &fonts::LoadedFont, size: f32, ls: f32, text: &str, x: f32, y: f32, align: &str, color: [f32; 4]) {
        if size <= 0.0 || text.is_empty() {
            return;
        }
        let width = fonts::measure_spaced(f, size, text, ls);
        let x = match align {
            "center" => x - width / 2.0,
            "right" => x - width,
            _ => x,
        };
        let mut cov = vec![0f32; self.w * self.h];
        fonts::fill_text_spaced(f, size, text, ls, x, y, &mut cov, self.w, self.h);
        self.fill_coverage(&cov, color);
    }

    /// texture data as texImage2D gets it from the canvas: flipped (UNPACK_FLIP_Y), premultiplied
    /// or not (UNPACK_PREMULTIPLY_ALPHA), from the canvas' 8 bit premultiplied store
    fn to_rgba(&self, premultiplied: bool) -> Vec<u8> {
        let mut out = vec![0u8; self.w * self.h * 4];
        for y in 0..self.h {
            for x in 0..self.w {
                let p = self.px[(self.h - 1 - y) * self.w + x];
                let a8 = (p[3] * 255.0).round();
                let o = &mut out[(y * self.w + x) * 4..][..4];
                for k in 0..3 {
                    let c8 = (p[k] * 255.0).round().min(a8);
                    o[k] = if premultiplied {
                        c8 as u8
                    } else if a8 > 0.0 {
                        (c8 * 255.0 / a8).round().min(255.0) as u8
                    } else {
                        0
                    };
                }
                o[3] = a8 as u8;
            }
        }
        out
    }
}

/// ctx.font = weight + size + "px " + family, resolved like the canvas font shorthand
fn canvas_font(e: &mut Engine, family: &str, weight: &str) -> Option<Rc<fonts::LoadedFont>> {
    e.cgl.fonts.get_weight(family, fonts::css_weight(weight))
}

fn wrap_from(s: &str) -> Wrap {
    match s {
        "mirrored repeat" => Wrap::MirroredRepeat,
        "clamp to edge" => Wrap::ClampToEdge,
        _ => Wrap::Repeat,
    }
}

/// CGL.MESHES.getSimpleRect
pub(crate) fn simple_rect(e: &mut Engine) -> Mesh {
    let mut g = Geometry::default();
    g.vertices = vec![1.0, 1.0, 0.0, -1.0, 1.0, 0.0, 1.0, -1.0, 0.0, -1.0, -1.0, 0.0];
    g.tex_coords = vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0];
    g.indices = vec![0, 1, 2, 2, 1, 3];
    g.normals = vec![0.0; 12];
    let m = Mesh::new(&e.cgl.gl, &g);
    e.cgl.state.vao = 0;
    m
}

/// doRender's "Draw Mesh" part of TextTexture v3..v5: the texture on a rect, x scaled by aspect
fn draw_text_rect(e: &mut Engine, mesh: &mut Option<Mesh>, shader: ShaderId, tex: Option<Rc<Texture>>, scale: f32, aspect: f32) {
    if mesh.is_none() {
        *mesh = Some(simple_rect(e));
    }
    e.cgl.push_blend_mode_normal(false);
    e.cgl.push_model_matrix();
    e.cgl.scale_model([scale, scale, scale]);
    e.cgl.shaders[shader].set_uniform("aspect", UniformValue::F1(aspect));
    if let Some(t) = &tex {
        e.cgl.set_texture(0, t.tex);
    }
    e.cgl.push_shader(shader);
    e.cgl.draw(mesh.as_ref().unwrap());
    e.cgl.pop_shader();
    e.cgl.pop_blend_mode();
    e.cgl.pop_model_matrix();
}

fn text_texture_shader(b: &mut Builder, vert: &str, frag: &str) -> ShaderId {
    let mut s = Shader::new("texttexture", vert, frag);
    s.add_uniform(Stage::Frag, "tex", UniformValue::Tex(0));
    s.add_uniform(Stage::Vert, "aspect", UniformValue::F1(0.0));
    s.add_uniform(Stage::Frag, "a", UniformValue::F1(1.0));
    s.add_uniform(Stage::Frag, "color", UniformValue::F3([1.0; 3]));
    b.e.cgl.add_shader(s)
}

/// greedy word wrap of TextTexture v4..v6 (autoLineBreaks); v3 drops empty lines instead of keeping them
fn auto_line_breaks(lines: &[String], max: f64, keep_empty: bool, measure: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut out = String::new();
    for line in lines {
        if line.is_empty() {
            if keep_empty {
                out.push('\n');
            }
            continue;
        }
        let mut sum = 0.0f64;
        for w in line.split(' ').filter(|w| !w.is_empty()) {
            let ww = measure(&format!("{w} ")) as f64;
            sum += ww;
            if sum > max {
                out.push('\n');
                sum = ww;
            }
            out.push_str(w);
            out.push(' ');
        }
        out.push('\n');
    }
    out.split('\n').map(String::from).collect()
}

/// removeEmptyLines (TextTexture v4)
fn remove_trailing_empty(lines: &mut Vec<String>) {
    while lines.last().map(|l| l.is_empty() || l == "\n").unwrap_or(false) {
        lines.pop();
    }
}

/// "Maximize Size": shrink the font from the canvas width until all lines fit. Returns the
/// layout size and the size the canvas font ends up with (ctx.font ignores an invalid negative
/// size, so the last valid one stays).
fn maximize_font_size(
    f: Option<&fonts::LoadedFont>,
    lines: &[String],
    (w, h): (f64, f64),
    step: f64,
    max_count: f64,
    height_of: &dyn Fn(f64) -> f64,
    mut ctx_size: f64,
) -> (f64, f64) {
    let mut fs = w;
    let mut count = 0.0;
    loop {
        count += 1.0;
        if count > max_count {
            break;
        }
        fs -= step;
        if fs >= 0.0 {
            ctx_size = fs;
        }
        let max_w = lines.iter().map(|l| f.map(|f| fonts::measure(f, ctx_size as f32, l)).unwrap_or(0.0) as f64).fold(0.0, f64::max);
        if !(max_w > w || height_of(fs) > h) {
            break;
        }
    }
    (fs, ctx_size)
}

// Ops.Gl.Textures.TextTexture_v5 -----------------------------------------------------------------

struct TextTextureV5 {
    draw_mesh: PortId,
    mesh_scale: PortId,
    size_mode: PortId,
    man_width: PortId,
    man_height: PortId,
    auto_height: PortId,
    text: PortId,
    auto_breaks: PortId,
    font: PortId,
    weight: PortId,
    font_size: PortId,
    align: PortId,
    valign: PortId,
    letter_spacing: PortId,
    line_height_add: PortId,
    pad_top: PortId,
    pad_bottom: PortId,
    pad_x: PortId,
    filter: PortId,
    wrap: PortId,
    aniso: PortId,
    cache: PortId,
    debug: PortId,
    rgba: [PortId; 4],
    bg: [PortId; 4],
    next: PortId,
    out_ratio: PortId,
    texture_out: PortId,
    out_aspect: PortId,
    out_lines: PortId,
    shader: ShaderId,
    mesh: Option<Mesh>,
    needs_refresh: bool,
    /// the texture object was never uploaded to: its first initTexture still has unpackAlpha true
    tex_fresh: bool,
    /// tex = null (filter/wrap/anisotropic changed): the next refresh creates one with createFromImage
    tex_null: bool,
    /// the initial `new CGL.Texture(cgl)` (clamp to edge) is still in use
    tex_initial: bool,
    font_version: u64,
    /// fontImage canvas size (starts 2x2); a refresh that changes it calls reSize mid-refresh (canvas cleared, ctx state reset)
    canvas_size: (f64, f64),
}

pub fn text_texture_v5(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let draw_mesh = b.in_bool("Draw Mesh", true);
    let mesh_scale = b.in_float("Scale Mesh", 0.5);
    let size_mode = b.in_string("Size", "Auto");
    let man_width = b.in_float("Width", 512.0);
    let man_height = b.in_float("Height", 512.0);
    let auto_height = b.in_bool("Auto Height", true);
    let text = b.in_string("text", "cables");
    let auto_breaks = b.in_bool("Auto Line Breaks", true);
    let font = b.in_string("font", "Arial");
    let weight = b.in_string("weight", "normal");
    let font_size = b.in_float("fontSize", 300.0);
    let align = b.in_string("align", "center");
    let valign = b.in_string("Vertical align", "Top");
    let letter_spacing = b.in_float("Letter Spacing", 0.0);
    let line_height_add = b.in_float("Line Height Add", 0.0);
    let pad_top = b.in_float("Padding Y Top", 3.0);
    let pad_bottom = b.in_float("Padding Y Bottom", 3.0);
    let pad_x = b.in_float("Padding X", 0.0);
    let filter = b.in_string("filter", "linear");
    let wrap = b.in_string("Wrap", "clamp to edge");
    let aniso = b.in_string("Anisotropic", "0");
    let cache = b.in_bool("Reuse Texture", true);
    let debug = b.in_bool("Show Debug", false);
    b.in_bool("Redraw On Font Load", true);
    let rgba = [b.in_float("r", 1.0), b.in_float("g", 1.0), b.in_float("b", 1.0), b.in_float("Opacity", 1.0)];
    let bg = [b.in_float("background R", 0.0), b.in_float("background G", 0.0), b.in_float("background B", 0.0), b.in_float("background A", 1.0)];
    let next = b.out_trigger("Next");
    let out_ratio = b.out_number("Ratio");
    let texture_out = b.out_texture("texture");
    let out_aspect = b.out_number("Aspect");
    b.e.set_num(out_aspect, 1.0);
    let out_lines = b.out_number("Num Lines");
    let shader = text_texture_shader(
        b,
        include_str!("../../shaders/ops/Ops.Gl.Textures.TextTexture_v5/att_text.vert"),
        include_str!("../../shaders/ops/Ops.Gl.Textures.TextTexture_v5/att_text.frag"),
    );
    Box::new(TextTextureV5 {
        draw_mesh, mesh_scale, size_mode, man_width, man_height, auto_height, text, auto_breaks, font, weight, font_size,
        align, valign, letter_spacing, line_height_add, pad_top, pad_bottom, pad_x, filter, wrap, aniso, cache, debug, rgba, bg,
        next, out_ratio, texture_out, out_aspect, out_lines, shader, mesh: None, needs_refresh: true,
        tex_fresh: true, tex_null: false, tex_initial: true, font_version: 0, canvas_size: (2.0, 2.0),
    })
}

impl TextTextureV5 {
    fn refresh(&mut self, e: &mut Engine) {
        self.needs_refresh = false;
        let (family, weight) = (e.get(self.font).as_str(), e.get(self.weight).as_str());
        let font = canvas_font(e, &family, &weight);
        let n = |p: PortId| e.num(p);
        let font_size = n(self.font_size) as f32;
        let ls = n(self.letter_spacing) as f32;
        let measure = |s: &str| font.as_ref().map(|f| fonts::measure_spaced(f, font_size, s, ls)).unwrap_or(0.0);
        let manual = e.get(self.size_mode).as_str() == "Manual";

        let txt = e.get(self.text).as_str().replace("<br/>", "\n");
        let mut lines: Vec<String> = txt.split('\n').map(String::from).collect();
        let mut pad_y = n(self.pad_top).max(0.0);
        let pad_y_bot = n(self.pad_bottom);
        let pad_x = n(self.pad_x).max(0.0);
        if e.bool(self.auto_breaks) && manual && n(self.man_width) > 128.0 {
            lines = auto_line_breaks(&lines, n(self.man_width), true, &measure);
            if lines.last().map(|l| l.is_empty()).unwrap_or(false) {
                lines.pop();
            }
        }
        // measureText with textBaseline "top": actualBoundingBox relative to the em box top;
        // the Line Height Add is added on every line (as the op does)
        let lh_add = n(self.line_height_add);
        let mut one_line_height = 0f64;
        for l in &lines {
            let (asc, desc) = match &font {
                Some(f) => {
                    let (a, d) = fonts::ink_extent(f, font_size, l);
                    let top = f.top_baseline(font_size);
                    (a - top, d + top)
                }
                None => (0.0, 0.0),
            };
            one_line_height = one_line_height.max((asc.abs() + desc).ceil() as f64) + lh_add;
        }
        let mut auto_w = lines.iter().map(|l| measure(l) as f64).fold(0.0, f64::max);
        let mut auto_h = one_line_height * lines.len() as f64;
        auto_w += pad_x * 2.0;
        auto_h += pad_y + pad_y_bot;
        let calc_h = auto_h;
        if manual {
            auto_w = n(self.man_width) + pad_x * 2.0;
            if !e.bool(self.auto_height) {
                auto_h = n(self.man_height);
                pad_y = 0.0;
            }
        }
        let max_tex = e.cgl.max_tex_size as f64;
        let (w, h) = (auto_w.ceil().min(max_tex), auto_h.ceil().min(max_tex));
        let mut posy = match e.get(self.valign).as_str().as_str() {
            "Middle" => (h - calc_h) / 2.0,
            "Bottom" => h - calc_h,
            _ => pad_y,
        };
        let mut c = Canvas::new(w.max(1.0) as usize, h.max(1.0) as usize);
        // reSize() mid-refresh when the size changed: the canvas is cleared and the context state reset
        // (font "10px sans-serif", fillStyle black, textAlign start, textBaseline alphabetic, no letter spacing);
        // needsRefresh stays true so the next frame draws it properly
        let resized = self.canvas_size != (w, h);
        self.canvas_size = (w, h);
        if resized {
            self.needs_refresh = true;
        } else {
            let bg = css_rgba(n(self.bg[0]), n(self.bg[1]), n(self.bg[2]), n(self.bg[3]));
            c.fill_rect(0.0, 0.0, c.w as f32, c.h as f32, bg);
        }
        let fg = css_rgba(n(self.rgba[0]), n(self.rgba[1]), n(self.rgba[2]), n(self.rgba[3]));
        let align = e.get(self.align).as_str();
        let dbg = e.bool(self.debug);
        let reset_font = if resized { canvas_font(e, "sans-serif", "normal") } else { None };
        for l in &lines {
            let mut posx = match align.as_str() {
                "center" => c.w as f64 / 2.0,
                "right" => c.w as f64,
                _ => pad_x,
            };
            if manual {
                posx += ls as f64;
            }
            if resized {
                if let Some(f) = &reset_font {
                    c.fill_text(f, 10.0, 0.0, l, posx as f32, posy as f32, "left", [0.0, 0.0, 0.0, 1.0]);
                }
            } else if let Some(f) = &font {
                let top = f.top_baseline(font_size);
                c.fill_text(f, font_size, ls, l, posx as f32, posy as f32 + top, &align, fg);
            }
            if dbg {
                c.fill_rect(0.0, posy as f32 - 0.5, 21000.0, posy as f32 + 0.5, DEBUG_RED);
            }
            posy += one_line_height;
        }

        let filter = filter_from_linear(&e.get(self.filter).as_str());
        let recreate = !e.bool(self.cache) || self.tex_null;
        if recreate {
            self.tex_initial = false;
        }
        let premultiplied = recreate || self.tex_fresh;
        let wrap = if self.tex_initial { Wrap::ClampToEdge } else { wrap_from(&e.get(self.wrap).as_str()) };
        self.tex_fresh = false;
        self.tex_null = false;
        let tex = Texture::new(&e.cgl.gl, c.w as i32, c.h as i32, filter, wrap, PixelFormat::Rgba8, Some(&c.to_rgba(premultiplied)));
        e.set_num(self.out_aspect, c.w as f64 / c.h as f64);
        e.set_num(self.out_ratio, c.h as f64 / c.w as f64);
        e.set_num(self.out_lines, lines.len() as f64);
        e.set_texture(self.texture_out, Some(tex));
    }
}

impl Op for TextTextureV5 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.filter || p == self.wrap || p == self.aniso {
            self.tex_null = true;
            self.needs_refresh = true;
        } else if self.rgba.contains(&p) || self.bg.contains(&p) {
            if !e.bool(self.draw_mesh) || e.is_linked(self.texture_out) {
                self.needs_refresh = true;
            }
        } else if p != self.draw_mesh && p != self.mesh_scale {
            self.needs_refresh = true;
        }
    }

    fn link_changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.texture_out && e.is_linked(self.texture_out) {
            self.needs_refresh = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.cgl.fonts.version != self.font_version {
            self.font_version = e.cgl.fonts.version;
            self.needs_refresh = true;
        }
        if self.needs_refresh {
            self.refresh(e);
        }
        if e.bool(self.draw_mesh) {
            let tex = e.texture(self.texture_out);
            let (s, aspect) = (e.num(self.mesh_scale) as f32, e.num(self.out_aspect) as f32);
            draw_text_rect(e, &mut self.mesh, self.shader, tex, s, aspect);
        }
        e.trigger(self.next);
    }
}

// Ops.Gl.Textures.TextTexture_v3 / _v4 -------------------------------------------------------------

struct TextTextureV34 {
    v4: bool,
    text: PortId,
    font: PortId,
    weight: Option<PortId>,
    maximize: PortId,
    font_size: PortId,
    line_distance: PortId,
    line_offset: Option<PortId>,
    debug: Option<PortId>,
    limit_lines: PortId,
    size_mode: Option<PortId>,
    tex_width: PortId,
    tex_height: PortId,
    filter: PortId,
    wrap: Option<PortId>,
    aniso: PortId,
    align: PortId,
    valign: PortId,
    border: Option<PortId>,
    cache: PortId,
    draw_mesh: PortId,
    mesh_scale: PortId,
    hard: PortId,
    opacity: PortId,
    rgb: [PortId; 3],
    next: PortId,
    out_ratio: PortId,
    texture_out: PortId,
    out_aspect: PortId,
    out_lines: Option<PortId>,
    shader: ShaderId,
    mesh: Option<Mesh>,
    needs_refresh: bool,
    canvas_w: usize,
    /// tex = null or no texture yet: the next refresh makes one with createFromImage (unpackAlpha true)
    tex_null: bool,
    font_version: u64,
}

pub fn text_texture_v3(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let text = b.in_string("text", "cables");
    let font = b.in_string("font", "Arial");
    let maximize = b.in_bool("Maximize Size", true);
    let font_size = b.in_float("fontSize", 30.0);
    let line_distance = b.in_float("line distance", 1.0);
    let limit_lines = b.in_float("Limit Lines", 0.0);
    let tex_width = b.in_float("texture width", 512.0);
    let tex_height = b.in_float("texture height", 128.0);
    let filter = b.in_string("filter", "linear");
    let aniso = b.in_string("Anisotropic", "0");
    let align = b.in_string("align", "center");
    let valign = b.in_string("vertical align", "center");
    let border = b.in_float("border", 0.0);
    let cache = b.in_bool("Reuse Texture", true);
    let draw_mesh = b.in_bool("Draw Mesh", true);
    let mesh_scale = b.in_float("Scale Mesh", 1.0);
    let hard = b.in_bool("Hard Edges", false);
    let opacity = b.in_float("Opacity", 1.0);
    let r = b.random();
    let rv = b.in_float("r", r);
    let g = b.random();
    let gv = b.in_float("g", g);
    let bl = b.random();
    let bv = b.in_float("b", bl);
    let next = b.out_trigger("Next");
    let out_ratio = b.out_number("Ratio");
    let texture_out = b.out_texture("texture");
    let out_aspect = b.out_number("Aspect");
    b.e.set_num(out_aspect, 1.0);
    let shader = text_texture_shader(
        b,
        include_str!("../../shaders/ops/Ops.Gl.Textures.TextTexture_v3/att_text.vert"),
        include_str!("../../shaders/ops/Ops.Gl.Textures.TextTexture_v3/att_text.frag"),
    );
    Box::new(TextTextureV34 {
        v4: false, text, font, weight: None, maximize, font_size, line_distance, line_offset: None, debug: None, limit_lines,
        size_mode: None, tex_width, tex_height, filter, wrap: None, aniso, align, valign, border: Some(border), cache,
        draw_mesh, mesh_scale, hard, opacity, rgb: [rv, gv, bv], next, out_ratio, texture_out, out_aspect, out_lines: None,
        shader, mesh: None, needs_refresh: true, canvas_w: 300, tex_null: true, font_version: 0,
    })
}

pub fn text_texture_v4(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let text = b.in_string("text", "cables");
    let font = b.in_string("font", "Arial");
    let weight = b.in_string("weight", "normal");
    let maximize = b.in_bool("Maximize Size", true);
    let font_size = b.in_float("fontSize", 30.0);
    let line_distance = b.in_float("Line Height", 1.0);
    let line_offset = b.in_float("Vertical Offset", 0.0);
    let debug = b.in_bool("Show Debug", false);
    let limit_lines = b.in_float("Limit Lines", 0.0);
    let size_mode = b.in_string("Size", "Manual");
    let tex_width = b.in_float("texture width", 512.0);
    let tex_height = b.in_float("texture height", 128.0);
    let filter = b.in_string("filter", "linear");
    let wrap = b.in_string("Wrap", "clamp to edge");
    let aniso = b.in_string("Anisotropic", "0");
    let align = b.in_string("align", "left");
    let valign = b.in_string("vertical align", "center");
    let cache = b.in_bool("Reuse Texture", true);
    let draw_mesh = b.in_bool("Draw Mesh", true);
    let mesh_scale = b.in_float("Scale Mesh", 1.0);
    let hard = b.in_bool("Hard Edges", false);
    let opacity = b.in_float("Opacity", 1.0);
    let rgb = [b.in_float("r", 1.0), b.in_float("g", 1.0), b.in_float("b", 1.0)];
    let next = b.out_trigger("Next");
    let out_ratio = b.out_number("Ratio");
    let texture_out = b.out_texture("texture");
    let out_aspect = b.out_number("Aspect");
    b.e.set_num(out_aspect, 1.0);
    let out_lines = b.out_number("Num Lines");
    let shader = text_texture_shader(
        b,
        include_str!("../../shaders/ops/Ops.Gl.Textures.TextTexture_v4/att_text.vert"),
        include_str!("../../shaders/ops/Ops.Gl.Textures.TextTexture_v4/att_text.frag"),
    );
    Box::new(TextTextureV34 {
        v4: true, text, font, weight: Some(weight), maximize, font_size, line_distance, line_offset: Some(line_offset),
        debug: Some(debug), limit_lines, size_mode: Some(size_mode), tex_width, tex_height, filter, wrap: Some(wrap), aniso,
        align, valign, border: None, cache, draw_mesh, mesh_scale, hard, opacity, rgb, next, out_ratio, texture_out,
        out_aspect, out_lines: Some(out_lines), shader, mesh: None, needs_refresh: true, canvas_w: 300, tex_null: true,
        font_version: 0,
    })
}

impl TextTextureV34 {
    /// getWidth()/getHeight(): "Auto" (v4) is the current viewport, else the texture size ports
    fn size(&self, e: &Engine) -> (f64, f64) {
        if self.size_mode.map(|p| e.get(p).as_str() == "Auto").unwrap_or(false) {
            return (e.cgl.viewport[2] as f64, e.cgl.viewport[3] as f64);
        }
        let (w, h) = (e.num(self.tex_width), e.num(self.tex_height));
        if self.v4 { (w.ceil(), h.ceil()) } else { (w, h) }
    }

    fn refresh(&mut self, e: &mut Engine) {
        self.needs_refresh = false;
        let (gw, gh) = self.size(e);
        // reSize(): canvas.width = getWidth()
        let mut c = Canvas::new((gw.max(0.0) as usize).max(1), (gh.max(0.0) as usize).max(1));
        self.canvas_w = c.w;
        let (cw, ch) = (c.w as f64, c.h as f64);
        let weight = self.weight.map(|p| e.get(p).as_str()).unwrap_or_else(|| "normal".into());
        let family = e.get(self.font).as_str();
        let font = canvas_font(e, &family, &weight);
        let n = |p: PortId| e.num(p);
        let mut font_size = n(self.font_size);
        let mut ctx_size = font_size;
        let color = if self.v4 { css_rgba(n(self.rgb[0]), n(self.rgb[1]), n(self.rgb[2]), n(self.opacity)) } else { WHITE };
        if let Some(bp) = self.border {
            let border = n(bp);
            if border > 0.0 {
                c.stroke_rect(0.0, 0.0, n(self.tex_width) as f32, n(self.tex_height) as f32, border as f32, WHITE);
            }
        }
        let txt = e.get(self.text).as_str().replace("<br/>", "\n");
        let mut lines: Vec<String> = txt.split('\n').map(String::from).collect();
        if self.v4 {
            remove_trailing_empty(&mut lines);
        }
        let ld = n(self.line_distance);
        let v4 = self.v4;
        let line_height = |fs: f64| if v4 { ld * fs } else { fs + ld };
        if e.bool(self.maximize) {
            let lines_n = lines.len() as f64;
            let height_of = move |fs: f64| if v4 { (fs + (lines_n - 1.0) * ld * fs) * 1.2 } else { lines_n * fs * 1.1 };
            let step = if v4 { 5.0 } else { 10.0 };
            (font_size, ctx_size) = maximize_font_size(font.as_deref(), &lines, (cw, ch), step, (gh + gw) / 2.0, &height_of, ctx_size);
        } else {
            if gw > 128.0 {
                let fs = ctx_size as f32;
                let measure = |s: &str| font.as_ref().map(|f| fonts::measure(f, fs, s)).unwrap_or(0.0);
                lines = auto_line_breaks(&lines, gw, v4, &measure);
            }
            if v4 {
                remove_trailing_empty(&mut lines);
            }
            let limit = n(self.limit_lines);
            if limit > 0.0 && lines.len() as f64 > limit {
                lines.truncate(limit as usize);
                if let Some(l) = lines.last_mut() {
                    l.push_str("...");
                }
            }
        }
        let valign = e.get(self.valign).as_str();
        let mut posy;
        if v4 {
            remove_trailing_empty(&mut lines);
            let text_height = font_size + (lines.len() as f64 - 1.0) * line_height(font_size);
            posy = self.line_offset.map(n).unwrap_or(0.0) * font_size;
            match valign.as_str() {
                "top" => posy += font_size,
                "center" => posy += ch / 2.0 - text_height / 2.0 + font_size,
                "bottom" => posy += ch - text_height + font_size,
                _ => {}
            }
        } else {
            posy = 0.0;
            let nl = lines.len() as f64;
            match valign.as_str() {
                "center" => posy = ch / 2.0 - ((nl - 1.5) * font_size + ld) / 2.0,
                "top" => posy = font_size,
                "bottom" => posy = ch - nl * (n(self.font_size) + ld),
                _ => {}
            }
        }
        let align = e.get(self.align).as_str();
        let dbg = self.debug.map(|p| e.bool(p)).unwrap_or(false);
        let (mut miny, mut maxy) = (999999f64, -999999f64);
        for l in &lines {
            let posx = match align.as_str() {
                "center" => cw / 2.0,
                "right" => cw,
                _ => 0.0,
            };
            if let Some(f) = &font {
                c.fill_text(f, ctx_size as f32, 0.0, l, posx as f32, posy as f32, &align, color);
            }
            miny = miny.min(posy - font_size);
            maxy = maxy.max(posy);
            if dbg {
                c.fill_rect(0.0, posy as f32 - 0.5, 21000.0, posy as f32 + 0.5, DEBUG_RED);
            }
            posy += line_height(font_size);
        }
        if dbg {
            c.stroke_rect(0.0, miny as f32, cw as f32 - 3.0, (maxy - miny) as f32, 3.0, DEBUG_RED);
        }

        e.set_num(self.out_ratio, ch / cw);
        if let Some(p) = self.out_lines {
            e.set_num(p, lines.len() as f64);
        }
        let filter = filter_from_linear(&e.get(self.filter).as_str());
        // v3 sets unpackAlpha = true again after every upload; v4 only uploads premultiplied into a
        // texture fresh from createFromImage
        let premultiplied = !v4 || self.tex_null || !e.bool(self.cache);
        self.tex_null = false;
        let wrap = self.wrap.map(|p| wrap_from(&e.get(p).as_str())).unwrap_or(Wrap::ClampToEdge);
        let tex = Texture::new(&e.cgl.gl, c.w as i32, c.h as i32, filter, wrap, PixelFormat::Rgba8, Some(&c.to_rgba(premultiplied)));
        e.set_num(self.out_aspect, cw / ch);
        e.set_texture(self.texture_out, Some(tex));
    }
}

impl Op for TextTextureV34 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.hard {
            let on = e.bool(self.hard);
            e.cgl.shaders[self.shader].toggle_define("HARD_EDGE", on);
        } else if p == self.filter || p == self.aniso || Some(p) == self.wrap {
            self.tex_null = true;
            self.needs_refresh = true;
        } else if self.rgb.contains(&p) || p == self.opacity {
            if self.v4 && (!e.bool(self.draw_mesh) || e.is_linked(self.texture_out)) {
                self.needs_refresh = true;
            }
        } else if p != self.draw_mesh && p != self.mesh_scale && Some(p) != self.size_mode && Some(p) != self.debug {
            self.needs_refresh = true;
        }
    }

    fn link_changed(&mut self, e: &mut Engine, p: PortId) {
        if self.v4 && p == self.texture_out && e.is_linked(self.texture_out) {
            self.needs_refresh = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.cgl.fonts.version != self.font_version {
            self.font_version = e.cgl.fonts.version;
            self.needs_refresh = true;
        }
        if self.canvas_w as f64 != self.size(e).0 {
            self.needs_refresh = true;
        }
        if self.needs_refresh {
            self.refresh(e);
        }
        if e.bool(self.draw_mesh) {
            {
                let (a, rgb) = (e.num(self.opacity) as f32, self.rgb.map(|p| e.num(p) as f32));
                let sh = &mut e.cgl.shaders[self.shader];
                sh.set_uniform("a", UniformValue::F1(a));
                sh.set_uniform("color", UniformValue::F3(rgb));
            }
            let tex = e.texture(self.texture_out);
            let (s, aspect) = (e.num(self.mesh_scale) as f32, e.num(self.out_aspect) as f32);
            draw_text_rect(e, &mut self.mesh, self.shader, tex, s, aspect);
        }
        e.trigger(self.next);
    }
}

// Ops.Gl.Textures.TextTexture / _v2 -----------------------------------------------------------------

/// The first TextTexture versions: no render port, the texture is redrawn right when a port changes.
struct TextTextureV12 {
    v1: bool,
    refresh_in: PortId,
    text: PortId,
    font: PortId,
    maximize: PortId,
    font_size: PortId,
    line_distance: PortId,
    tex_width: PortId,
    tex_height: PortId,
    align: PortId,
    valign: PortId,
    border: PortId,
    cache: PortId,
    out_ratio: PortId,
    texture_out: PortId,
    loaded: bool,
    font_version: u64,
}

pub fn text_texture_v1(b: &mut Builder) -> Box<dyn Op> {
    let text = b.in_string("text", "cables");
    let font_size = b.in_float("fontSize", 30.0);
    let maximize = b.in_bool("Maximize Size", false);
    let tex_width = b.in_float("texture width", 512.0);
    let tex_height = b.in_float("texture height", 512.0);
    let align = b.in_string("align", "center");
    let valign = b.in_string("vertical align", "center");
    let font = b.in_string("font", "Arial");
    let line_distance = b.in_float("line distance", 1.0);
    let border = b.in_float("border", 0.0);
    let refresh_in = b.in_trigger("Refresh");
    let cache = b.in_bool("Reuse Texture", true);
    let texture_out = b.out_texture("texture");
    let out_ratio = b.out_number("Ratio");
    b.before_frame();
    Box::new(TextTextureV12 {
        v1: true, refresh_in, text, font, maximize, font_size, line_distance, tex_width, tex_height, align, valign, border, cache,
        out_ratio, texture_out, loaded: false, font_version: 0,
    })
}

pub fn text_texture_v2(b: &mut Builder) -> Box<dyn Op> {
    let text = b.in_string("text", "cables");
    let refresh_in = b.in_trigger("Refresh");
    let font = b.in_string("font", "Arial");
    let maximize = b.in_bool("Maximize Size", false);
    let font_size = b.in_float("fontSize", 30.0);
    let line_distance = b.in_float("line distance", 1.0);
    let tex_width = b.in_float("texture width", 512.0);
    let tex_height = b.in_float("texture height", 512.0);
    let align = b.in_string("align", "center");
    let valign = b.in_string("vertical align", "center");
    let border = b.in_float("border", 0.0);
    let cache = b.in_bool("Reuse Texture", true);
    let out_ratio = b.out_number("Ratio");
    let texture_out = b.out_texture("texture");
    b.before_frame();
    Box::new(TextTextureV12 {
        v1: false, refresh_in, text, font, maximize, font_size, line_distance, tex_width, tex_height, align, valign, border, cache,
        out_ratio, texture_out, loaded: false, font_version: 0,
    })
}

impl TextTextureV12 {
    fn refresh(&mut self, e: &mut Engine) {
        self.font_version = e.cgl.fonts.version;
        let (tw, th) = (e.num(self.tex_width), e.num(self.tex_height));
        let mut c = Canvas::new((tw.max(0.0) as usize).max(1), (th.max(0.0) as usize).max(1));
        let (cw, ch) = (c.w as f64, c.h as f64);
        let family = e.get(self.font).as_str();
        let font = canvas_font(e, &family, "normal");
        let n = |p: PortId| e.num(p);
        let mut font_size = n(self.font_size);
        let mut ctx_size = font_size;
        let border = n(self.border);
        if border > 0.0 {
            c.stroke_rect(0.0, 0.0, tw as f32, th as f32, border as f32, WHITE);
        }
        // both versions replace "<br/>" and then overwrite that result with the "<br>" replacement
        let txt = e.get(self.text).as_str().replace("<br>", "\n");
        let lines: Vec<String> = txt.split('\n').map(String::from).collect();
        let nl = lines.len() as f64;
        if e.bool(self.maximize) {
            let max_count = if self.v1 { 300.0 } else { (th + tw) / 2.0 };
            (font_size, ctx_size) = maximize_font_size(font.as_deref(), &lines, (cw, ch), 10.0, max_count, &|fs| nl * fs * 1.1, ctx_size);
        }
        let ld = n(self.line_distance);
        let mut posy = match e.get(self.valign).as_str().as_str() {
            "center" => ch / 2.0 - ((nl - 1.5) * font_size + ld) / 2.0,
            "top" => font_size,
            "bottom" => ch - nl * (n(self.font_size) + ld),
            _ => 0.0,
        };
        let align = e.get(self.align).as_str();
        let posx = match align.as_str() {
            "center" => Some(cw / 2.0),
            "left" => Some(0.0),
            "right" => Some(cw),
            _ => None,
        };
        for l in &lines {
            if let (Some(f), Some(x)) = (&font, posx) {
                c.fill_text(f, ctx_size as f32, 0.0, l, x as f32, posy as f32, &align, WHITE);
            }
            posy += font_size + ld;
        }
        e.set_num(self.out_ratio, ch / cw);
        let filter = if self.v1 { Filter::Mipmap } else { Filter::Linear };
        let tex = Texture::new(&e.cgl.gl, c.w as i32, c.h as i32, filter, Wrap::ClampToEdge, PixelFormat::Rgba8, Some(&c.to_rgba(true)));
        e.set_texture(self.texture_out, Some(tex));
    }
}

impl Op for TextTextureV12 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if self.loaded && p != self.cache {
            self.refresh(e);
        }
    }

    fn patch_loaded(&mut self, e: &mut Engine) {
        self.loaded = true;
        self.refresh(e);
    }

    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.refresh_in {
            self.refresh(e);
        }
    }

    /// patch event "fontLoaded" (v2) / the browser swapping in a loaded font (v1): refresh()
    fn before_frame(&mut self, e: &mut Engine, _now: f64) {
        if self.loaded && e.cgl.fonts.version != self.font_version {
            self.refresh(e);
        }
    }
}

// Ops.Html.FontFile / FontFile_v2 --------------------------------------------------------------------

/// Adds a font file to document.fonts under a family name. The browser loads it asynchronously
/// and reports "Loaded" when done; here the file is read right away and the outputs follow at the
/// next frame.
struct FontFile {
    v2: bool,
    op: crate::engine::OpId,
    file: PortId,
    family: PortId,
    active: Option<PortId>,
    out_loaded: PortId,
    loaded_trigger: PortId,
    /// family of the FontFace currently in document.fonts
    registered: Option<String>,
    /// a load finished (success?): reported at the next frame
    pending: Option<bool>,
}

pub fn font_file(b: &mut Builder) -> Box<dyn Op> {
    let file = b.in_string("file", "");
    let family = b.in_string("family", "");
    let out_loaded = b.out_number("Loaded");
    let loaded_trigger = b.out_trigger("Loaded Trigger");
    Box::new(FontFile { v2: false, op: b.op, file, family, active: None, out_loaded, loaded_trigger, registered: None, pending: None })
}

pub fn font_file_v2(b: &mut Builder) -> Box<dyn Op> {
    let file = b.in_string("file", "");
    let family = b.in_string("family", "");
    let active = b.in_bool("Active", true);
    let out_loaded = b.out_number("Loaded");
    let loaded_trigger = b.out_trigger("Loaded Trigger");
    Box::new(FontFile { v2: true, op: b.op, file, family, active: Some(active), out_loaded, loaded_trigger, registered: None, pending: None })
}

impl FontFile {
    /// addStyle()
    fn add_style(&mut self, e: &mut Engine) {
        if self.v2 {
            if let Some(old) = self.registered.take() {
                e.cgl.fonts.unregister(&old);
            }
            if !self.active.map(|p| e.bool(p)).unwrap_or(true) {
                return;
            }
        }
        let (file, family) = (e.get(self.file).as_str(), e.get(self.family).as_str());
        if file.is_empty() || family.is_empty() {
            return;
        }
        let res = match super::textures::resolve_asset(e, &file) {
            Some(path) => e.cgl.fonts.register(&family, &path),
            None => Err(format!("file not found: {}", file)),
        };
        match res {
            Ok(()) => {
                self.registered = Some(family);
                self.pending = Some(true);
            }
            Err(err) => {
                e.log.push(format!("FontFile: {}", err));
                self.pending = Some(false);
            }
        }
        e.add_next_frame_once(self.op);
    }
}

impl Op for FontFile {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.file {
            e.set_num(self.out_loaded, 0.0);
        }
        self.add_style(e);
    }

    fn frame_once(&mut self, e: &mut Engine) {
        match self.pending.take() {
            Some(true) => {
                e.set_num(self.out_loaded, 1.0);
                e.trigger(self.loaded_trigger);
            }
            // FontFile_v2 also reports Loaded after a failed load
            Some(false) if self.v2 => e.set_num(self.out_loaded, 1.0),
            _ => {}
        }
    }
}
