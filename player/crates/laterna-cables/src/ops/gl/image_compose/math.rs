//! Ops.Gl.ImageCompose.Math.*: per-pixel arithmetic on textures.

use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::{effect, no_defines, no_pre, P, Spec, U};

pub static COLOR_MAP_RANGE: Spec = Spec {
    name: "colorMaprange",
    frag: shader!("ops/Ops.Gl.ImageCompose.Math.ColorMapRange/att_maprange.frag"),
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
    frag: shader!("ops/Ops.Gl.ImageCompose.Math.RgbTransform_v2/att_rgbmul.frag"),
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
    frag: shader!("ops/Ops.Gl.ImageCompose.Math.RgbMath/att_rgbmul.frag"),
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
    frag: shader!("ops/Ops.Gl.ImageCompose.Math.Normalize/att_rgbmul.frag"),
    ports: &[P::Trigger("Render"), P::Float("Fade", 1.0), P::Float("Size", 1.0), P::Bool("Safe", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("fade", "Fade"), U::F("mul", "Size")],
    textures: &[],
    blend: None,
    defines: |c, s| s.toggle_define("SAFE", c.bool("Safe")),
    pre: no_pre,
};

pub static MATH_ROUND: Spec = Spec {
    name: "texmodulo",
    frag: shader!("ops/Ops.Gl.ImageCompose.Math.Round/att_snap.frag"),
    ports: &[P::Trigger("render"), P::Float("Amount", 1.0), P::Float("Multiplier", 1.0), P::Str("name", "RGB"), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("mul", "Multiplier")],
    textures: &[],
    blend: None,
    defines: |c, s| {
        let ch = c.str("name");
        s.toggle_define("CHAN_R", ch == "R" || ch == "RGB");
        s.toggle_define("CHAN_G", ch == "G" || ch == "RGB");
        s.toggle_define("CHAN_B", ch == "B" || ch == "RGB");
        s.toggle_define("CHAN_A", ch == "A");
    },
    pre: no_pre,
};

pub static TEX_MATH_COMPARE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Math.TexMathCompare",
    frag: shader!("ops/Ops.Gl.ImageCompose.Math.TexMathCompare/att_logic.frag"),
    ports: &[P::Trigger("Render"), P::Str("Comparison", ">"), P::Str("Result", "0,1"), P::Float("Number", 1.0), P::Bool("R Active", true), P::Bool("G Active", true), P::Bool("B Active", true), P::Bool("A Active", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("val", "Number")],
    textures: &[],
    blend: None,
    defines: |c, s| {
        s.toggle_define("PASSVALUE", c.str("Result") == "0,pass");
        let comp = c.str("Comparison");
        s.toggle_define("COMP_GR", comp == ">");
        s.toggle_define("COMP_SM", comp == "<");
        s.toggle_define("COMP_EQ", comp == "==");
        s.toggle_define("MOD_CHAN_R", c.bool("R Active"));
        s.toggle_define("MOD_CHAN_G", c.bool("G Active"));
        s.toggle_define("MOD_CHAN_B", c.bool("B Active"));
        s.toggle_define("MOD_CHAN_A", c.bool("A Active"));
    },
    pre: no_pre,
};

pub static RGBE_TO_FLOAT32: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Math.RgbeToFloat32Texture",
    frag: shader!("ops/Ops.Gl.ImageCompose.Math.RgbeToFloat32Texture/att_rgbe2fp.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger")],
    uniforms: &[],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.ImageCompose.Math.ColorMapRange", |b| effect(b, &COLOR_MAP_RANGE));
    r.insert("Ops.Gl.ImageCompose.Math.Normalize", |b| effect(b, &NORMALIZE));
    r.insert("Ops.Gl.ImageCompose.Math.RgbeToFloat32Texture", |b| effect(b, &RGBE_TO_FLOAT32));
    r.insert("Ops.Gl.ImageCompose.Math.RgbMath", |b| effect(b, &RGB_MATH));
    r.insert("Ops.Gl.ImageCompose.Math.RgbTransform_v2", |b| effect(b, &RGB_TRANSFORM_V2));
    r.insert("Ops.Gl.ImageCompose.Math.Round", |b| effect(b, &MATH_ROUND));
    r.insert("Ops.Gl.ImageCompose.Math.TexMathCompare", |b| effect(b, &TEX_MATH_COMPARE));
}
