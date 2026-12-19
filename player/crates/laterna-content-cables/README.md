# laterna-content-cables

cables.gl rebuilt in Rust, without a JavaScript engine. It loads a cables patch (`patch.json`) and runs it as
Laterna Live content. Every op is a 1:1 port of cables' JS op; the conformance suite compares the frames with the
real cables runtime in Chrome.

## What it hides

- The patch format: op creation, port values, links, keyframe animation (laterna-algo-keyframes), variables, timers, the timeline.
- cables' GL layer (CGL): render state and matrix stacks, shaders with defines and uniforms, meshes, texture
  effects (`cgl`, `texture`, `shadermod`), on laterna-base-gl's GLES3.
- Browser stand-ins the ops need: gl-matrix (`glm`), canvas text (`fonts`), glTF loading (`gltf_load`),
  `Math.random` as a seeded LCG. Web Audio analysis is laterna-algo-spectrum's.

## Public interface

- **`Patch::load(&ctx, path, assets, base)`** loads a patch for a laterna-base-gl `OffscreenGlContext` current on this thread; returns the
  `Patch` and a `LoadReport` (`unsupported` op names, `warnings`). `base` is the engine clock at time 0.
- **`Patch` implements `laterna_content::Content`**: `frame(time, fbo)`, `params()` (patch variables and
  unlinked shader uniforms as controls), `set_param`, `take_log`, `note`. The binary only uses this.
- **`engine::Engine`**: ops, ports, links, clock. `load(&json, &registry)`, `frame(now)`, and for op code
  `get` / `num` / `set` / `set_num` / `trigger` / `texture` / `set_texture`, `timeout_due`. `RANDOM_SEED` sets the LCG seed.
- **`engine::Op`**: the trait an op implements. Hooks with empty defaults: `changed` (onChange), `triggered`
  (onTriggered), `anim_frame` (onAnimFrame, gets timeline time), `patch_loaded`, `init`, `before_frame` (timers), …
- **`engine::Builder`**: what an op constructor (`fn(&mut Builder) -> Box<dyn Op>`) creates its ports with, in the
  JS order: `in_float`, `in_bool`, `in_string`, `in_trigger`, `in_texture`, `out_number`, `out_trigger`,
  `out_texture`, …; `random()` for a `Math.random` at construction; `anim_frame()` / `before_frame()` to subscribe.
- **`ops::registry()`** returns the `Registry` (objName with version -> constructor). `ops/` mirrors the cables
  namespaces (`Ops.Math.Compare.Equals` is in `ops/math/compare.rs`); each module has a `register(r)` next to its ops.
- **`shader!("ops/<Op>/att_x.frag")`** (crate-internal macro): `include_str!` of a file under `shaders/`, from any module.

```rust
use laterna_content_cables::engine::{Builder, Engine, Op, PortId};

struct Double { input: PortId, out: PortId }

impl Op for Double {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.num(self.input) * 2.0;
        e.set_num(self.out, v);
    }
}

pub fn double(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Double { input: b.in_float("Number", 0.0), out: b.out_number("Result") })
}
// in the module's register(r: &mut Registry): r.insert("Ops.Math.Double", double);
```

Loading and drawing a patch:

```rust
let ctx = laterna_base_gl::OffscreenGlContext::new(640, 360)?;
let (mut patch, report) = laterna_content_cables::Patch::load(&ctx, "patch.json", None, 10.0)?;
patch.frame(1.0, ctx.fbo); // via Content
```

Porting an op (read the JS, port ports in order, vendor shaders, register, add a conformance case): see the
"Porting an op" loop in `CLAUDE.md` at the repo root.
