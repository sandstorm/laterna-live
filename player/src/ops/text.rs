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
}

pub fn text_mesh_v2(b: &mut Builder) -> Box<dyn Op> {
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
        e.set_num(self.out_width, max_width * e.num(self.scale));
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

impl Op for TextMeshV2 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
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
    shader: ShaderId,
    mesh: Option<Mesh>,
    needs_refresh: bool,
    /// bg/colour changes only redraw when the texture is used outside the op's own mesh
    color_ports: Vec<PortId>,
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
    b.in_bool("Reuse Texture", true);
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
        next, out_ratio, texture_out, out_aspect, out_lines, shader, mesh: None, needs_refresh: true, color_ports,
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
        let max_tex = 16384.0;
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
        let tex = Texture::new(&e.cgl.gl, w as i32, h as i32, filter, wrap, PixelFormat::Rgba8, Some(&rgba));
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
