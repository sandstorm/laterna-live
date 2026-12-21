# laterna-base-gl

**A GPU to draw with: OpenGL ES 3 contexts, loaded at run time, and the ways a finished frame leaves the GPU.**

Base: OpenGL ES 3 for anything that draws. It is the only place with EGL `unsafe`, and it needs no GL at
build time: the libraries are opened with `dlopen` when the first context is made.

## GL, briefly

The GPU draws into a **framebuffer**: a picture of `width × height` pixels in GPU memory, 4 bytes per pixel (red,
green, blue, alpha, each 0..255). You never touch those bytes directly; you call GL functions ("clear it red", "run
this shader over these triangles"), and read the picture back only when you need it on the CPU.

```
framebuffer on the GPU, 4 × 2 pixels           read back to the CPU: Vec<u8>, top row first
┌─────┬─────┬─────┬─────┐
│ red │ red │ red │ red │    ──► [255, 0, 0, 255,  255, 0, 0, 255,  … ]    4 × 2 × 4 = 32 bytes
├─────┼─────┼─────┼─────┤          r   g  b   a
│ red │ red │ red │ red │
└─────┴─────┴─────┴─────┘
```

The same picture built on the CPU, to compare with what came back:

```rust
let (width, height) = (4usize, 2usize);
let red: Vec<u8> = [255u8, 0, 0, 255].repeat(width * height); // RGBA8, row after row
```

A **context** is GL's state for one thread: which libraries, which framebuffer, which shaders. Every GL call goes to
the context that is current on the calling thread. Make one context first; every other thread that draws gets a
context of its own in the same **share group**, so a texture one thread renders can be read by another.

The libraries: `$LATERNA_EGL` / `$LATERNA_GLES`, else next to the executable (on macOS: ANGLE), else the system's
(Mesa on Linux; offscreen contexts need no X server).

## Core Idea

```
 OffscreenGlContext::new(w, h) ──► ctx.gl: Gl ──► unsafe { (g.Clear)(…) } … ──► ctx.fbo (its own offscreen framebuffer)
        │                          (GL functions                                   │
        │                           as pointers)                                   │
        │                                                                          ├─► read_rgba() ──► Vec<u8>, top row first
        └─ share_group() ──► ShareGroup ──► another thread:                        ├─► present(&window, …) ──► a window
                                            OffscreenGlContext::new_shared         └─► pack::Packer::push ──► BGRA or YUV bytes
                                            (same textures, own framebuffer)            for an output card, 2 frames later
```

Separate from that, **turns**: some drivers break when several threads use GL at once. With `SERIALIZE` set, a
thread renders only inside `ctx.turn()`, and gives the turn away while it waits for something else
(`without_turn(|| …)`).

## Input: a context and GL calls

```rust
use laterna_base_gl::{self as gl, OffscreenGlContext};

let ctx = OffscreenGlContext::new(640, 360)?; // current on this thread from now on
let g = &ctx.gl;                              // Gl: every GLES 3 function, called through a pointer
println!("GPU: {}", g.string(gl::RENDERER));
unsafe {
    (g.BindFramebuffer)(gl::FRAMEBUFFER, ctx.fbo);
    (g.ClearColor)(1.0, 0.0, 0.0, 1.0);
    (g.Clear)(gl::COLOR_BUFFER_BIT);
}
```

GL constants (`FRAMEBUFFER`, `TEXTURE_2D`, …) are at the crate root. `g.program(vertex, fragment)` compiles and
links a shader program (errors are the driver's log). `RenderTarget::new(g, w, h)` is one more framebuffer with a
texture you can read from in a shader.

## Output: the frame, three ways

```rust
// 1. as bytes on the CPU (tests, PNG files): blocks until the GPU is done
let rgba: Vec<u8> = ctx.read_rgba();          // 640 × 360 × 4 bytes, top row first
assert_eq!(&rgba[..4], &[255, 0, 0, 255]);

// 2. into a window: OffscreenGlContext::for_windows(…), create_window_surface(native_window, vsync),
//    then every frame present(&surface, (window_w, window_h), &Picture::whole(ctx.fbo, (640, 360)), interval)
//    (scaled, black bars; a Picture may also be only an area of a framebuffer)

// 3. for an output card, in its pixel format: waits until the GPU is done, the other threads render meanwhile
use laterna_base_gl::pack::{Format, Packer};
let mut packer = Packer::new(g, 640, 360, Format::Yuv422 { rec601: false }, false)?;
packer.push(g, ctx.fbo, |bytes, stride| {
    // 8-bit YUV 4:2:2 ("2vuy"), rows top first, `stride` bytes each: hand them to the card
});
packer.delete(g);
```

GL objects are freed explicitly (`delete(g)`, `destroy()`), not in `Drop`: a `Drop` cannot know whether its context
is current.

## Textures on someone else's memory: `external`

A video decoder on the GPU leaves its frames in its own memory: an IOSurface on macOS, a dma-buf on Linux.
`External::current()` says what the current display can bind (`iosurface_target()`: TEXTURE_2D or a rectangle target;
`dmabuf()`), and `bind_iosurface` / `import_dmabuf` make a texture per plane on that memory, without a copy. The memory
must stay alive until the GPU has drawn with it; `ExternalTexture::delete` lets go of it.

## Example: a shader on a render thread

```rust
use laterna_base_gl::{self as gl, OffscreenGlContext, RenderTarget};

// the main thread's context, and its share group for a render thread
let main = OffscreenGlContext::new(16, 16)?;
let group = main.share_group();
let thread = std::thread::spawn(move || -> Result<Vec<u8>, String> {
    // a context of its own, sharing textures with `main`
    let ctx = OffscreenGlContext::new_shared(&group, 320, 180)?;
    let g = &ctx.gl;
    let _turn = ctx.turn(); // the GPU to ourselves while GL is serialized (None otherwise)
    // a full-screen triangle, coloured by position
    let vs = "#version 300 es\nvoid main() { vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));\n gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0); }";
    let fs = "#version 300 es\nprecision highp float; out vec4 c;\nvoid main() { c = vec4(gl_FragCoord.x / 320.0, 0.0, 0.5, 1.0); }";
    let program = g.program(vs, fs)?;
    let target = RenderTarget::new(g, 320, 180)?; // its texture could go to another thread's shader
    unsafe {
        let mut vao = 0;
        (g.GenVertexArrays)(1, &mut vao);
        (g.BindFramebuffer)(gl::FRAMEBUFFER, target.fbo);
        (g.Viewport)(0, 0, 320, 180);
        (g.UseProgram)(program);
        (g.BindVertexArray)(vao);
        (g.DrawArrays)(gl::TRIANGLES, 0, 3);
        (g.DeleteVertexArrays)(1, &vao);
        (g.DeleteProgram)(program);
    }
    let pixels = ctx.read_rgba_from(target.fbo); // a gradient from black to red, over blue
    target.delete(g);
    ctx.destroy(); // a shared context that is done (still inside the turn)
    Ok(pixels)
});
let pixels = thread.join().unwrap()?;
```

Tests that make a context take `TEST_LOCK` first (ANGLE breaks when test threads interleave).
