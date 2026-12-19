# laterna-io-syphon

Syphon (macOS): frames shared with VJ and media-server apps through IOSurfaces. A Syphon server is an output of the
switcher (it implements `laterna_core::output::Output`); a client reads another app's frames (used by the
`syphon-grab` example). The laterna binary's feature `syphon` (on by default) turns it on; on other systems the
crate is empty. Depends on laterna-core and laterna-base-gl only.

## What it hides

- The vendored Syphon core (`vendor/syphon`, only the parts without OpenGL / Metal: discovery, the IOSurface
  server / client base classes, their messaging; `mise run syphon:vendor` updates it) and a C shim
  (`native/syphon_shim.m`), compiled with ARC by `build.rs` with `cc`: no Xcode project, no Syphon.framework.
- Zero-copy publishing: the server's BGRA8 IOSurface is wrapped by ANGLE as a pbuffer
  (`EGL_ANGLE_iosurface_client_buffer`) bound to a GL texture; each frame is one GPU blit (flipped: IOSurface rows
  are top-down), then `publish`. No pixel readback.
- Discovery runs on distributed notifications, which need a run loop on the main thread: the window loop has one;
  headless loops call `pump`.

## Public interface

- **`SyphonServer::new(name)`**: announces a server; an `Output` (`present` blits the frame and publishes).
  `has_clients()`.
- **`pump(seconds)`**: runs the main run loop for a moment (headless loops, discovery).
- **`list()`**: `(app, name, uuid)` of the servers announced (`laterna devices syphon`).
- **`SyphonClient::connect(name | "app/name" | "")`**, `has_new_frame()`, `read_rgba() -> (w, h, rgba)`.

```rust
use laterna_core::output::Output;

let mut wall = laterna_io_syphon::SyphonServer::new("wall")?;
wall.present(&ctx, ctx.fbo, 1)?; // ctx: a laterna_base_gl::OffscreenGlContext; its framebuffer goes out
```

`examples/syphon-grab.rs` (`mise r syphon:grab --server <name> --out f.png`) grabs one frame of a server as PNG, to
check `--syphon` (or a Syphon route) from another process. Real apps (Resolume, MadMapper, …): check by hand after
changes here; `cargo test` does not cover Syphon.
