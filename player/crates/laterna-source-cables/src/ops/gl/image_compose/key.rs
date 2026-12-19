//! Ops.Gl.ImageCompose.*: keying, masks, depth textures and RGBE packing.

use crate::cgl::UniformValue;
use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::{effect, no_defines, no_pre, P, Spec, SRC, U};

pub static CHROMA_KEY_ALPHA: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ChromaKeyAlpha",
    frag: shader!("ops/Ops.Gl.ImageCompose.ChromaKeyAlpha/att_chromakey.frag"),
    ports: &[P::Trigger("Render"), P::Float("WeightMul", 0.6), P::Random("R"), P::Random("G"), P::Random("B"), P::OutTrigger("Next")],
    uniforms: &[U::Tex("tex", 0), U::F3("color", ["R", "G", "B"]), U::F("weightMul", "WeightMul")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static LUMA_KEY_V3: Spec = Spec {
    name: "lumakey",
    frag: shader!("ops/Ops.Gl.ImageCompose.LumaKey_v3/att_lumakeyV2.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Bool("Invert", false), P::Bool("Black White", false), P::Bool("Remove Alpha", true), P::Bool("Remap", true), P::Float("Threshold low ", 0.5), P::Float("Threshold high", 1.0)],
    uniforms: &[U::Tex("tex", 0), U::F("threshholdLow", "Threshold low "), U::F("threshholdHigh", "Threshold high")],
    textures: &[],
    blend: None,
    defines: |c, s| {
        s.toggle_define("BLACKWHITE", c.bool("Black White"));
        s.toggle_define("INVERT", c.bool("Invert"));
        s.toggle_define("REMOVEALPHA", c.bool("Remove Alpha"));
        s.toggle_define("REMAP", c.bool("Remap"));
    },
    pre: no_pre,
};

pub static ALPHA_MASK_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.AlphaMask_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.AlphaMask_v2/att_alphamask.frag"),
    ports: &[P::Trigger("render"), P::Float("Amount", 1.0), P::Str("Method", "Override"), P::Bool("Invert", false), P::Texture("image"), P::OutTrigger("trigger"), P::Str("method", "luminance")],
    uniforms: &[U::Tex("tex", 0), U::Tex("image", 1), U::F("amount", "Amount")],
    textures: &[(1, "image")],
    blend: None,
    defines: |c, s| {
        let m = c.str("method");
        s.toggle_define("FROM_LUMINANCE", m == "luminance");
        s.toggle_define("FROM_ALPHA", m == "image alpha");
        s.toggle_define("FROM_RED", m == "red");
        s.toggle_define("FROM_GREEN", m == "green");
        // sic: the JavaScript op defines FROM_BLUR for "blue"
        s.toggle_define("FROM_BLUR", m == "blue");
        s.toggle_define("USE_TEXTURE", c.texture("image"));
        s.toggle_define("INVERT", c.bool("Invert"));
        let meth = c.str("Method");
        s.toggle_define("METH_MUL", meth == "Mul");
        s.toggle_define("METH_ADD", meth == "Add");
        s.toggle_define("METH_OVERRIDE", meth == "Override");
    },
    pre: no_pre,
};

pub static TEX_MATH_MODULO: Spec = Spec {
    name: "texmodulo",
    frag: shader!("ops/Ops.Gl.ImageCompose.TexMathModulo/att_invert.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Bool("Mask Invert", false), P::Texture("Mask"), P::Float("Amount", 1.0), P::Float("modulo", 1.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("modulo", "modulo"), U::Tex("texMask", 1)],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("USE_MASK", c.linked("Mask"));
        s.toggle_define("MASK_INVERT", c.bool("Mask Invert"));
    },
    pre: no_pre,
};

pub static FLOAT32_TO_RGBE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Float32ToRgbeTexture",
    frag: shader!("ops/Ops.Gl.ImageCompose.Float32ToRgbeTexture/att_rgbe2fp.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger")],
    uniforms: &[],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static DEPTH_TEXTURE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.DepthTexture_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.DepthTexture_v2/att_depthtexture.frag"),
    ports: &[P::Trigger("render"), P::Texture("image"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("farplane", 50.0), P::Float("nearplane", 0.1), P::Bool("Invert", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("texDepth", 0), U::Tex("texBase", 1), U::F("amount", "Amount"), U::F("f", "farplane"), U::F("n", "nearplane")],
    textures: &[(0, "image"), (1, SRC)],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| s.toggle_define("INVERT", c.bool("Invert")),
    pre: |c, _| c.texture("image"),
};

pub static DEPTH_TEXTURE_FOCUS_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.DepthTextureFocus_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.DepthTextureFocus_v2/att_depth_focus.frag"),
    ports: &[P::Trigger("render"), P::Texture("Depth Texture"), P::Float("Focus", 0.5), P::Float("Width", 0.2), P::Bool("Invert", false), P::Float("nearplane", 0.1), P::Float("farplane", 100.0), P::OutTrigger("trigger")],
    // the fragment shader samples `image` (unit 0) and has no aspectRatio uniform
    uniforms: &[U::Tex("depthTexture", 0), U::F("farPlane", "farplane"), U::F("nearPlane", "nearplane"), U::F("focus", "Focus"), U::F("width", "Width"), U::Computed("aspectRatio")],
    textures: &[(0, "Depth Texture")],
    blend: None,
    defines: |c, s| s.toggle_define("INVERT", c.bool("Invert")),
    pre: |c, s| {
        s.set_uniform("aspectRatio", UniformValue::F1(c.src.height as f32 / c.src.width as f32));
        c.texture("Depth Texture")
    },
};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.ImageCompose.AlphaMask_v2", |b| effect(b, &ALPHA_MASK_V2));
    r.insert("Ops.Gl.ImageCompose.ChromaKeyAlpha", |b| effect(b, &CHROMA_KEY_ALPHA));
    r.insert("Ops.Gl.ImageCompose.DepthTexture_v2", |b| effect(b, &DEPTH_TEXTURE_V2));
    r.insert("Ops.Gl.ImageCompose.DepthTextureFocus_v2", |b| effect(b, &DEPTH_TEXTURE_FOCUS_V2));
    r.insert("Ops.Gl.ImageCompose.Float32ToRgbeTexture", |b| effect(b, &FLOAT32_TO_RGBE));
    r.insert("Ops.Gl.ImageCompose.LumaKey_v3", |b| effect(b, &LUMA_KEY_V3));
    r.insert("Ops.Gl.ImageCompose.TexMathModulo", |b| effect(b, &TEX_MATH_MODULO));
}
