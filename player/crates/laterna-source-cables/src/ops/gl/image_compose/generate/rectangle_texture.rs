use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::f2;

pub static RECTANGLE_TEXTURE_V5: Spec = Spec {
    name: "textureeffect rectangle",
    frag: shader!("ops/Ops.Gl.ImageCompose.RectangleTexture_v5/att_rectangle.frag"),
    ports: &[
        P::Trigger("render"), P::Float("Amount", 1.0), P::Blend("Blend Mode"), P::AlphaMask, P::Str("Coordinates", "0-1"), P::Bool("Center", false),
        P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Inner", 0.0), P::Float("Width", 0.25), P::Float("Height", 0.25), P::Float("Rotate", 0.0),
        P::Float("roundness", 0.0), P::Float("r", 1.0), P::Float("g", 1.0), P::Float("b", 1.0), P::Float("a", 1.0), P::Texture("Map Texture"),
        P::Float("Start X", 0.0), P::Float("Start Y", 0.0), P::Float("Map Width", 1.0), P::Float("Map Height", 1.0), P::Texture("Mask"),
        P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("texMap", 1), U::Tex("texMask", 2), U::Computed("height"), U::Computed("width"), U::Computed("x"), U::Computed("y"),
        U::F("inner", "Inner"), U::F("rotate", "Rotate"), U::F("roundness", "roundness"), U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::F("a", "a"),
        U::Computed("mapPos"), U::Computed("mapSize"), U::F("amount", "Amount"), U::Computed("aspect"),
    ],
    textures: &[(1, "Map Texture"), (2, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("CENTER", c.bool("Center"));
        s.toggle_define("HAS_TEXMAP", c.linked("Map Texture"));
        s.toggle_define("HAS_TEXMASK", c.linked("Mask"));
        // updateDefines runs on Coordinates.onLinkChanged only (not on value changes)
        s.toggle_define("COORDS_PIXELS", c.linked("Coordinates") && c.str("Coordinates") == "Pixel");
    },
    pre: |c, s| {
        let mode = c.str("Coordinates");
        let (mut x, mut y, mut w, mut h) = (c.num("X"), c.num("Y"), c.num("Width"), c.num("Height"));
        if mode == "-1-1" {
            x = x / 2.0 + 0.5;
            y = y / 2.0 + 0.5;
            w /= 2.0;
            h /= 2.0;
        }
        if mode == "Pixel" {
            let (tw, th) = (c.src.width as f64, c.src.height as f64);
            x /= tw;
            y /= th;
            w /= tw;
            h /= th;
        }
        for (n, v) in [("x", x), ("y", y), ("width", w), ("height", h)] {
            s.set_uniform(n, UniformValue::F1(v as f32));
        }
        // the mapped -1-1 map coordinates are computed but never sent in the JS op
        f2(c, s, "mapPos", "Start X", "Start Y");
        f2(c, s, "mapSize", "Map Width", "Map Height");
        // aspect is never set by the JS op: stays 1
        s.set_uniform("aspect", UniformValue::F1(1.0));
        true
    },
};
