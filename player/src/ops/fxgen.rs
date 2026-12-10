//! Generator-style ImageCompose effects (checkerboard, stripes, grid, shapes, waveform, plasma): shader-only ops described as `imagecompose::Spec`, ports in JS order.

use super::imagecompose::{effect, Ctx, Spec, P, U};
use crate::cgl::{Shader, UniformValue};
use crate::engine::{Builder, Op};

macro_rules! frag {
    ($op:literal, $file:literal) => {
        include_str!(concat!("../../shaders/ops/Ops.Gl.ImageCompose.", $op, "/", $file))
    };
}

fn no_defines(_: &Ctx, _: &mut Shader) {}
fn no_pre(_: &Ctx, _: &mut Shader) -> bool {
    true
}
fn aspect_pre(c: &Ctx, s: &mut Shader) -> bool {
    s.set_uniform("aspect", UniformValue::F1(c.aspect));
    true
}
fn f2(c: &Ctx, s: &mut Shader, name: &str, a: &str, b: &str) {
    s.set_uniform(name, UniformValue::F2([c.num(a) as f32, c.num(b) as f32]));
}

pub static CHECKER_BOARD_V2: Spec = Spec {
    name: "checkerboard",
    frag: frag!("CheckerBoard_v2", "att_checkerboard.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Bool("Square", true),
        P::Float("Num X", 10.0), P::Float("Num Y", 10.0), P::Float("Rotate", 0.0), P::Bool("Centered", true), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("numX", "Num X"), U::F("numY", "Num Y"), U::Computed("aspect"), U::F("rotate", "Rotate"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("CENTER", c.bool("Centered"));
        s.toggle_define("SQUARE", c.bool("Square"));
    },
    pre: aspect_pre,
};

pub static STRIPES_V4: Spec = Spec {
    name: "textureeffect stripes",
    frag: frag!("Stripes_v4", "att_stripes_v3.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Float("Num", 5.0), P::Float("Width", 0.5),
        P::Float("Rotate", 0.0), P::Float("Offset", 0.0), P::Bool("Gradients", false), P::Bool("Circular", false), P::Bool("Invert", false),
        P::Random("r"), P::Random("g"), P::Random("b"), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("rotate", "Rotate"), U::F("num", "Num"), U::F("width", "Width"), U::F("offset", "Offset"),
        U::F("r", "r"), U::F("g", "g"), U::F("b", "b"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("STRIPES_SMOOTHED", c.bool("Gradients"));
        s.toggle_define("CIRCULAR", c.bool("Circular"));
        s.toggle_define("INVERT", c.bool("Invert"));
    },
    pre: no_pre,
};

pub static GRID_TEXTURE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.GridTexture_v2",
    frag: frag!("GridTexture_v2", "att_grid.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Float("Line thickness X", 0.4),
        P::Float("Line thickness Y", 0.4), P::Float("Cells X", 10.0), P::Float("Cells Y", 10.0), P::Float("Rotate", 0.0), P::Float("Offset X", 0.0),
        P::Float("Offset Y", 0.0), P::Bool("Invert color", false), P::Random("Line red"), P::Random("Line green"), P::Random("Line Blue"),
        P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::Bool("invertColor", "Invert color"), U::F("lineThicknessX", "Line thickness X"),
        U::F("lineThicknessY", "Line thickness Y"), U::F("cellsX", "Cells X"), U::F("cellsY", "Cells Y"), U::F("rotate", "Rotate"),
        U::F("offsetX", "Offset X"), U::F("offsetY", "Offset Y"), U::F("lineR", "Line red"), U::F("lineG", "Line green"), U::F("lineB", "Line Blue"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: no_defines,
    pre: no_pre,
};

pub static CIRCLE_TEXTURE_V4: Spec = Spec {
    name: "textureeffect stripes",
    frag: frag!("CircleTexture_v4", "att_circle.frag"),
    ports: &[
        P::Trigger("Render"), P::Float("Amount", 1.0), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Size", 0.25), P::Float("Inner", 0.0),
        P::Float("Stretch X", 0.0), P::Float("Stretch Y", 0.0), P::Float("Pos X", 0.0), P::Float("Pos Y", 0.0), P::Str("fallOff", "Linear"),
        P::Float("fade Out", 0.0), P::Bool("warn overflow", false), P::Float("r", 1.0), P::Float("g", 1.0), P::Float("b", 1.0), P::Float("a", 1.0),
        P::OutTrigger("Next"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::Computed("stretch"), U::F("size", "Size"), U::F("fadeOut", "fade Out"), U::F("inner", "Inner"),
        U::Computed("aspect"), U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::F("a", "a"), U::F("x", "Pos X"), U::F("y", "Pos Y"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let f = c.str("fallOff");
        s.toggle_define("FALLOFF_LINEAR", f == "Linear");
        s.toggle_define("FALLOFF_SMOOTHSTEP", f == "SmoothStep");
        s.toggle_define("WARN_OVERFLOW", c.bool("warn overflow"));
    },
    pre: |c, s| {
        f2(c, s, "stretch", "Stretch X", "Stretch Y");
        aspect_pre(c, s)
    },
};

pub static RECTANGLE_TEXTURE_V5: Spec = Spec {
    name: "textureeffect rectangle",
    frag: frag!("RectangleTexture_v5", "att_rectangle.frag"),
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

pub static SHAPES2D_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Shapes2d_v2",
    frag: frag!("Shapes2d_v2", "att_shapes.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Str("Shape", "circle"), P::Bool("Mirror X", false),
        P::Bool("Mirror Y", false), P::Float("Offset X", 0.0), P::Float("Offset Y", 0.0), P::Bool("fillShape", true), P::Float("Line thickness", 1.0),
        P::Bool("Invert color", false), P::Float("width", 0.5), P::Float("height", 0.5), P::Float("Rotate", 0.0), P::Random("r"), P::Random("g"),
        P::Random("b"), P::Float("a", 1.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::Bool("mirrorX", "Mirror X"), U::Bool("mirrorY", "Mirror Y"), U::F("xPos", "Offset X"),
        U::F("yPos", "Offset Y"), U::Bool("invertColor", "Invert color"), U::Bool("fillShape", "fillShape"), U::F("width", "width"),
        U::F("height", "height"), U::F("lineThickness", "Line thickness"), U::F("rotate", "Rotate"), U::F("r", "r"), U::F("g", "g"), U::F("b", "b"),
        U::F("a", "a"), U::Computed("aspect"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let shape = c.str("Shape");
        // JS: toggleDefine("IS_CIRCLE", shapeSelect.get()) - a non-empty string, always on
        s.toggle_define("IS_CIRCLE", !shape.is_empty());
        for (d, n) in [
            ("IS_EQUI_TRIANGLE", "eqi triangle"), ("IS_ISO_TRIANGLE", "iso triangle"), ("IS_BOX", "box"), ("IS_RHOMBUS", "rhombus"),
            ("IS_PENTAGON", "pentagon"), ("IS_HEXAGON", "hexagon"), ("IS_OCTOGON", "octogon"), ("IS_HEXAGRAM", "hexagram"),
        ] {
            s.toggle_define(d, shape == n);
        }
    },
    pre: aspect_pre,
};

pub static WAVEFORM_V3: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Waveform_v3",
    frag: frag!("Waveform_v3", "att_wave_v2.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Str("Waveform", "Sine"), P::Float("Amplitude", 0.5),
        P::Float("Frequency", 2.0), P::Float("Line Width", 0.1), P::Float("Line Glow", 0.1), P::Bool("invert color", false),
        P::Bool("Solid fill", false), P::Float("Offset X", 0.0), P::Float("Offset Y", 0.5), P::Float("Rotate", 0.0), P::Float("r", 1.0),
        P::Float("g", 1.0), P::Float("b", 1.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::F("uAmp", "Amplitude"),
        U::F("uFreq", "Frequency"), U::F("uWidth", "Line Width"), U::F("uGlow", "Line Glow"), U::Computed("uWaveSelect"),
        U::Bool("uInvert", "invert color"), U::Bool("uSolid", "Solid fill"), U::F("uOffSetX", "Offset X"), U::F("uOffSetY", "Offset Y"),
        U::F("uRotate", "Rotate"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let w = c.str("Waveform");
        for d in ["Sine", "Sawtooth", "Triangle", "Square"] {
            s.toggle_define(&d.to_uppercase(), w == d);
        }
        s.toggle_define("INVERT", c.bool("invert color"));
    },
    pre: |_, s| {
        s.set_uniform("uWaveSelect", UniformValue::F1(1.0));
        true
    },
};

pub static PLASMA_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Plasma_v2",
    frag: frag!("Plasma_v2", "att_plasma.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Float("Width", 20.0), P::Float("Height", 20.0),
        P::Bool("Aspect", true), P::Float("Mul", 1.0), P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Time", 1.0), P::Bool("Greyscale", true),
        P::Texture("Offset"), P::Float("Offset Multiply", 1.0), P::Str("Offset X", "None"), P::Str("Offset Y", "None"), P::Str("Offset Time", "R"),
        P::Texture("Mask"), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Computed("pos"), U::Computed("size"), U::F("time", "Time"), U::F("mul", "Mul"), U::Computed("aspect"), U::F("offMul", "Offset Multiply"),
        U::Tex("tex", 0), U::Tex("texOffsetZ", 1), U::Tex("texMask", 2), U::F("amount", "Amount"),
    ],
    textures: &[(1, "Offset"), (2, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("GREY", c.bool("Greyscale"));
        s.toggle_define("HAS_TEX_OFFSETMAP", c.linked("Offset"));
        s.toggle_define("HAS_TEX_MASK", c.linked("Mask"));
        for (axis, port) in [("X", "Offset X"), ("Y", "Offset Y"), ("Z", "Offset Time")] {
            let v = c.str(port);
            for ch in ["R", "G", "B"] {
                s.toggle_define(&format!("OFFSET_{axis}_{ch}"), v == ch);
            }
        }
        s.toggle_define("FIXASPECT", c.bool("Aspect"));
    },
    pre: |c, s| {
        f2(c, s, "pos", "X", "Y");
        f2(c, s, "size", "Width", "Height");
        let a = if c.bool("Aspect") { c.aspect } else { 1.0 };
        s.set_uniform("aspect", UniformValue::F1(a));
        true
    },
};

macro_rules! ctors {
    ($( $f:ident => $spec:ident ),* $(,)?) => {
        $( pub fn $f(b: &mut Builder) -> Box<dyn Op> { effect(b, &$spec) } )*
    };
}

pub static GRADIENT_V2: Spec = Spec {
    name: "gradient",
    frag: frag!("Gradient_v2", "att_gradient.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Float("Width", 1.0), P::Str("Type", "X"), P::Float("Pos", 0.5), P::Bool("Smoothstep", true),
        P::Bool("sRGB", false), P::Str("color space", "RGB"), P::Random("r"), P::Random("g"), P::Random("b"), P::Random("r2"), P::Random("g2"), P::Random("b2"), P::Random("r3"),
        P::Random("g3"), P::Random("b3"), P::Trigger("Randomize"), P::OutTrigger("Next"),
    ],
    uniforms: &[
        U::F("amount", "Amount"), U::F("pos", "Pos"), U::F("width", "Width"), U::Tex("tex", 0), U::F3("colA", ["r", "g", "b"]), U::F3("colB", ["r2", "g2", "b2"]),
        U::F3("colC", ["r3", "g3", "b3"]),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let space = c.str("color space");
        s.toggle_define("SRGB", c.bool("sRGB"));
        s.define("MIXER", if space.contains("Oklab") { "oklab_mix" } else { "mix" });
        s.toggle_define("OKLABGAIN", space.contains("OklabG"));
        s.toggle_define("GRAD_SMOOTHSTEP", c.bool("Smoothstep"));
        let t = c.str("Type");
        s.toggle_define("GRAD_X", t == "X");
        s.toggle_define("GRAD_XY", t == "XY");
        s.toggle_define("GRAD_Y", t == "Y");
        s.toggle_define("GRAD_RADIAL", t == "Radial");
    },
    pre: no_pre,
};

ctors!(
    gradient_v2 => GRADIENT_V2,
    checker_board_v2 => CHECKER_BOARD_V2,
    stripes_v4 => STRIPES_V4,
    grid_texture_v2 => GRID_TEXTURE_V2,
    circle_texture_v4 => CIRCLE_TEXTURE_V4,
    rectangle_texture_v5 => RECTANGLE_TEXTURE_V5,
    shapes2d_v2 => SHAPES2D_V2,
    waveform_v3 => WAVEFORM_V3,
    plasma_v2 => PLASMA_V2,
);
