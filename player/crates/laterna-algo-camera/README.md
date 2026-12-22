# laterna-algo-camera

**The laterna camera v1: a 3D scene's camera as eight values, the ray of each pixel, and where a point lands in the picture.**

Pure maths, no state. Every look with a 3D camera computes its rays the same way (the GLSL block `// --- laterna camera v1 ---` in
`tools/tutorial-looks/look.ts`); this crate does it in Rust, so that the switcher can tell which scenes have a camera and draw over
their picture (the camera path in the 3D view) exactly where the scene's own things are.

## Core idea

```
 eight controls ──► Camera { pos, target, roll, fov } ──► view() ──► View { pos, fwd, right, up, tan }
                                                                      │ ray(uv)      a pixel's direction
                                                                      └ project(p)   a point's uv and depth
```

- **Space**: y is up, the subject stands round the origin, about 2 units tall.
- **uv**: -1..1 from the bottom to the top of the picture; x on the same scale (-aspect..aspect).
- **ray**: `normalize(fwd + uv.x * right * tan(fov/2) + uv.y * up * tan(fov/2))`; right and up from the world's up (0, 1, 0),
  turned by the roll (straight down: up is +z).

## Input

The scene's controls' names: `CameraNames::of` finds the eight (`NAMES`: camPosX/Y/Z, camTargetX/Y/Z, camRoll, camFov), also
with the op's name before them (`shader/camPosX`); or a `Camera` built whole.

## Output

`CameraNames`: the scene's own names of the eight (None: it has no camera); its `camera` from values by name, its `values`. `View::ray`, `View::project`.

## Example

```rust
use laterna_algo_camera::{Camera, CameraNames, NAMES};

let params = NAMES.map(|name| format!("shader/{}", name));
assert_eq!(CameraNames::of(params.iter().map(String::as_str)).unwrap().0[6], "shader/camRoll");
let view = Camera { pos: [0.0, 2.1, 2.5], target: [0.0, -0.1, 0.0], roll: 0.0, fov: 43.6 }.view();
let (uv, depth) = view.project([0.0, 0.0, 0.0]).unwrap();   // the origin, a little above the middle
assert!(uv[1] > 0.0 && depth > 0.0);
```
