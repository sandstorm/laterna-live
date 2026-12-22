# Camera paths (2026-12-22)

**2026-12-22, later: the 3D view was removed at the owner's request** ("komisch, entfernen"). Gone: `laterna-switcher`
`scene_view/` and `render/lines.rs`, `Snapshot::scene_view`, `GET /api/scene-view`, `ShowCommand::ViewScene`, the JPEG
encoding (`jpeg-encoder`), the page's 3D toggle and `extensions/timeline/scene-view/`. Kept: the camera standard v1 and
`CameraNames`, the camera pad (orbit and fly), Key camera / Unkey / [ ], the smooth spline. The section "The 3D view" below
describes what was there.

The camera of a 3D scene flies along a path during a timeline clip, keyed and seen as in Blender.

## The standard: laterna camera v1

- Eight float controls: `camPosX/Y/Z`, `camTargetX/Y/Z`, `camRoll` (degrees), `camFov` (vertical, degrees). Each has a `// range`.
- y is up. The subject sits around the origin and is about 2 units tall.
- The ray for pixel uv (-1..1, x scaled by the aspect) is `normalize(fwd + uv.x*right*tan(fov/2) + uv.y*up*tan(fov/2))`.
  right and up come from world up, turned by the roll. Looking straight down, up is +z (straight up: -z).
- The GLSL block is `CAMERA` in `tools/tutorial-looks/look.ts` (`// --- laterna camera v1 ---` … `// --- end camera ---`).
  Wireframe N, Light Torus and Glass Cubes use it; Glass Cubes is built from ops (`cameraOps` in `tools/tutorial-show.ts`:
  LookatCamera, with the eye offset that cancels cables' `translate(0,0,-2)`).
- A scene "has a camera" when its params contain all eight. `laterna-algo-camera::has_camera` checks this, and it goes to the
  page as `Scene.camera`. The same maths lives in Rust (`laterna-algo-camera`) and TypeScript (`web-ui/src/core/camera`).
- A look's own motion is an offset that a control turns off (Light Torus `turn`, Wireframe N `wander`, Glass Cubes `sway`).
  Its values are the default camera.
- Glass Cables is left out: it is a 2D look (tubes in frame coordinates).

## The spline

- Camera keys get the ease `smooth` (the page's default for the eight names).
- It is a cubic Hermite (Catmull-Rom). The tangent at key i is (v[i+1]-v[i-1]) / (t[i+1]-t[i-1]); at the first and last key it
  is 0. The curve passes through the keys, has no corners, and holds still with one key.
- Rust (`laterna-core` keyframes.rs `smooth`) and the page (`keyedValue`) use the same weights. Tests in both check the same
  numbers (at(2.0) = 1.38333 for keys (0,0) (1,2) (3,1) (3.5,4)).
- Key camera (K, the button, the Speed Editor's LIVE O/WR) keys all eight at the playhead, snapped to the beat when SNAP is on.
  It is one undo step and drops the clip's own camera values. `[` and `]` go to the key before or the next. Shift-K or Unkey
  removes the key.

## The 3D view

The Timelines top half has a 3D button in the clip panel's head. The view sits beside the clip's values.

- Mouse and touch: drag orbits, Shift or two fingers pan, the wheel or a pinch zooms.
- Buttons: Frame (F), Shot (0: look through the shot camera), Grid.
- Clicking a key dot selects the key and moves the playhead to it. Dragging the dot moves the key's position in the picture's
  plane; Alt-drag moves its target instead. Each drag is one undo step.
- The page sends `ShowCommand::ViewScene` again every 0.7 s while the view is shown; the request holds for 2 s.
- It loads `GET /api/scene-view` (a JPEG) one picture at a time, at most 15 a second.

Where it renders: in `laterna-switcher/src/scene_view/`, a thread of its own.

- It has its own GL context in the share group and its own copy of the clip's scene (a `SourceThread`, 640x360). No ME reads
  that copy and the thread waits for nothing an ME holds, so program is never touched.
- With the editor camera, the eight camera values are replaced and their beat or sound animations are dropped.
- It reads the scene's frame, then `render/lines.rs` draws over it, in one pass: the shot camera's frustum, the path (24
  points a second of the clip), the key dots (the selected one in orange) and the grid.
- It reads the result back through `pack::Readback`, encodes a JPEG (quality 78, about 30 to 60 kB) and puts it in
  `Snapshot::scene_view`.
- When nobody asks, the copy of the scene is dropped and nothing renders.
- Why not an ME's preview: the eye would show on an output and on the multiview, and a timeline on air locks its preview.

What it costs:

- the scene rendered once more at 640x360, 15 times a second;
- a 0.9 MB readback that waits for the GPU (on the thread's own context);
- a JPEG encode of about 3 to 5 ms on the CPU.

The tuning constants are `SIZE`, `FPS` (scene_view/mod.rs), `QUALITY` and `FRAME_WAIT` (thread.rs) and `PER_SECOND`
(path.rs). For a heavy scene, lower `FPS` or `SIZE` first.

Not done:

- The Speed Editor wheel does not move the editor camera.
- The view keeps 16:9 whatever the ME's aspect is, so the frustum is drawn at 16:9.
