//! Ops.Gl.Textures.TextTexture_v5

use crate::cgl::{Mesh, ShaderId};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::fonts;
use crate::texture::{PixelFormat, Texture, Wrap};
use super::canvas::{Canvas, DEBUG_RED, canvas_font, css_rgba};
use super::line_breaks::auto_line_breaks;
use super::text_drawing::{draw_text_rect, filter_from_linear, text_texture_shader, wrap_from};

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
        shader!("ops/Ops.Gl.Textures.TextTexture_v5/att_text.vert"),
        shader!("ops/Ops.Gl.Textures.TextTexture_v5/att_text.frag"),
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
        if e.cgl.fonts.version() != self.font_version {
            self.font_version = e.cgl.fonts.version();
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
