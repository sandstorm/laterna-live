# laterna-algo-keyframes

**cables.gl's keyframe animation and timeline clock, giving the same numbers as in the browser.**

Deterministic, with no effects outside itself: it reads no files and has no clock. You hand it keys and times; it hands
back the animated value at each time. It is a 1:1 port of cables' `Anim` / `AnimKey` and `CABLES.Timer`.
State between calls:

- **`Anim`**: none you can see. It is built whole (keys and loop mode) and never changed; a change builds a new one.
  `value_at(t)` takes `&self` and depends only on the keys and `t`. Inside it keeps two caches: the key found last
  time (the next lookup starts there) and a cubic spline key's sampled curve, built on first use.
- **`Timer`**: real state, as a timeline has: playing or paused, where it started, the offset after a pause. `time()`
  depends on the calls before (`play_at`, `pause`, `set_time`, `update(now)`).

## Keyframes, briefly

An animated value is stored as a few **keys**: at this time, this value. Between two keys the value follows the
first key's **easing**: a straight line (linear), a jump (absolute), a curve (cubic, bounce, …).

```
value
 10 ┤                ● key (t 2.0, v 10)          time   0.0   1.0   2.0   3.0
    │            ╱                                value  0.0   5.0  10.0  10.0  (linear; after the last
  5 ┤        ╱       linear: a straight line                                    key it holds, unless it loops)
    │    ╱
  0 ●────────────────────────► time (s)
    key (t 0.0, v 0)   1     2     3
```

A cables patch file stores them on the port, as JSON (`t` time, `v` value, `e` easing number, `loop`):

```rust
let port: serde_json::Value = serde_json::json!({
    "name": "posX",
    "anim": { "keys": [ { "t": 0.0, "v": 0.0, "e": 0 }, { "t": 2.0, "v": 10.0, "e": 0 } ], "loop": 0 }
});
```

## Core Idea: two separate tools

```
 A  port["anim"] ──────► Anim::from_json ─┐
    Vec<Key> + Loop ──► Anim::new ────────┴──► Anim ──► value_at(time) ──► f64
                                                          ▲
 B  clock reading (s) ──► Timer::update(now) ──► time() ──┘  the timeline time: where the patch's playhead is
         play / pause / set_time / set_delay
```

- **A** answers "what is the value at this time?" Ask it any time, in any order.
- **B** is the patch's playhead: it turns a clock reading into the timeline time, and can be paused or moved.
  A cables patch feeds B's time into A; you can just as well feed A your own time.

## A: values at a time (`Anim`)

Input: keys, from the patch file or in code; then a time in seconds.

```rust
use laterna_algo_keyframes::{easing, Anim, Key, Loop};

let from_file = Anim::from_json(&port["anim"]);

let anim = Anim::new(
    vec![
        Key::new(0.0, 0.0, easing::LINEAR), // time, value, easing of the stretch that starts here
        Key::new(2.0, 10.0, easing::CUBIC_INOUT),
        Key::new(3.0, 4.0, easing::LINEAR),
    ],
    Loop::Mirror, // Off (hold), Repeat, Mirror, Offset
);
let held = Anim::constant(1.0);                   // one value at every time
let repeating = anim.with_looping(Loop::Repeat); // a new Anim; `anim` stays as it was
```

Output: `value_at(time)`.

```rust
let v: f64 = anim.value_at(1.0);   // 5.0: halfway between the first two keys
let end: f64 = anim.length();      // 3.0: the time of the last key
let done = anim.has_ended(4.0);    // true: past the last key (looping or not)
assert_eq!(from_file.value_at(1.0), 5.0);
```

Before the first key the value is the first key's; after the last key it holds the last (or loops).

## B: the timeline clock (`Timer`)

Input: a clock reading in seconds, every frame. It starts paused.

```rust
use laterna_algo_keyframes::Timer;

let mut timer = Timer::default();
timer.play_at(100.0);   // start playing at clock reading 100 s
timer.update(101.5);    // every frame: the clock now
assert_eq!(timer.time(), 1.5);
timer.pause();          // time() stays at 1.5 while paused
timer.set_time(10.0);   // jump the playhead
```

Output: `time()`, seconds on the timeline. `is_playing()`; `set_delay(d)` shifts it back by `d`; `overwrite(Some(t))`, `t` ≥ 0,
replaces it (cables' `timer.overwriteTime`).

## Example: an animated port, as a cables patch runs it

```rust
use laterna_algo_keyframes::{Anim, Timer};

// once, when the patch loads: the port's keys and a playing timer
let pos_x = Anim::from_json(&port["anim"]);
let mut timer = Timer::default();
let start = std::time::Instant::now();
timer.play_at(0.0);

for _frame in 0..3 {
    // every frame: the clock moves the playhead, the playhead picks the value
    timer.update(start.elapsed().as_secs_f64());
    let x = pos_x.value_at(timer.time());
    println!("posX = {x:.2}"); // draw with it
}
```

Keys whose easing is `easing::CLIP` play another animation: `value_at_with(time, &mut |clip_id, perc| …)` asks you
for its value. To change keys, take `keys()`, edit a copy and build a new Anim: `Anim::new` sorts them,
`with_keys` keeps their order (cables ops that edit keys in place). The only dependency is `serde_json`.
