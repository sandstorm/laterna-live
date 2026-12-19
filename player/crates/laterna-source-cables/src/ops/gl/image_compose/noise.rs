//! Ops.Gl.ImageCompose.Noise.*: noise textures.

use crate::cgl::{Shader, UniformValue};
use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::{Ctx, effect, no_defines, no_pre, P, Spec, U};

fn set_f(s: &mut Shader, name: &str, v: f64) {
    s.set_uniform(name, UniformValue::F1(v as f32));
}

/// patch.freeTimer.get(): seconds since the patch started, 0 before the first frame
fn free_timer(c: &Ctx) -> f64 {
    c.e.free_timer()
}

/// the aspect uniform set from currentTextureEffect.aspectRatio before the pass
fn aspect(c: &Ctx, s: &mut Shader) -> bool {
    set_f(s, "aspect", c.aspect as f64);
    true
}

/// toggles NAME_R/_G/_B for an Offset X/Y/Z switch port
fn offset_defines(c: &Ctx, s: &mut Shader) {
    for (axis, port) in [("X", "Offset X"), ("Y", "Offset Y"), ("Z", "Offset Z")] {
        let v = c.str(port);
        for ch in ["R", "G", "B"] {
            s.toggle_define(&format!("OFFSET_{axis}_{ch}"), v == ch);
        }
    }
}

pub static TRIANGLE_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.TriangleNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.TriangleNoise_v2/att_trianglenoise.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Float("scale", 10.0), P::Float("angle", 0.0), P::Float("Add", 0.0), P::OutTrigger("Next")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("add", "Add"), U::F("scale", "scale"), U::F("angle", "angle"), U::Computed("ratio")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: no_defines,
    pre: |c, s| {
        set_f(s, "ratio", c.aspect as f64);
        true
    },
};

pub static VALUE_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.ValueNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.ValueNoise_v2/att_valuenoise3d.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Scale", 25.0), P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("z", "Z"), U::F("x", "X"), U::F("y", "Y"), U::F("scale", "Scale"), U::Computed("aspect"), U::F("amount", "Amount")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: aspect,
};

pub static GRAIN: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.Grain",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.Grain/att_noise.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 0.24), P::Bool("Animated", true), P::Bool("Normalize", false), P::Texture("Multiply"), P::OutTrigger("Next"),
        P::Float("Mean", 0.0), P::Float("Variance", 0.5), P::Float("Speed", 5.0),
    ],
    uniforms: &[U::F("amount", "Amount"), U::Computed("time"), U::F("variance", "Variance"), U::F("mean", "Mean"), U::Tex("tex", 0), U::Tex("texMul", 1)],
    textures: &[(1, "Multiply")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("HAS_MULMASK", c.texture("Multiply"));
        s.toggle_define("NORMALIZE", c.bool("Normalize"));
    },
    pre: |c, s| {
        set_f(s, "time", if c.bool("Animated") { free_timer(c) * c.num("Speed") } else { 0.0 });
        true
    },
};

pub static POLKA_DOT_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.PolkaDotNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.PolkaDotNoise_v2/att_polkadotnoise.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Bool("Square Look", false), P::Float("Threshold", 0.25), P::Float("Radius Low", 0.0), P::Float("Radius High", 1.0),
        P::Float("Scale", 14.0), P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::OutTrigger("Next"),
    ],
    uniforms: &[
        U::F("amount", "Amount"), U::Computed("time"), U::Tex("tex", 0), U::F("radius_low", "Radius Low"), U::F("radius_high", "Radius High"), U::F("X", "X"), U::F("Y", "Y"), U::F("Z", "Z"),
        U::F("scale", "Scale"), U::Computed("aspect"), U::F("threshhold", "Threshold"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| s.toggle_define("BOX", c.bool("Square Look")),
    pre: |c, s| {
        set_f(s, "time", 1.0);
        aspect(c, s)
    },
};

pub static GABOR_NOISE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.GaborNoise",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.GaborNoise/att_noise.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Str("Channels", "R"), P::Float("Phase", 0.0), P::Float("Scale", 10.0), P::Float("X", 0.0), P::Float("Y", 0.0),
        P::OutTrigger("Next"),
    ],
    uniforms: &[U::F("amount", "Amount"), U::F("scale", "Scale"), U::Computed("phase"), U::Computed("offset"), U::Tex("tex", 0)],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let ch = c.str("Channels");
        for n in ["R", "G", "B", "RGB"] {
            s.toggle_define(&format!("CHAN_{n}"), ch == n);
        }
    },
    pre: |c, s| {
        set_f(s, "phase", c.num("Phase") % 10.0);
        s.set_uniform("offset", UniformValue::F2([c.num("X") as f32, c.num("Y") as f32]));
        true
    },
};

pub static HEXAGON_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.HexagonNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.HexagonNoise_v2/att_hexnoise.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Bool("Loop", false), P::Bool("RGB", false), P::Float("Minimum value", 0.0), P::Float("Maximum value", 1.0),
        P::Float("Scale", 3.0), P::Bool("Orientation", false), P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::Float("Seed", 0.0), P::OutTrigger("Next"),
    ],
    uniforms: &[
        U::F("amount", "Amount"), U::Computed("time"), U::Tex("tex", 0), U::F("scale", "Scale"), U::F("addX", "X"), U::F("addY", "Y"), U::F("addZ", "Z"), U::F("seed2", "Seed"),
        U::F("minIn", "Minimum value"), U::F("maxIn", "Maximum value"), U::Computed("aspect"), U::Computed("_nextAspect"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("FLIP", c.bool("Orientation"));
        s.toggle_define("RGB", c.bool("RGB"));
        s.toggle_define("LOOP", c.bool("Loop"));
    },
    // the JS op sets the aspect uniform after drawing: each pass uses the previous pass's
    // aspect ratio (1 on the first). `_nextAspect` (not in the shader) carries it over.
    pre: |c, s| {
        let prev = match s.uniform_value("_nextAspect") {
            Some(UniformValue::F1(v)) if *v != 0.0 => *v,
            _ => 1.0,
        };
        set_f(s, "time", 1.0);
        s.set_uniform("aspect", UniformValue::F1(prev));
        set_f(s, "_nextAspect", c.aspect as f64);
        true
    },
};

pub static SHARDNOISE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.Shardnoise",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.Shardnoise/att_noise.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Float("sharpness", 0.22), P::Float("Scale", 10.0), P::Bool("Round", false), P::Str("Harmonics", "1"),
        P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::OutTrigger("Next"),
    ],
    uniforms: &[U::F("amount", "Amount"), U::F("scale", "Scale"), U::F("sharpness", "sharpness"), U::Computed("harmonics"), U::Computed("aspect"), U::F3("offset", ["X", "Y", "Z"]), U::Tex("tex", 0)],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("ROUND", c.bool("Round"));
        s.toggle_define("HARMONICS", c.str("Harmonics").parse::<f64>().unwrap_or(0.0) > 1.0);
    },
    pre: |c, s| {
        // uniform starts at 1 and follows parseFloat(Harmonics) on change
        set_f(s, "harmonics", c.str("Harmonics").parse::<f64>().unwrap_or(1.0));
        aspect(c, s)
    },
};

pub static VORONOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.Voronoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.Voronoise_v2/att_voronoise.frag"),
    ports: &[
        P::Trigger("Render"), P::OutTrigger("Trigger"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Float("Time", 0.0), P::Float("Movement", 0.0), P::Float("Num", 20.0),
        P::Float("seed", 0.0), P::Str("Fill", "Random"), P::Bool("Draw Isolines", false), P::Bool("Draw Distance", false), P::Float("Draw Center", 0.0),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::Computed("pX"), U::Computed("pY"), U::Computed("fill"), U::F("seed", "seed"), U::F("time", "Time"), U::F("movement", "Movement"),
        U::Computed("aspect"), U::Bool("drawIsoLines", "Draw Isolines"), U::Bool("drawDistance", "Draw Distance"), U::F("centerSize", "Draw Center"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| s.define("NUM", &format!("{}", c.num("Num") + 0.001)),
    pre: |c, s| {
        set_f(s, "pX", 1.0 / c.src.width as f64);
        set_f(s, "pY", 1.0 / c.src.height as f64);
        let fill = match c.str("Fill").as_str() {
            "Random" => 1,
            "Gradient" => 2,
            "Gray" => 3,
            _ => 0,
        };
        s.set_uniform("fill", UniformValue::I1(fill));
        aspect(c, s)
    },
};

pub static PIXEL_NOISE_V3: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.PixelNoise_v3",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.PixelNoise_v3/att_pixelnoise2.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Bool("Loop", false), P::Bool("RGB", false), P::Float("Minimum value", 0.0), P::Float("Maximum value", 1.0),
        P::Float("Num X", 10.0), P::Float("Num Y", 10.0), P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::Float("Seed", 0.0), P::Bool("Centered", false), P::OutTrigger("Next"),
    ],
    uniforms: &[
        U::F("amount", "Amount"), U::Computed("time"), U::Tex("tex", 0), U::F("numX", "Num X"), U::F("numY", "Num Y"), U::F("addX", "X"), U::F("addY", "Y"), U::F("addZ", "Z"), U::F("seed2", "Seed"),
        U::F("minIn", "Minimum value"), U::F("maxIn", "Maximum value"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("LOOP", c.bool("Loop"));
        s.toggle_define("RGB", c.bool("RGB"));
        s.toggle_define("CENTER", c.bool("Centered"));
    },
    pre: |_, s| {
        set_f(s, "time", 1.0);
        true
    },
};

pub static SIMPLEX_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.SimplexNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.SimplexNoise_v2/att_simplexnoise.frag"),
    ports: &[
        P::Trigger("render"), P::Texture("Mask"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Float("smoothness", 1.0), P::Str("Harmonics", "1"), P::Float("scale", 7.0),
        P::OutTrigger("trigger"), P::Float("x", 0.0), P::Float("y", 0.0), P::Float("time", 0.0), P::Texture("Offset"), P::Float("Offset Multiply", 1.0), P::Str("Offset X", "None"),
        P::Str("Offset Y", "None"), P::Str("Offset Z", "R"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("texOffsetZ", 1), U::Tex("texMask", 2), U::F("amount", "Amount"), U::F("smoothness", "smoothness"), U::F("scale", "scale"), U::F("x", "x"), U::F("y", "y"),
        U::Computed("aspect"), U::F("time", "time"), U::F("offMul", "Offset Multiply"), U::Computed("harmonics"),
    ],
    textures: &[(1, "Offset"), (2, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("HAS_TEX_OFFSETMAP", c.texture("Offset"));
        s.toggle_define("HAS_TEX_MASK", c.texture("Mask"));
        offset_defines(c, s);
    },
    pre: |c, s| {
        // the uniform starts at 0 and only follows Harmonics once the port changes from "1"
        let h = c.str("Harmonics");
        set_f(s, "harmonics", if h == "1" { 0.0 } else { h.parse::<f64>().unwrap_or(f64::NAN) });
        aspect(c, s)
    },
};

pub static LAYER_NOISE_V3: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.LayerNoise_v3",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.LayerNoise_v3/att_layernoise.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Str("mode", "exponential"), P::Bool("RGBA", false), P::Float("scale", 7.0), P::Float("layers", 3.0),
        P::Float("factor", 1.0), P::Float("exponent", 2.0), P::Float("scrollX", 0.0), P::Float("scrollY", 0.0), P::Float("scrollZ", 0.0), P::Bool("Tileable", false), P::OutTrigger("trigger"),
    ],
    uniforms: &[U::Computed("attribs"), U::Computed("mode"), U::Bool("rgba", "RGBA"), U::F3("scroll", ["scrollX", "scrollY", "scrollZ"]), U::F("amount", "Amount"), U::Computed("aspect"), U::Tex("tex", 0)],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| s.toggle_define("DO_TILEABLE", c.bool("Tileable")),
    pre: |c, s| {
        s.set_uniform("attribs", UniformValue::F4([c.num("scale") as f32, c.num("layers") as f32, c.num("factor") as f32, c.num("exponent") as f32]));
        let mode = match c.str("mode").as_str() {
            "linear" => 0,
            "exponential" => 1,
            _ => 2,
        };
        s.set_uniform("mode", UniformValue::I1(mode));
        aspect(c, s)
    },
};

pub static WORLEY_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.WorleyNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.WorleyNoise_v2/att_worleynoise.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::Float("Scale", 6.0),
        P::Str("Harmonics", "1"), P::Bool("Invert", true), P::Float("RangeA", 0.4), P::Float("RangeB", 0.5), P::Bool("Tileable", false), P::OutTrigger("trigger"),
        P::Texture("Amount Map"), P::Str("Source Strength Map", "R"), P::Bool("Invert Strength Map", false),
        P::Texture("Offset"), P::Float("Offset Multiply", 1.0), P::Str("Offset X", "None"), P::Str("Offset Y", "None"), P::Str("Offset Z", "R"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("texOffsetZ", 1), U::Tex("texMask", 2), U::F("z", "Z"), U::F("x", "X"), U::F("y", "Y"), U::F("scale", "Scale"), U::Computed("aspect"), U::Computed("harmonics"),
        U::F("amount", "Amount"), U::F("rangeA", "RangeA"), U::F("rangeB", "RangeB"),
    ],
    textures: &[(1, "Offset"), (2, "Amount Map")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("DO_INVERT", c.bool("Invert"));
        s.toggle_define("DO_TILEABLE", c.bool("Tileable"));
        s.toggle_define("HAS_TEX_OFFSETMAP", c.linked("Offset"));
        s.toggle_define("HAS_TEX_MASK", c.linked("Amount Map"));
        offset_defines(c, s);
        s.toggle_define("HAS_MASK", c.linked("Amount Map"));
        let src = c.str("Source Strength Map");
        for n in ["R", "G", "B", "A", "Lum"] {
            s.toggle_define(&format!("MASK_SRC_{}", n.to_uppercase()), src == n);
        }
        s.toggle_define("MASK_INV", c.bool("Invert Strength Map"));
    },
    pre: |c, s| {
        // new CGL.Uniform(shader, "f", "harmonics", inHarmonics): the string value coerced to a float
        set_f(s, "harmonics", c.str("Harmonics").parse::<f64>().unwrap_or(0.0));
        aspect(c, s)
    },
};

pub static NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.Noise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.Noise_v2/att_noise.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Float("Threshold", 0.0), P::Bool("Animated", true), P::Bool("RGB", false),
        P::Bool("Normalize", false), P::Texture("Multiply"), P::OutTrigger("Next"),
    ],
    uniforms: &[U::F("amount", "Amount"), U::Computed("time"), U::F("thresh", "Threshold"), U::Tex("tex", 0), U::Tex("texMul", 1)],
    textures: &[(1, "Multiply")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("HAS_MULMASK", c.texture("Multiply"));
        s.toggle_define("RGB", c.bool("RGB"));
        s.toggle_define("NORMALIZE", c.bool("Normalize"));
    },
    pre: |c, s| {
        // freeTimer.get() / 1000 % 100
        set_f(s, "time", if c.bool("Animated") { free_timer(c) / 1000.0 % 100.0 } else { 0.0 });
        true
    },
};

pub static FBM_NOISE_V2: Spec = Spec {
    name: "fbmnoise",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.FBMNoise_v2/att_fbmnoise.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Float("r", 1.0), P::Float("g", 1.0), P::Float("b", 1.0), P::OutTrigger("trigger"),
        P::Float("scale", 2.0), P::Float("anim", 0.0), P::Float("scrollX", 9.0), P::Float("scrollY", 0.0), P::Float("repeat", 1.0), P::Float("aspect", 1.0),
        P::Bool("Layer 1", true), P::Bool("Layer 2", true), P::Bool("Layer 3", true), P::Bool("Layer 4", true), P::Bool("Tileable", false),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("scale", "scale"), U::F("anim", "anim"), U::F("scrollX", "scrollX"), U::F("scrollY", "scrollY"), U::F("repeat", "repeat"), U::Computed("aspect"),
        U::Bool("layer1", "Layer 1"), U::Bool("layer2", "Layer 2"), U::Bool("layer3", "Layer 3"), U::Bool("layer4", "Layer 4"), U::F3("color", ["r", "g", "b"]), U::F("amount", "Amount"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| s.toggle_define("DO_TILEABLE", c.bool("Tileable")),
    pre: |c, s| {
        s.set_uniform("aspect", UniformValue::F1(c.src.width as f32 / c.src.height as f32));
        true
    },
};

fn offset_map_defines(c: &Ctx, s: &mut Shader) {
    s.toggle_define("HAS_TEX_OFFSETMAP", c.texture("Offset"));
    s.toggle_define("HAS_TEX_MASK", c.texture("Mask"));
    for axis in ["X", "Y", "Z"] {
        let v = c.str(&format!("Offset {axis}"));
        for ch in ["R", "G", "B"] {
            s.toggle_define(&format!("OFFSET_{axis}_{ch}"), v == ch);
        }
    }
}

/// inSwitch("Harmonics", ["1".."5"]): the uniform takes parseFloat of the selection
fn harmonics(c: &Ctx) -> f32 {
    c.num("Harmonics") as f32
}

pub static PERLIN_NOISE_V2: Spec = Spec {
    name: "perlinnoise",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.PerlinNoise_v2/att_perlinnoise3d.frag"),
    ports: &[
        P::Trigger("render"), P::Texture("Mask"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Str("Color", "Mono"),
        P::Float("Scale", 8.0), P::Float("Multiply", 1.0), P::Str("Value", "0-1"), P::Str("Harmonics", "1"),
        P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::OutTrigger("trigger"),
        P::Texture("Offset"), P::Float("Offset Multiply", 1.0), P::Str("Offset X", "None"), P::Str("Offset Y", "None"), P::Str("Offset Z", "R"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("texOffsetZ", 1), U::Tex("texMask", 2), U::F("z", "Z"), U::F("x", "X"), U::F("y", "Y"), U::F("scale", "Scale"),
        U::F("amount", "Amount"), U::F("rangeMul", "Multiply"), U::F("offMul", "Offset Multiply"), U::Computed("aspect"), U::Computed("harmonics"),
    ],
    textures: &[(1, "Offset"), (2, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let m = c.str("Color");
        s.toggle_define("NO_CHANNEL_R", m == "G" || m == "B");
        s.toggle_define("NO_CHANNEL_G", m == "R" || m == "B");
        s.toggle_define("NO_CHANNEL_B", m == "R" || m == "G");
        offset_map_defines(c, s);
        s.toggle_define("RANGE_MIN1", c.str("Value") == "-1-1");
        s.toggle_define("RGB", m == "RGB");
        s.toggle_define("HARMONICS", harmonics(c) > 1.0);
    },
    pre: |c, s| {
        s.set_uniform("aspect", UniformValue::F1(c.aspect));
        s.set_uniform("harmonics", UniformValue::F1(harmonics(c)));
        true
    },
};

pub static CELLULAR_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.CellularNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.CellularNoise_v2/att_cellularnoise3d.frag"),
    ports: &[
        P::Trigger("render"), P::Texture("Mask"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0),
        P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::Float("Scale", 5.0), P::Str("Harmonics", "1"), P::Bool("Tileable", false),
        P::OutTrigger("trigger"),
        P::Texture("Offset"), P::Float("Offset Multiply", 1.0), P::Str("Offset X", "None"), P::Str("Offset Y", "None"), P::Str("Offset Z", "R"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("texOffsetZ", 1), U::Tex("texMask", 2), U::F("amount", "Amount"), U::F("z", "Z"), U::F("x", "X"), U::F("y", "Y"),
        U::F("scale", "Scale"), U::F("offMul", "Offset Multiply"), U::Computed("aspect"), U::Computed("harmonics"),
    ],
    textures: &[(1, "Offset"), (2, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("DO_TILEABLE", c.bool("Tileable"));
        offset_map_defines(c, s);
    },
    pre: |c, s| {
        s.set_uniform("aspect", UniformValue::F1(c.aspect));
        s.set_uniform("harmonics", UniformValue::F1(harmonics(c)));
        true
    },
};

pub static GLITCH_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.GlitchNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.GlitchNoise_v2/att_glitchnoise.frag"),
    ports: &[
        P::Trigger("render"), P::Float("Amount", 1.0), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Seed", 0.0), P::Float("frequency", 1.0),
        P::Float("strength", 8.0), P::Float("Block size small x", 24.0), P::Float("Block size small y", 9.0), P::Float("Block size large x", 8.0),
        P::Float("Block size large y", 4.0), P::Float("Scroll X", 0.0), P::Float("Scroll Y", 0.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("time", "Seed"), U::F("frequency", "frequency"), U::F("strength", "strength"),
        U::F("blockSizeA", "Block size small x"), U::F("blockSizeB", "Block size small y"), U::F("blockSizeC", "Block size large x"),
        U::F("blockSizeD", "Block size large y"), U::F("scrollX", "Scroll X"), U::F("scrollY", "Scroll Y"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: no_defines,
    pre: no_pre,
};

// Ops.Gl.TextureEffects.Noise.GlitchNoise / Ops.Gl.ImageCompose.Noise.GlitchNoise (v1): identical
// code and shader. Unlike _v2: Seed defaults to 0.5, no alpha mask port, old blend library.

pub static GLITCH_NOISE_V1: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.GlitchNoise",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.GlitchNoise/att_glitchnoise.frag"),
    ports: &[
        P::Trigger("render"), P::Float("Amount", 1.0), P::Blend("Blend Mode"), P::Float("Seed", 0.5), P::Float("frequency", 1.0),
        P::Float("strength", 8.0), P::Float("Block size small x", 24.0), P::Float("Block size small y", 9.0), P::Float("Block size large x", 8.0),
        P::Float("Block size large y", 4.0), P::Float("Scroll X", 0.0), P::Float("Scroll Y", 0.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("time", "Seed"), U::F("frequency", "frequency"), U::F("strength", "strength"),
        U::F("blockSizeA", "Block size small x"), U::F("blockSizeB", "Block size small y"), U::F("blockSizeC", "Block size large x"),
        U::F("blockSizeD", "Block size large y"), U::F("scrollX", "Scroll X"), U::F("scrollY", "Scroll Y"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |_, _| {},
    pre: no_pre,
};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.ImageCompose.Noise.CellularNoise_v2", |b| effect(b, &CELLULAR_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.FBMNoise_v2", |b| effect(b, &FBM_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.GaborNoise", |b| effect(b, &GABOR_NOISE));
    r.insert("Ops.Gl.ImageCompose.Noise.GlitchNoise_v2", |b| effect(b, &GLITCH_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.GlitchNoise", |b| effect(b, &GLITCH_NOISE_V1));
    r.insert("Ops.Gl.ImageCompose.Noise.Grain", |b| effect(b, &GRAIN));
    r.insert("Ops.Gl.ImageCompose.Noise.HexagonNoise_v2", |b| effect(b, &HEXAGON_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.LayerNoise_v3", |b| effect(b, &LAYER_NOISE_V3));
    r.insert("Ops.Gl.ImageCompose.Noise.Noise_v2", |b| effect(b, &NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.PerlinNoise_v2", |b| effect(b, &PERLIN_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.PixelNoise_v3", |b| effect(b, &PIXEL_NOISE_V3));
    r.insert("Ops.Gl.ImageCompose.Noise.PolkaDotNoise_v2", |b| effect(b, &POLKA_DOT_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.Shardnoise", |b| effect(b, &SHARDNOISE));
    r.insert("Ops.Gl.ImageCompose.Noise.SimplexNoise_v2", |b| effect(b, &SIMPLEX_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.TriangleNoise_v2", |b| effect(b, &TRIANGLE_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.ValueNoise_v2", |b| effect(b, &VALUE_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.Voronoise_v2", |b| effect(b, &VORONOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.WorleyNoise_v2", |b| effect(b, &WORLEY_NOISE_V2));
    r.insert("Ops.Gl.TextureEffects.Noise.GlitchNoise", |b| effect(b, &GLITCH_NOISE_V1));
    r.insert("Ops.Gl.TextureEffects.Noise.Noise_v2", |b| effect(b, &NOISE_V2));
}
