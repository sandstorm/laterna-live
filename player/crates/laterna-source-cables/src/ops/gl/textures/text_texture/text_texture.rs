//! Ops.Gl.Textures.TextTexture / _v2

use crate::engine::{Builder, Engine, Op, PortId};
use crate::texture::{Filter, PixelFormat, Texture, Wrap};
use super::canvas::{Canvas, WHITE, canvas_font};
use super::line_breaks::maximize_font_size;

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
        self.font_version = e.cgl.fonts.version();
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
        if self.loaded && e.cgl.fonts.version() != self.font_version {
            self.refresh(e);
        }
    }
}
