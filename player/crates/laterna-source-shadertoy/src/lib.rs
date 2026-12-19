//! Shadertoy shaders as live sources. A shader folder holds `image.glsl` (the code of the Image tab, pasted as it
//! is: `void mainImage(out vec4 fragColor, in vec2 fragCoord)`) and the pictures for its channels, `iChannel0.png`
//! … `iChannel3.png` (or .jpg / .webp). The code becomes an ISF document (the channels image inputs) and runs on
//! laterna-source-isf. Uniforms: iResolution, iTime, iTimeDelta, iFrame, iFrameRate, iDate, iMouse (always 0),
//! iChannel0-3, iChannelResolution, iChannelTime. One pass (no Buffer A-D, no Common tab yet).

use std::path::Path;

use laterna_base_gl::OffscreenGlContext;
use laterna_source::Env;
use laterna_source_isf::Isf;

/// The ISF document for Shadertoy code.
pub fn to_isf(code: &str) -> String {
    let inputs: Vec<String> = (0..4).map(|k| format!("{{\"NAME\": \"iChannel{}\", \"TYPE\": \"image\"}}", k)).collect();
    format!(
        "/*{{\"ISFVSN\": \"2\", \"CATEGORIES\": [\"Shadertoy\"], \"INPUTS\": [{}]}}*/\n\
         #define iResolution vec3(RENDERSIZE, 1.0)\n\
         #define iTime TIME\n#define iGlobalTime TIME\n#define iTimeDelta TIMEDELTA\n#define iFrame FRAMEINDEX\n\
         #define iFrameRate (TIMEDELTA > 0.0 ? 1.0 / TIMEDELTA : 60.0)\n#define iDate DATE\n#define iMouse vec4(0.0)\n\
         #define iChannelTime float[4](TIME, TIME, TIME, TIME)\n\
         #define iChannelResolution vec3[4](vec3(IMG_SIZE(iChannel0), 1.0), vec3(IMG_SIZE(iChannel1), 1.0), vec3(IMG_SIZE(iChannel2), 1.0), vec3(IMG_SIZE(iChannel3), 1.0))\n\
         #line 1\n{}\n\
         void main() {{\n  vec4 c = vec4(0.0, 0.0, 0.0, 1.0);\n  mainImage(c, gl_FragCoord.xy);\n  gl_FragColor = vec4(c.rgb, 1.0);\n}}\n",
        inputs.join(", "),
        code
    )
}

/// Loads `<dir>/image.glsl` for the current context of `ctx` (`env`: as for `Isf::load`).
pub fn load(ctx: &OffscreenGlContext, file: &Path, env: Env) -> Result<Isf, String> {
    let code = std::fs::read_to_string(file).map_err(|e| format!("{}: {}", file.display(), e))?;
    Isf::from_source(ctx, &to_isf(&code), None, file.parent().unwrap_or(Path::new(".")), env)
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_source::Source;
    use laterna_base_gl as gl;

    /// fragCoord, iResolution and iTime as in Shadertoy; the picture is opaque.
    #[test]
    fn main_image_runs() {
        let _gl = gl::TEST_LOCK.lock();
        let ctx = OffscreenGlContext::new(8, 4).unwrap();
        let code = "void mainImage(out vec4 fragColor, in vec2 fragCoord) {\n  vec2 uv = fragCoord / iResolution.xy;\n  fragColor = vec4(uv.x, iTime, float(iFrame) / 255.0, 0.0);\n}";
        let mut s = Isf::from_source(&ctx, &to_isf(code), None, Path::new("."), Env::render(Env::PROTOCOL_SEED)).unwrap();
        assert!(s.params().is_empty(), "channels are not controls");
        s.frame(0.5, ctx.fbo);
        s.frame(0.5, ctx.fbo);
        let mut px = [0u8; 4];
        unsafe {
            (ctx.gl.BindFramebuffer)(gl::FRAMEBUFFER, ctx.fbo);
            (ctx.gl.ReadPixels)(7, 0, 1, 1, gl::RGBA, gl::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
        }
        // x 7.5 / 8, time 0.5, the second frame
        assert_eq!(px, [239, 128, 1, 255]);
    }
}
