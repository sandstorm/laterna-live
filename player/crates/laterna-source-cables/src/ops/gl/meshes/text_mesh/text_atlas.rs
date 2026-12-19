//! Shared glyph atlas per font (CABLES.OpTextureMeshCanvas)

use std::collections::HashMap;
use std::rc::Rc;
use crate::engine::Engine;
use crate::fonts;
use crate::texture::{Filter, PixelFormat, Texture, Wrap};

const ATLAS_SIZE: usize = 1024;

#[derive(Clone, Copy)]
pub(super) struct AtlasChar {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
}

#[derive(Default)]
pub(crate) struct Atlas {
    characters: Vec<char>,
    pub(super) chars: HashMap<char, AtlasChar>,
    pub(super) texture: Option<Rc<Texture>>,
    filter: Option<Filter>,
    /// font.lastChange: bumped on every re-render so other ops sharing the atlas rebuild meshes
    pub(super) version: u64,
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
    pub(super) fn generate(&mut self, e: &mut Engine, family: &str, text: &str, filter: Filter) {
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
