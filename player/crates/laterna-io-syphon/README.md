# laterna-io-syphon

**Frames shared with other Mac apps through Syphon, on the GPU.**

An adapter: a Syphon server implements the switcher's `laterna_core::output::Output` port; a client reads another
app's frames. macOS only (on other systems the crate is empty); the laterna binary's feature `syphon` (on by
default) turns it on.

## Syphon, briefly

[Syphon](https://syphon.info) lets apps on one Mac hand pictures to each other without copying them through the
CPU. A **server** announces itself by name and publishes each frame in an **IOSurface**, a picture in
GPU memory that several processes may open. **Clients** (Resolume, MadMapper, OBS, VDMX, …) list the servers, pick
one and draw its latest frame. Nothing is sent over a cable or a network; there is no clock: a client takes whatever
frame is newest.

```
  laterna (this crate)                                          other apps
 ┌─────────────────────────────┐                               ┌───────────────────────────┐
 │ ME renders into ctx.fbo     │                               │ MadMapper: maps "wall"    │
 │   └─► SyphonServer "wall" ──┼──► IOSurface (GPU memory) ◄───┼── onto an LED layout      │
 └─────────────────────────────┘      announced by name        └───────────────────────────┘
```

Servers find each other through macOS notifications, which need a running loop on the main thread: a window's
event loop has one; without a window, call `pump`. In the switcher, the Outputs page routes an ME's feed to a
Syphon name; the ME opens a `SyphonServer` and hands it every frame it renders.

## Core Idea: server and client

```
 A  server (an Output)
 SyphonServer::new("wall") ──► every frame: present(&ctx, fbo, index)
                                 no client: returns at once (no copy)
                                 else: one GPU blit of `fbo` into the IOSurface (flipped: its rows go top-down) ──► publish

 B  client (diagnostics: what does a server send?)
 list() ──► [(app, name, uuid)]
 SyphonClient::connect("app/name") ──► has_new_frame() ──► read_rgba() ──► (w, h, RGBA bytes, top row first)
```

The two share nothing but the name. Laterna only publishes; the client exists to check from another process what
went out (`examples/syphon-grab.rs`).

## A: the server (`SyphonServer`)

Input: a name, then a frame per tick as a framebuffer of a GL context. Example: a test card for about ten seconds,
without a window.

```rust
use laterna_base_gl::{OffscreenGlContext, COLOR_BUFFER_BIT, FRAMEBUFFER};
use laterna_core::output::Output;
use laterna_io_syphon::SyphonServer;

let ctx = OffscreenGlContext::new(1280, 720)?; // the IOSurface gets the context's size
let mut wall = SyphonServer::new("wall")?; // clients see it as "<this app>/wall"
for index in 1..=600 {
    unsafe {
        (ctx.gl.BindFramebuffer)(FRAMEBUFFER, ctx.fbo);
        (ctx.gl.ClearColor)(0.0, (index % 60) as f32 / 60.0, 0.3, 1.0); // a green that rises every second
        (ctx.gl.Clear)(COLOR_BUFFER_BIT);
    }
    wall.present(&ctx, ctx.fbo, index)?; // copies only while a client is connected
    laterna_io_syphon::pump(1.0 / 60.0); // no window: runs the run loop up to 1/60 s, so discovery gets through
}
wall.close(&ctx); // the GL side goes while the context is current
```

Output: the frame in the IOSurface for every client, and whether anyone is watching.

```rust
let watched: bool = wall.has_clients();
let fps: Option<f64> = wall.frame_rate(); // None: Syphon has no clock, it never paces the loop
```

## B: the client (`SyphonClient`)

```rust
use laterna_io_syphon::SyphonClient;

for (app, name, _uuid) in laterna_io_syphon::list() {
    println!("{app}/{name}"); // also: laterna devices syphon
}
// "name", "app/name", or "" for the first server; None until discovery found it (pump a little and retry)
laterna_io_syphon::pump(0.5);
if let Some(client) = SyphonClient::connect("wall") {
    while !client.has_new_frame() {
        laterna_io_syphon::pump(0.02);
    }
    let (w, h, rgba) = client.read_rgba().ok_or("no surface")?; // read back on the CPU
    println!("{w}x{h}, first pixel {:?}", &rgba[..4]);
}
```

`mise r syphon:grab --server <name> --out f.png` runs the same as a tool. `build.rs` compiles the vendored Syphon
core (`vendor/syphon`, only the parts without OpenGL / Metal; `mise run syphon:vendor` updates it) and a C shim
(`native/syphon_shim.m`): no Xcode project, no Syphon.framework. Publishing needs ANGLE
(`EGL_ANGLE_iosurface_client_buffer`). `cargo test` does not cover Syphon: check with a real app after changes here.
