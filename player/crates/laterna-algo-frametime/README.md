# laterna-algo-frametime

The maths of frame time, values in and values out: even animation time from uneven frame moments, what a frame's
time went to, how full the machine is, why pictures dropped, and when to swap a window whose queue is full.

Rule of the `algo` group: no threads, files, sockets, devices, GL, global state or clock of its own; no crate of
ours. Every time is an argument (seconds as `f64`, or an `Instant` handed in).

## What it hides

- `Steady`: a frame's moment on screen is a whole number of periods after the last, but the moment its thread
  renders wanders by milliseconds. `Steady` advances by exactly one period per frame and still follows the wall clock:
  a single late frame changes nothing, a small lasting offset is made up by running a few per cent faster or slower,
  frames that stay late or a long stall are followed in whole periods. It never goes back.
- `SwapDelay`: when a window's swap keeps waiting (its queue frees a buffer only some ms after the refresh), how
  long to wait before the swap instead (waiting there holds no lock); it backs off slowly once swaps are fast again.
- The arithmetic of per-second statistics and of the load each part of a frame puts on its limit.

## Public interface

- **`Steady::default()`, `advance(wall_s, period_s) -> time`**, `time()`.
- **`SwapDelay::default()`, `swapped(waited_s, refresh_s)`**; `s`: the seconds to wait before the next swap.
- **`Stage`** (`Clock`, `Turn`, `Commands`, `Sources`, `Compose`, `Outputs`, `Window`, `Multiview`, `Pace`; `ALL`,
  `name()`, `idle()`), **`Times`** (ms per stage: `get(stage)`, `work()`), **`describe(&times)`** ("sources 3.1, mix 1.2").
- **`TimeWindowStats`**: the frames of a time window as long as the caller chooses (fps, late frames, worst
  interval, mean and worst `Times`, GPU ms per stage).
- **`Drops`**: `add(now, n, cause)` once a second; `last_minute(now)`, `recent(now)` (60 seconds), `last(now)`.
- **`Load { patch, mixer, gpu }`**: `headroom()` → what is left and the part that limits it.
- **`Cost`**: a source's cost per second (mean, CPU, max, GPU turn, fps, GPU ms); `waits()`.

The parts that read the clock (`Lap`, `Stats`, `CostMeter`) are the laterna binary's `src/timing.rs`.

```rust
use laterna_algo_frametime::Steady;

let mut s = Steady::default();
let period = 1.0 / 50.0;
// frame moments that wander by a millisecond give times exactly one period apart
let t0 = s.advance(10.000, period);
let t1 = s.advance(10.021, period);
assert!((t1 - t0 - period).abs() < 1e-9);
```
