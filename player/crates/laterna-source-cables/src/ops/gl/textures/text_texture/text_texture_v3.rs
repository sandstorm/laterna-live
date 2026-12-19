//! Ops.Gl.Textures.TextTexture_v3 / _v4

use crate::cgl::{Mesh, ShaderId, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::fonts;
use crate::texture::{PixelFormat, Texture, Wrap};
use super::canvas::{Canvas, DEBUG_RED, WHITE, canvas_font, css_rgba};
use super::line_breaks::{auto_line_breaks, maximize_font_size, remove_trailing_empty};
use super::text_drawing::{draw_text_rect, filter_from_linear, text_texture_shader, wrap_from};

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
        shader!("ops/Ops.Gl.Textures.TextTexture_v3/att_text.vert"),
        shader!("ops/Ops.Gl.Textures.TextTexture_v3/att_text.frag"),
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
        shader!("ops/Ops.Gl.Textures.TextTexture_v4/att_text.vert"),
        shader!("ops/Ops.Gl.Textures.TextTexture_v4/att_text.frag"),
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
        if e.cgl.fonts.version() != self.font_version {
            self.font_version = e.cgl.fonts.version();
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
