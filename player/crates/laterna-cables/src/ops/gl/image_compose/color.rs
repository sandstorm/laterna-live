//! Ops.Gl.ImageCompose.*: colour and channel effects.

use crate::cgl::UniformValue;
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::{effect, Effect, new_effect, no_defines, no_pre, P, Spec, U};

// ---------------------------------------------------------------------------------------------
// Effect specs (ports / uniforms copied from the JavaScript ops)

pub static INVERT_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Invert_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Invert_v2/att_invert.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Bool("Mask Invert", false), P::Texture("Mask"), P::Bool("Invert R", true), P::Bool("Invert G", true), P::Bool("Invert B", true), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::Tex("texMask", 1)],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("USE_MASK", c.linked("Mask"));
        s.toggle_define("MASK_INVERT", c.bool("Mask Invert"));
        s.define("INVR", if c.bool("Invert R") { "1.0" } else { "0.0" });
        s.define("INVG", if c.bool("Invert G") { "1.0" } else { "0.0" });
        s.define("INVB", if c.bool("Invert B") { "1.0" } else { "0.0" });
    },
    pre: no_pre,
};

pub static COLOR_V2: Spec = Spec {
    name: "textureeffect color",
    frag: shader!("ops/Ops.Gl.ImageCompose.Color_v2/att_color.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Texture("Mask"), P::Bool("Mask Invert", false), P::Random("r"), P::Random("g"), P::Random("b"), P::Float("A", 1.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("mask", 1), U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::F("a", "A"), U::F("amount", "Amount")],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("MASK", c.linked("Mask"));
        s.toggle_define("INVERTMASK", c.bool("Mask Invert"));
    },
    pre: no_pre,
};

pub static BRIGHTNESS_CONTRAST: Spec = Spec {
    name: "brightnesscontrast",
    frag: shader!("ops/Ops.Gl.ImageCompose.BrightnessContrast/att_brightness_contrast.frag"),
    ports: &[P::Trigger("render"), P::Float("contrast", 0.5), P::Float("brightness", 0.5), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "contrast"), U::F("amountbright", "brightness")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static LEVELS_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Levels_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Levels_v2/att_levels.frag"),
    ports: &[P::Trigger("Render"), P::Float("In Min", 0.0), P::Float("Midpoint", 0.5), P::Float("In Max", 1.0), P::Float("Out Min", 0.0), P::Float("Out Max", 1.0), P::OutTrigger("Next")],
    uniforms: &[U::F("inMin", "In Min"), U::F("midPoint", "Midpoint"), U::F("inMax", "In Max"), U::F("outMin", "Out Min"), U::F("outMax", "Out Max"), U::Tex("tex", 0)],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static RGB_MULTIPLY: Spec = Spec {
    name: "Ops.Gl.ImageCompose.RgbMultiply",
    frag: shader!("ops/Ops.Gl.ImageCompose.RgbMultiply/att_rgbmul.frag"),
    ports: &[P::Trigger("render"), P::Float("r", 1.0), P::Float("g", 1.0), P::Float("b", 1.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("r", "r"), U::F("g", "g"), U::F("b", "b")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static POSTERIZE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Posterize_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Posterize_v2/att_posterize.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("levels", 2.0), P::OutTrigger("Trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("levels", "levels"), U::Computed("texWidth"), U::Computed("texHeight"), U::F("amount", "Amount")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("texWidth", UniformValue::F1(c.src.width as f32));
        s.set_uniform("texHeight", UniformValue::F1(c.src.height as f32));
        true
    },
};

// ---------------------------------------------------------------------------------------------
// Hue, ClampTexture_v2, ColorMap_v2, Noise.PerlinNoise_v2, Noise.CellularNoise_v2, Blur,
// FastBlur_v2

pub static HUE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Hue",
    frag: shader!("ops/Ops.Gl.ImageCompose.Hue/att_hue.frag"),
    ports: &[P::Trigger("render"), P::Float("hue", 1.0), P::Texture("Mask"), P::Texture("Offset"), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("texMask", 1), U::Tex("texOffset", 2), U::F("hue", "hue")],
    textures: &[(1, "Mask"), (2, "Offset")],
    blend: None,
    defines: |c, s| {
        // CGL.Shader defines HAS_TEXTURES when the shader has sampler uniforms
        s.define("HAS_TEXTURES", "");
        s.toggle_define("TEX_MASK", c.texture("Mask"));
        s.toggle_define("TEX_OFFSET", c.texture("Offset"));
    },
    pre: no_pre,
};

pub static CLAMP_TEXTURE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ClampTexture_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.ClampTexture_v2/att_clampShader.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Str("Mode", "Clamp"),
        P::Bool("R", true), P::Float("R Min", 0.0), P::Float("R Max", 1.0),
        P::Bool("G", true), P::Float("G Min", 0.0), P::Float("G Max", 1.0),
        P::Bool("B", true), P::Float("B Min", 0.0), P::Float("B Max", 1.0),
        P::OutTrigger("trigger"),
    ],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("minR", "R Min"), U::F("maxR", "R Max"), U::F("minG", "G Min"), U::F("maxG", "G Max"), U::F("minB", "B Min"), U::F("maxB", "B Max")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("CLAMP_R", c.bool("R"));
        s.toggle_define("CLAMP_G", c.bool("G"));
        s.toggle_define("CLAMP_B", c.bool("B"));
        let m = c.str("Mode");
        s.toggle_define("CLAMP", m == "Clamp");
        s.toggle_define("REMAP", m == "Remap");
        s.toggle_define("REMAP_SMOOTH", m == "Remap smooth");
    },
    pre: no_pre,
};

pub static COLOR_MAP_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ColorMap_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.ColorMap_v2/att_colormap.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Texture("Gradient"), P::Str("Method", "Luminance"), P::Float("Min", 0.0), P::Float("Max", 1.0), P::Float("Position", 0.5)],
    uniforms: &[U::Tex("tex", 0), U::Tex("gradient", 1), U::F("pos", "Position"), U::F("vmin", "Min"), U::F("vmax", "Max"), U::F("amount", "Amount")],
    textures: &[(1, "Gradient")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        let m = c.str("Method");
        s.toggle_define("METH_LUMI", m == "Luminance");
        s.toggle_define("METH_CHANNELS", m == "Channels");
    },
    pre: no_pre,
};

/// ColorMap_v2 returns before triggering on when no gradient texture is set.
struct ColorMapV2(Effect);

pub fn color_map_v2(b: &mut Builder) -> Box<dyn Op> {
    Box::new(ColorMapV2(new_effect(b, &COLOR_MAP_V2)))
}

impl Op for ColorMapV2 {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if e.cgl.current_effect.is_none() || e.texture(self.0.ports["Gradient"]).is_none() {
            return;
        }
        self.0.triggered(e, p);
    }
}

pub static VIBRANCE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Vibrance",
    frag: shader!("ops/Ops.Gl.ImageCompose.Vibrance/att_vibrance.frag"),
    ports: &[P::Trigger("Render"), P::OutTrigger("Trigger"), P::Float("amount", 2.0)],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "amount")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

static LUT_MAP: Spec = Spec {
    name: "Ops.Gl.ImageCompose.LUTMap",
    frag: shader!("ops/Ops.Gl.ImageCompose.LUTMap/att_lut.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Texture("LUT Image"), P::Float("Amount", 1.0)],
    uniforms: &[U::Tex("tex", 0), U::Tex("texLut", 1), U::F("amount", "Amount")],
    textures: &[(1, "LUT Image")],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

/// LUTMap returns before drawing *and* before triggering on when no LUT texture is set.
struct LutMap {
    fx: Effect,
    lut: PortId,
}

impl Op for LutMap {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if e.texture(self.lut).is_none() {
            return;
        }
        self.fx.triggered(e, p);
    }
}

pub fn lut_map(b: &mut Builder) -> Box<dyn Op> {
    let fx = new_effect(b, &LUT_MAP);
    let lut = fx.port("LUT Image");
    Box::new(LutMap { fx, lut })
}

pub static GAMMA_CORRECTION_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.GammaCorrection_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.GammaCorrection_v2/att_gamma.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Multiply texture", 1.0), P::Float("Gamma correction", 2.2), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("multiplyAmount", "Multiply texture"), U::F("gammaAmount", "Gamma correction")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: no_pre,
};

pub static COLOR_BALANCE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ColorBalance_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.ColorBalance_v2/att_colorbalance.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Str("Tone", "Highlights"), P::Float("r", 0.0), P::Float("g", 0.0), P::Float("b", 0.0)],
    uniforms: &[U::Tex("tex", 0), U::F("r", "r"), U::F("g", "g"), U::F("b", "b")],
    textures: &[],
    blend: None,
    // set in tone.onChange only; with the default "Highlights" no define is used by the shader either way
    defines: |c, s| {
        let t = c.str("Tone");
        s.toggle_define("TONE_HIGH", t == "Highlights");
        s.toggle_define("TONE_MID", t == "Midtones");
        s.toggle_define("TONE_LOW", t == "Shadows");
    },
    pre: no_pre,
};

pub static DESATURATE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Desaturate",
    frag: shader!("ops/Ops.Gl.ImageCompose.Desaturate/att_desaturate.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Float("amount", 1.0), P::Texture("Mask"), P::Bool("Invert Mask", false)],
    uniforms: &[U::Tex("tex", 0), U::Tex("mask", 1), U::F("amount", "amount")],
    textures: &[(1, "Mask")],
    blend: None,
    defines: |c, s| {
        s.toggle_define("INVERTMASK", c.bool("Invert Mask"));
        s.toggle_define("MASK", c.texture("Mask"));
    },
    pre: no_pre,
};

pub static ALPHA: Spec = Spec {
    name: "Alpha",
    frag: shader!("ops/Ops.Gl.ImageCompose.Alpha/att_clearAlpha.frag"),
    ports: &[P::Trigger("Render"), P::Float("Amount", 1.0), P::Str("Method", "Set"), P::Bool("Clamp", true), P::OutTrigger("Next")],
    uniforms: &[U::F("amount", "Amount"), U::Tex("tex", 0)],
    textures: &[],
    blend: None,
    defines: |c, s| {
        let m = c.str("Method");
        s.toggle_define("METH_NORM", m == "Set");
        s.toggle_define("METH_ADD", m == "Add");
        s.toggle_define("METH_SUB", m == "Sub");
        s.toggle_define("METH_MUL", m == "Mul");
        s.toggle_define("DO_CLAMP", c.bool("Clamp"));
    },
    pre: no_pre,
};

pub static PIXEL_COLOR: Spec = Spec {
    name: "Ops.Gl.ImageCompose.PixelColor",
    frag: shader!("ops/Ops.Gl.ImageCompose.PixelColor/att_pixelate.frag"),
    ports: &[P::Trigger("render"), P::Texture("Source Texture"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Pos X", 0.0), P::Float("Pos Y", 0.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("srcTex", 1), U::Computed("pixelPos"), U::F("amount", "Amount"), U::Tex("tex", 0)],
    textures: &[(1, "Source Texture")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("pixelPos", UniformValue::F2([c.num("Pos X") as f32, c.num("Pos Y") as f32]));
        true
    },
};

pub static RGB_TO_HSV_TEXTURE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.RgbToHsvTexture",
    frag: shader!("ops/Ops.Gl.ImageCompose.RgbToHsvTexture/att_tonormal.frag"),
    ports: &[P::Trigger("render"), P::Str("Output RGB", "HSB"), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0)],
    textures: &[],
    blend: None,
    defines: |c, s| {
        let m = c.str("Output RGB");
        s.toggle_define("OUT_HSB", m == "HSB");
        s.toggle_define("OUT_H", m == "Hue");
        s.toggle_define("OUT_S", m == "Sat");
        s.toggle_define("OUT_B", m == "Bright");
        s.toggle_define("OUT_SB", m == "Sat*Bright");
    },
    pre: no_pre,
};

pub static COLOR_CHANNEL_V3: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ColorChannel_v3",
    frag: shader!("ops/Ops.Gl.ImageCompose.ColorChannel_v3/att_colorchannel.frag"),
    ports: &[P::Trigger("render"), P::Str("ChannelR", "R"), P::Str("ChannelG", "G"), P::Str("ChannelB", "B"), P::Str("ChannelA", "A"), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0)],
    textures: &[],
    blend: None,
    defines: |c, s| {
        for (ch, port) in [("R", "ChannelR"), ("G", "ChannelG"), ("B", "ChannelB"), ("A", "ChannelA")] {
            let v = c.str(port);
            for opt in ["0", "1", "R", "G", "B", "A"] {
                s.toggle_define(&format!("CHANNEL_{ch}_{opt}"), v == opt);
            }
        }
    },
    pre: no_pre,
};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.ImageCompose.Alpha", |b| effect(b, &ALPHA));
    r.insert("Ops.Gl.ImageCompose.BrightnessContrast", |b| effect(b, &BRIGHTNESS_CONTRAST));
    r.insert("Ops.Gl.ImageCompose.ClampTexture_v2", |b| effect(b, &CLAMP_TEXTURE_V2));
    r.insert("Ops.Gl.ImageCompose.Color_v2", |b| effect(b, &COLOR_V2));
    r.insert("Ops.Gl.ImageCompose.ColorBalance_v2", |b| effect(b, &COLOR_BALANCE_V2));
    r.insert("Ops.Gl.ImageCompose.ColorChannel_v3", |b| effect(b, &COLOR_CHANNEL_V3));
    r.insert("Ops.Gl.ImageCompose.ColorMap_v2", color_map_v2);
    r.insert("Ops.Gl.ImageCompose.Desaturate", |b| effect(b, &DESATURATE));
    r.insert("Ops.Gl.ImageCompose.GammaCorrection_v2", |b| effect(b, &GAMMA_CORRECTION_V2));
    r.insert("Ops.Gl.ImageCompose.Hue", |b| effect(b, &HUE));
    r.insert("Ops.Gl.ImageCompose.Invert_v2", |b| effect(b, &INVERT_V2));
    r.insert("Ops.Gl.ImageCompose.Levels_v2", |b| effect(b, &LEVELS_V2));
    r.insert("Ops.Gl.ImageCompose.LUTMap", lut_map);
    r.insert("Ops.Gl.ImageCompose.PixelColor", |b| effect(b, &PIXEL_COLOR));
    r.insert("Ops.Gl.ImageCompose.Posterize_v2", |b| effect(b, &POSTERIZE_V2));
    r.insert("Ops.Gl.ImageCompose.RgbMultiply", |b| effect(b, &RGB_MULTIPLY));
    r.insert("Ops.Gl.ImageCompose.RgbToHsvTexture", |b| effect(b, &RGB_TO_HSV_TEXTURE));
    r.insert("Ops.Gl.ImageCompose.Vibrance", |b| effect(b, &VIBRANCE));
    r.insert("Ops.Gl.TextureEffects.BrightnessContrast", |b| effect(b, &BRIGHTNESS_CONTRAST));
    r.insert("Ops.Gl.TextureEffects.Hue", |b| effect(b, &HUE));
}
