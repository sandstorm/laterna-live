//! Ops.Gl.Textures.TextTexture_v6

use crate::cgl::{Geometry, Mesh, Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::fonts;
use crate::texture::{PixelFormat, Texture, Wrap};
use super::line_breaks::js_trim;
use super::text_drawing::filter_from_linear;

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
        shader!("ops/Ops.Gl.Textures.TextTexture_v6/att_text.vert"),
        shader!("ops/Ops.Gl.Textures.TextTexture_v6/att_text.frag"),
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
        if e.cgl.fonts.version() != self.font_version {
            self.font_version = e.cgl.fonts.version();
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
