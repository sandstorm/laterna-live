//! ISF GLSL (written for desktop GL 2.1: gl_FragColor, texture2D, varying) as GLSL ES 3.00 for GLES3 / ANGLE: a
//! prelude declares the ISF uniforms (TIME, RENDERSIZE, …), the inputs, the images with their sizes and the IMG_*
//! macros; the shader's own code follows unchanged (its #version line dropped).

use crate::doc::{Doc, Kind};

/// The uniforms and macros both stages share.
fn common(d: &Doc, image_names: &[String]) -> String {
    let mut s = String::from(
        "precision highp float;\nprecision highp int;\n\
         uniform int PASSINDEX;\nuniform vec2 RENDERSIZE;\nuniform float TIME;\nuniform float TIMEDELTA;\nuniform vec4 DATE;\nuniform int FRAMEINDEX;\n",
    );
    for i in &d.inputs {
        let ty = match i.kind {
            Kind::Event | Kind::Bool => "bool",
            Kind::Long => "int",
            Kind::Float => "float",
            Kind::Point2D => "vec2",
            Kind::Color => "vec4",
            Kind::Image | Kind::Audio | Kind::AudioFft => continue,
        };
        s += &format!("uniform {} {};\n", ty, i.name);
    }
    for n in image_names {
        s += &format!("uniform sampler2D {n};\n");
    }
    s += "#define IMG_SIZE(img) vec2(textureSize(img, 0))\n\
          #define IMG_NORM_PIXEL(img, c) texture(img, c)\n\
          #define IMG_PIXEL(img, c) texture(img, (c) / IMG_SIZE(img))\n\
          #define IMG_THIS_PIXEL(img) texture(img, isf_FragNormCoord)\n\
          #define IMG_THIS_NORM_PIXEL(img) texture(img, isf_FragNormCoord)\n\
          #define texture2D texture\n#define texture2DRect texture\n#define texture2DProj textureProj\n\
          #define vv_FragNormCoord isf_FragNormCoord\n";
    s
}

fn without_version(src: &str) -> String {
    src.lines().map(|l| if l.trim_start().starts_with("#version") { "" } else { l }).collect::<Vec<_>>().join("\n")
}

/// The fragment shader. `image_names`: every sampler (inputs, imported images, pass targets).
pub fn fragment(d: &Doc, image_names: &[String]) -> String {
    format!(
        "#version 300 es\n{}out vec4 isf_FragColor;\n#define gl_FragColor isf_FragColor\n#define varying in\nin vec2 isf_FragNormCoord;\n#line 1\n{}",
        common(d, image_names),
        without_version(&d.body)
    )
}

/// The vertex shader: the shader's own .vs (it calls isf_vertShaderInit()) or just that. One triangle covers the
/// target (no vertex buffer).
pub fn vertex(d: &Doc, image_names: &[String], vs: Option<&str>) -> String {
    format!(
        "#version 300 es\n{}#define varying out\n#define attribute in\nout vec2 isf_FragNormCoord;\n\
         void isf_vertShaderInit() {{\n  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));\n  isf_FragNormCoord = p;\n  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);\n}}\n#line 1\n{}",
        common(d, image_names),
        vs.map(without_version).unwrap_or_else(|| "void main() { isf_vertShaderInit(); }\n".into())
    )
}
