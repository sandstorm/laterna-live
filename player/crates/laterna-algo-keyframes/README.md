# laterna-algo-keyframes

cables.gl's keyframe animation (its `Anim` / `AnimKey`) and the patch timeline clock (`CABLES.Timer`), ported 1:1
so that animated patches evaluate to the same numbers as in the browser. Its only user is
`laterna-content-cables` (animated ports, the Anim ops, glTF animations): the gain is a border around 500 lines of
exact maths, not reuse.

Rule of the `algo` group: no threads, files, sockets, devices, GL, global state or clock of its own; no crate of
ours. Times are arguments; the only dependency is `serde_json` (a port's animation as the patch stores it).

## What it hides

- The 28 easings as cables computes them (linear, absolute, smoothstep, cubic / expo / sine / back / elastic /
  bounce / quart / quint in, out, in-out), and the cubic spline with its control points, sampled as cables does.
- Loops (off, repeat, mirror, offset), keys that play another animation (clips), finding the key for a time.
- The timer's play / pause / set-time / delay / overwrite arithmetic, on a clock reading handed in.

## Public interface

- **`Anim::from_json(&port["anim"])`**, or `Anim::default()` + `push_key(time, value, easing)`; fields `keys`,
  `looping` (`LOOP_OFF` … `LOOP_OFFSET`).
- **`value_at(time)`**; `value_at_with(time, clip)` when keys play other animations (`clip(name, t)` gives their
  values); `set_value(time, value)`, `key_index(time)`, `length()`, `length_loop()`, `loop_index(time)`,
  `has_ended(time)`, `has_clips()`.
- **`Key::new(time, value, easing)`**; fields `time`, `value`, `easing`, the spline's `cp1` / `cp2`, `clip_id`.
- **`easing::*`**: the easing numbers as cables stores them (`easing::LINEAR`, `easing::CUBICSPLINE`, …).
- **`Timer`**: `update(now)` each frame, `time()`, `play()` / `play_at(now)` / `pause()` / `toggle_play()`,
  `set_time(t)`, `set_delay(d)`, `is_playing()`; `overwrite` (≥ 0 replaces the clock, `timer.overwriteTime`).

```rust
use laterna_algo_keyframes::{easing, Anim};

let mut a = Anim::default();
a.push_key(0.0, 0.0, easing::LINEAR);
a.push_key(2.0, 10.0, easing::LINEAR);
assert_eq!(a.value_at(1.0), 5.0);
```
