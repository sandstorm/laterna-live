# laterna-algo-frametime

**Even animation time from uneven frames, and the numbers that say how well frames keep up.**

Deterministic, with no effects outside itself: it has no clock, threads or GL. You hand it frame moments and
measured milliseconds; it hands back animation time, a sleep before the next swap and frame statistics.
It keeps state between calls (`&mut self`): the same calls in the same order give the same results.

## Frame time, briefly

A display or output card shows a new picture every **period**: at 50 Hz that is every 20 ms. The thread that renders
the picture does not wake up exactly on time; it wanders by a few milliseconds. If an animation used that "now", it
would move in uneven steps (judder), although no picture was dropped.

```
display refresh:  │   20 ms   │   20 ms   │   20 ms   │   20 ms   │
render thread:    10.000      10.021      10.039      10.062      10.080   seconds on the wall clock
Steady time:      10.000      10.020      10.040      10.060      10.080   exactly one period apart
```

In Rust a frame moment is a plain `f64` of seconds, and a frame's cost is milliseconds per **stage** (the named
steps of a frame: clock, sources, mix, outputs, …):

```rust
use laterna_algo_frametime::{Stage, Times};

let now: f64 = 10.021;    // seconds, on whatever clock you use
let period: f64 = 0.02;   // 50 frames per second
let mut times = Times::default();     // [f32; 9]: ms per Stage
times.0[Stage::Sources as usize] = 3.1;
times.0[Stage::Compose as usize] = 1.2;
```

## Core Idea: three separate tools

The parts share nothing; use the one you need.

```
 A  "now" at each frame ──► Steady::advance(now, period) ──► time: one period per frame, stays with the clock

 B  how long a swap waited ──► SwapDelay::swapped(waited, refresh) ──► delay(): sleep this long before the next swap

 C  ms per Stage of a frame (Times) ──► TimeWindowStats (one per window, e.g. 1 s) ──► describe(&worst)
    pictures dropped, 1×/s ──────────► Drops::add ──► last_minute / recent / last
    share of patch, mixer, GPU ──────► Load::headroom ──► (room left 0..1, what limits it)
```

- **A** is for animation: patches and videos read its time.
- **B** is for an output window whose display queue is full: waiting before the swap costs nothing, waiting in it
  holds the GL lock.
- **C** is bookkeeping: is it smooth, what was dropped, how much room is left.

## A: even time (`Steady`)

Input: "now" (seconds) and the period it is meant to have, once per frame. Output: that frame's time.

```rust
use laterna_algo_frametime::Steady;

let mut steady = Steady::default();
let t0 = steady.advance(10.000, 0.02); // the first frame: its "now"
let t1 = steady.advance(10.021, 0.02); // 1 ms late: still exactly 10.020
assert!((t1 - t0 - 0.02).abs() < 1e-9);
let t = steady.time();                 // the last frame's time, without advancing
```

A single late frame changes nothing. A small lasting offset (a display at 59.94 instead of 60 Hz) is made up by
running a few per cent faster or slower. Frames that stay late, or a stall, are followed in whole periods. It never
goes back.

## B: when to swap (`SwapDelay`)

Input: after each swap, how long it waited and the display's period. Output: `delay()`, seconds to sleep before the next.

```rust
use laterna_algo_frametime::SwapDelay;

let mut delay = SwapDelay::default();
for _ in 0..3 {
    delay.swapped(0.007, 1.0 / 60.0); // three swaps in a row waited 7 ms: the queue is full
}
assert!(delay.delay() > 0.0);         // sleep delay.delay() before the next swap (it never grows past 0.6 periods)
```

## C: frame statistics (`Times`, `TimeWindowStats`, `Drops`, `Load`)

Input: milliseconds per stage, pictures dropped per second, load shares. Output: fps and late frames, the busiest
frame as text, drops over the last minute, room left and what limits it.

```rust
use laterna_algo_frametime::{describe, Drops, Load, TimeWindowStats, Times};
use std::time::Instant;

let stats = TimeWindowStats { fps: 49.0, late: 1, worst_ms: 41.0, worst: times, ..Default::default() };
println!("{} fps, busiest frame: {}", stats.fps, describe(&stats.worst)); // "sources 3.1, mix 1.2"
let work: f32 = times.work();             // ms of the stages that are work (Clock, Window and Pace are spare time)

let mut drops = Drops::default();
drops.add(Instant::now(), 2, "patch not done".into()); // once a second: pictures dropped in it, and why
let lost: u32 = drops.last_minute(Instant::now());     // 2

let (room, limit) = Load { patch: 0.25, mixer: 0.1, gpu: Some(0.5) }.headroom(); // (0.5, "GPU")
```

`Cost` (a source's ms per frame, CPU part, GPU ms, fps) is the same kind of plain record, per source.

## Example: animation time for a 50 Hz render loop

```rust
use laterna_algo_frametime::{describe, Stage, Steady, Times};
use std::time::Instant;

let start = Instant::now();
let mut steady = Steady::default();
for _ in 0..3 {
    // the animation time of this frame: from the wall clock, but evenly spaced
    let time = steady.advance(start.elapsed().as_secs_f64(), 1.0 / 50.0);

    // render the frame at `time`, and book how long it took
    let rendered = Instant::now();
    let mut times = Times::default();
    times.0[Stage::Sources as usize] = rendered.elapsed().as_secs_f32() * 1000.0;

    // more work than a period: tell someone
    if times.work() > 20.0 {
        println!("frame at {:.3} s too slow: {}", time, describe(&times));
    }
}
```
