# laterna-algo-frametime

**Exact frame rates and frame times, the show's frames kept with the wall clock, and the numbers that say how well
frames keep up.**

Deterministic, with no effects outside itself: it has no clock, threads or GL. You hand it frame moments and
measured durations; it hands back frame numbers, a sleep before the next swap and frame statistics.
`Steady`, `SwapDelay` and `Drops` keep state between calls (`&mut self`): the same calls in the same order give the
same results.

## Frame time, briefly

A display or output card shows a new picture every **period**: at 50 Hz that is every 20 ms, at 59.94 Hz (NTSC
video: 60000 frames per 1001 seconds) every 16.683 ms. A rate is a fraction, and a moment is a whole number of
frames at that rate: frame 3 at 50 Hz is 60 ms, frame 60000 at 59.94 Hz is exactly 1001 s. Computed from the frame
number, a moment never drifts, however long the show runs.

The thread that renders the picture does not wake up exactly on time; it wanders by a few milliseconds. If an
animation used that "now", it would move in uneven steps (judder), although no picture was dropped.

```
display refresh:  │   20 ms   │   20 ms   │   20 ms   │   20 ms   │
render thread:    10.000      10.021      10.039      10.062      10.080   seconds on the wall clock
Steady frame:     0           1           2           3           4        at 50/1: 0, 0.02, 0.04, 0.06, 0.08 s
```

In Rust a rate is a `FrameRate`, a moment a `FrameTime`, a frame's cost a `Duration` per **stage** (the named steps of a
frame: clock, sources, mix, outputs, …):

```rust
use laterna_algo_frametime::{FrameTime, FrameRate, Stage, Times};
use std::time::Duration;

let ntsc = FrameRate::new(60000, 1001);                      // also FrameRate::parse("59.94"), "60000/1001"
let at = FrameTime::new(60000, ntsc);
assert_eq!(at.seconds(), 1001.0);                       // f64 seconds, for animations
let mut times = Times::default();                       // [Duration; 9]: per Stage
times.0[Stage::Sources as usize] = Duration::from_micros(3100);
times.0[Stage::Compose as usize] = Duration::from_micros(1200);
```

## Core Idea: four separate tools

The parts share nothing but `FrameRate` and `FrameTime`; use the one you need.

```
 A  "50", "59.94", "60000/1001" ──► FrameRate ──► FrameTime { frame, rate } ──► seconds() / since_zero()

 B  "now" at each frame ──► Steady::advance(now, rate) ──► FrameTime: one frame per frame, stays with the clock

 C  how long a swap waited ──► SwapDelay::swapped(waited, refresh) ──► delay(): sleep this long before the next swap

 D  time per Stage of a frame (Times) ──► TimeWindowStats (one per window, e.g. 1 s) ──► describe(&worst)
    pictures dropped, 1×/s ──────────► Drops::add ──► last_minute / recent / last
    share of patch, mixer, GPU ──────► Load::headroom ──► (room left 0..1, what limits it)
```

- **A** is the show's time: a frame number at a rate, exact.
- **B** is for animation: a clock ticks with it, animations read its frames' seconds.
- **C** is for an output window whose display queue is full: waiting before the swap costs nothing, waiting in it
  holds the GL lock.
- **D** is bookkeeping: is it smooth, what was dropped, how much room is left.

## A: rates and frame times (`FrameRate`, `FrameTime`)

Input: a rate as a person writes it, or as a card reports it (time scale / frame duration). Output: the moment of
any frame, as `f64` seconds or as a `Duration` to the nanosecond.

```rust
use laterna_algo_frametime::{FrameTime, FrameRate};
use std::time::Duration;

let rate: FrameRate = "59.94".parse().unwrap();              // 60000/1001; whole numbers stay whole: "50" is 50/1
assert_eq!(rate.to_string(), "59.94");                  // two decimals, read back as the same rate
assert_eq!(rate.period(), Duration::from_nanos(16_683_333));
let card = FrameRate::new(60000, 1001);                      // a video card's time scale and frame duration
assert_eq!(card, rate);

let k = FrameTime::new(120, FrameRate::per_second(60));
assert_eq!(k.seconds(), 120.0 / 60.0);                  // bit for bit: frame k at n/1 is k as f64 / n as f64
let later = k.plus(30);
assert_eq!(later.seconds_since(k), 0.5);
```

## B: frames kept with the wall clock (`Steady`)

Input: "now" (a `Duration` on any clock that does not jump) and the rate, once per frame. Output: that frame
(`FrameTime`).

```rust
use laterna_algo_frametime::{FrameTime, FrameRate, Steady};
use std::time::Duration;

let r50 = FrameRate::per_second(50);
let mut steady = Steady::default();
let f0 = steady.advance(Duration::from_millis(10_000), r50); // the first frame: frame 0
let f1 = steady.advance(Duration::from_millis(10_021), r50); // 1 ms late: still the next frame
assert_eq!((f0, f1), (FrameTime::new(0, r50), FrameTime::new(1, r50)));
assert_eq!(steady.frame(), Some(f1));                         // the last frame, without advancing
```

Jitter and a single late frame change nothing. A lasting offset of more than half a period (a frame lost, a display
at 59.94 where 60 was meant) is made up by one frame skipped or shown twice. Frames that stay late, or a stall, are
followed in whole periods. Another rate: the frame nearest the same moment at the new rate. It never goes back.

## C: when to swap (`SwapDelay`)

Input: after each swap, how long it waited and the display's period. Output: `delay()`, how long to sleep before
the next.

```rust
use laterna_algo_frametime::SwapDelay;
use std::time::Duration;

let mut delay = SwapDelay::default();
for _ in 0..3 {
    delay.swapped(Duration::from_millis(7), Duration::from_micros(16_667)); // three swaps in a row waited 7 ms
}
assert!(!delay.delay().is_zero());     // sleep delay.delay() before the next swap (never past 0.6 periods)
```

## D: frame statistics (`Times`, `TimeWindowStats`, `Drops`, `Load`)

Input: the time per stage, pictures dropped per second, load shares. Output: fps and late frames, the busiest
frame as text, drops over the last minute, room left and what limits it.

```rust
use laterna_algo_frametime::{describe, Drops, Load, Stage, TimeWindowStats, Times};
use std::time::{Duration, Instant};

let mut times = Times::default();
times.0[Stage::Sources as usize] = Duration::from_micros(3100);
let stats = TimeWindowStats { fps: 49.0, late: 1, longest: Duration::from_millis(41), worst: times, ..Default::default() };
println!("{} fps, busiest frame: {}", stats.fps, describe(&stats.worst)); // "sources 3.1" (ms)
let work: Duration = times.work();        // the stages that are work (Clock, Window and Pace are spare time)

let mut drops = Drops::default();
drops.add(Instant::now(), 2, "patch not done".into()); // once a second: pictures dropped in it, and why
let lost: u32 = drops.last_minute(Instant::now());     // 2

let (room, limit) = Load { patch: 0.25, mixer: 0.1, gpu: Some(0.5) }.headroom(); // (0.5, "GPU")
```

`Cost` (a source's time per frame, its CPU part, GPU time, fps) is the same kind of plain record, per source.
Milliseconds appear only where a person reads them (`describe`); everything else is a `Duration`.

## Example: a 59.94 Hz render loop

```rust
use laterna_algo_frametime::{describe, FrameRate, Stage, Steady, Times};
use std::time::{Duration, Instant};

let rate = FrameRate::new(60000, 1001);
let start = Instant::now();
let mut steady = Steady::default();
for _ in 0..3 {
    // this frame: from the wall clock, one frame per frame
    let frame = steady.advance(start.elapsed(), rate);

    // render the frame at frame.seconds(), and book how long it took
    let rendered = Instant::now();
    let mut times = Times::default();
    times.0[Stage::Sources as usize] = rendered.elapsed();

    // more work than a period: tell someone
    if times.work() > rate.period() {
        println!("frame {} too slow: {}", frame.frame, describe(&times));
    }
    std::thread::sleep(Duration::from_millis(1));
}
```
