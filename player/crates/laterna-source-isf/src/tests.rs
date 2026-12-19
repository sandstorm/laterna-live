use std::path::Path;

use laterna_base_gl::{self as gl, GLuint, OffscreenGlContext};
use laterna_source::{Env, ParamKind, ParamValue, Source};

use crate::Isf;

fn read(ctx: &OffscreenGlContext, fbo: GLuint, x: i32, y: i32) -> [u8; 4] {
    let mut px = [0u8; 4];
    unsafe {
        (ctx.gl.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
        (ctx.gl.ReadPixels)(x, y, 1, 1, gl::RGBA, gl::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
    }
    px
}

/// Inputs as uniforms, a persistent buffer that adds up over frames, the last pass to the output.
#[test]
fn passes_inputs_and_a_persistent_buffer() {
    let _gl = gl::TEST_LOCK.lock();
    let ctx = OffscreenGlContext::new(8, 8).unwrap();
    let src = r#"/*{
  "ISFVSN": "2",
  "INPUTS": [{"NAME": "level", "TYPE": "float", "DEFAULT": 0.25, "MIN": 0, "MAX": 1},
         {"NAME": "tint", "TYPE": "color", "DEFAULT": [0, 1, 0, 1]}],
  "PASSES": [{"TARGET": "acc", "PERSISTENT": true, "WIDTH": "$WIDTH/2", "HEIGHT": "$HEIGHT/2"}, {}]
}*/
void main() {
  if (PASSINDEX == 0) {
// adds 0.25 of red every frame (8 bit: 64 a frame)
gl_FragColor = IMG_NORM_PIXEL(acc, isf_FragNormCoord) + vec4(level, 0.0, 0.0, 0.0);
  } else {
gl_FragColor = vec4(IMG_THIS_PIXEL(acc).r, tint.g, float(IMG_SIZE(acc).x) / 255.0, 1.0);
  }
}"#;
    let mut s = Isf::from_source(&ctx, src, None, Path::new("."), Env::render(Env::PROTOCOL_SEED)).unwrap();
    assert_eq!(s.params().len(), 2);
    assert_eq!(s.params()[0].kind, ParamKind::Float { min: Some(0.0), max: Some(1.0) });
    s.frame(0.0, ctx.fbo);
    assert_eq!(read(&ctx, ctx.fbo, 3, 3), [64, 255, 4, 255], "one frame: 0.25 red, the tint's green, the buffer is 4 wide");
    s.frame(0.016, ctx.fbo);
    assert_eq!(read(&ctx, ctx.fbo, 3, 3)[0], 128, "the buffer kept the first frame");
    s.set_param("tint", &ParamValue::Color([0.0, 0.0, 0.0, 1.0]));
    s.frame(0.033, ctx.fbo);
    assert_eq!(read(&ctx, ctx.fbo, 3, 3)[..2], [192, 0]);
}

/// A compile error says where.
#[test]
fn compile_errors_are_reported() {
    let _gl = gl::TEST_LOCK.lock();
    let ctx = OffscreenGlContext::new(8, 8).unwrap();
    let err = Isf::from_source(&ctx, "/*{\"ISFVSN\": \"2\"}*/\nvoid main() { gl_FragColor = nope; }", None, Path::new("."), Env::render(Env::PROTOCOL_SEED)).err().unwrap();
    assert!(err.contains("fragment shader") && err.contains("nope"), "{}", err);
}
