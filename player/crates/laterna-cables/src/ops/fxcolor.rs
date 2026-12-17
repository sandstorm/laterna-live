//! Color / channel-math ImageCompose effects that only set uniforms and draw their shader.
//! Specs for the generic `imagecompose::Effect`; ports in the JavaScript op's order.

use super::imagecompose::{new_effect, Ctx, Effect, Spec, P, U};
use crate::cgl::{Shader, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};

macro_rules! frag {
    ($op:literal, $file:literal) => {
        include_str!(concat!("../../shaders/ops/", $op, "/", $file))
    };
}

fn no_defines(_: &Ctx, _: &mut Shader) {}
fn no_pre(_: &Ctx, _: &mut Shader) -> bool {
    true
}

pub static VIBRANCE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Vibrance",
    frag: frag!("Ops.Gl.ImageCompose.Vibrance", "att_vibrance.frag"),
    ports: &[P::Trigger("Render"), P::OutTrigger("Trigger"), P::Float("amount", 2.0)],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "amount")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

static LUT_MAP: Spec = Spec {
    name: "Ops.Gl.ImageCompose.LUTMap",
    frag: frag!("Ops.Gl.ImageCompose.LUTMap", "att_lut.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.GammaCorrection_v2", "att_gamma.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Multiply texture", 1.0), P::Float("Gamma correction", 2.2), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("multiplyAmount", "Multiply texture"), U::F("gammaAmount", "Gamma correction")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: no_pre,
};

pub static COLOR_BALANCE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ColorBalance_v2",
    frag: frag!("Ops.Gl.ImageCompose.ColorBalance_v2", "att_colorbalance.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.Desaturate", "att_desaturate.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.Alpha", "att_clearAlpha.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.PixelColor", "att_pixelate.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.RgbToHsvTexture", "att_tonormal.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.ColorChannel_v3", "att_colorchannel.frag"),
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

pub static COLOR_MAP_RANGE: Spec = Spec {
    name: "colorMaprange",
    frag: frag!("Ops.Gl.ImageCompose.Math.ColorMapRange", "att_maprange.frag"),
    ports: &[P::Trigger("render"), P::Float("Old Min", 0.0), P::Float("Old Max", 1.0), P::Float("New Min", 0.0), P::Float("New Max", 1.0), P::Bool("Clamp", true), P::Bool("R", true), P::Bool("G", true), P::Bool("B", true), P::Bool("A", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("min1", "Old Min"), U::F("min2", "New Min"), U::F("max1", "Old Max"), U::F("max2", "New Max")],
    textures: &[],
    blend: None,
    defines: |c, s| {
        s.toggle_define("CH_R", c.bool("R"));
        s.toggle_define("CH_G", c.bool("G"));
        s.toggle_define("CH_B", c.bool("B"));
        s.toggle_define("CH_A", c.bool("A"));
        s.toggle_define("CLAMP", c.bool("Clamp"));
    },
    pre: no_pre,
};

pub static RGB_TRANSFORM_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Math.RgbTransform_v2",
    frag: frag!("Ops.Gl.ImageCompose.Math.RgbTransform_v2", "att_rgbmul.frag"),
    ports: &[
        P::Trigger("Render"),
        P::Bool("Translate", true), P::Float("Pos X", 0.0), P::Float("Pos Y", 0.0), P::Float("Pos Z", 0.0),
        P::Bool("Scale", true), P::Float("Scale X", 1.0), P::Float("Scale Y", 1.0), P::Float("Scale Z", 1.0),
        P::Bool("Rotate", true), P::Float("Rotation X", 1.0), P::Float("Rotation Y", 1.0), P::Float("Rotation Z", 1.0),
        P::Texture("Mask"), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("texMask", 1),
        U::F3("translate", ["Pos X", "Pos Y", "Pos Z"]), U::F3("scale", ["Scale X", "Scale Y", "Scale Z"]), U::F3("rot", ["Rotation X", "Rotation Y", "Rotation Z"]),
    ],
    textures: &[(1, "Mask")],
    blend: None,
    defines: |c, s| {
        s.toggle_define("MOD_MASK", c.texture("Mask"));
        s.toggle_define("DO_TRANS", c.bool("Translate"));
        s.toggle_define("DO_ROT", c.bool("Rotate"));
        s.toggle_define("DO_SCALE", c.bool("Scale"));
    },
    pre: no_pre,
};

pub static RGB_MATH: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Math.RgbMath",
    frag: frag!("Ops.Gl.ImageCompose.Math.RgbMath", "att_rgbmul.frag"),
    ports: &[
        P::Trigger("Render"), P::Str("Operation", "c*x"),
        P::Bool("R Active", true), P::Bool("G Active", true), P::Bool("B Active", true), P::Bool("A Active", false),
        P::Texture("Texture"), P::Float("r", 1.0), P::Float("g", 1.0), P::Float("b", 1.0), P::Float("a", 1.0), P::Float("Multiply Texture", 1.0),
        P::Texture("Mask"), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("texMask", 1), U::Tex("texValues", 2), U::F("mulTex", "Multiply Texture"),
        U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::F("a", "a"),
    ],
    textures: &[(1, "Mask"), (2, "Texture")],
    blend: None,
    defines: |c, s| {
        s.toggle_define("MOD_MASK", c.texture("Mask"));
        let o = c.str("Operation");
        for (def, name) in [
            ("MOD_OP_SUB_CX", "c-x"), ("MOD_OP_SUB_XC", "x-c"), ("MOD_OP_ADD", "c+x"), ("MOD_OP_MUL", "c*x"),
            ("MOD_OP_DIV_XC", "x/c"), ("MOD_OP_DIV_CX", "c/x"), ("MOD_OP_MODULO", "c%x"), ("MOD_OP_DISTANCE", "dist"),
        ] {
            s.toggle_define(def, o == name);
        }
        s.toggle_define("MOD_CHAN_R", c.bool("R Active"));
        s.toggle_define("MOD_CHAN_G", c.bool("G Active"));
        s.toggle_define("MOD_CHAN_B", c.bool("B Active"));
        s.toggle_define("MOD_CHAN_A", c.bool("A Active"));
        s.toggle_define("MOD_USE_VALUETEX", c.linked("Texture"));
    },
    pre: no_pre,
};

pub static NORMALIZE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Math.Normalize",
    frag: frag!("Ops.Gl.ImageCompose.Math.Normalize", "att_rgbmul.frag"),
    ports: &[P::Trigger("Render"), P::Float("Fade", 1.0), P::Float("Size", 1.0), P::Bool("Safe", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("fade", "Fade"), U::F("mul", "Size")],
    textures: &[],
    blend: None,
    defines: |c, s| s.toggle_define("SAFE", c.bool("Safe")),
    pre: no_pre,
};
