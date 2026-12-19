# laterna-base-log

**The `log` crate's lines kept: the last ones in memory, each also to the terminal and a file.**

A base crate: the logger itself, no idea of what logs. Code anywhere writes `log::info!`, `log::warn!`; this crate is
installed once by the program and decides where the lines go.

## Logging, briefly

The `log` crate is the facade: a library calls `log::info!("loaded {}", name)` and does not know whether anything
listens. A program installs one logger at its start; from then on every line goes to it, with its **level** (error,
warn, info, debug, trace) and its **target** (the module it comes from, e.g. `laterna_core::me`).

```
 log::warn!("{}: output down", me)   ──►  Record { level: Warn, target: "laterna_core::me::outputs", args }
                                                          │ the installed logger
                                                          ▼
                                              "warning: LED: output down"
```

## Core Idea

```
 log::info! / warn! / error!  (any thread, any crate)
   │ Settings.level, Settings.only (target prefix): the rest is dropped
   ▼
 Ring ─┬─► lines: VecDeque<Line>, the last Settings.keep ──► last(n) ──► Vec<Line>  (e.g. a status page)
       ├─► stderr (Settings.stderr): the line as a person reads it
       └─► file (Settings.file): "   12.345 WARN  laterna_core::me: LED: output down"
```

A `Line` displays as a person reads it: the text, `warning: ` or `error: ` before it when it is one.

## Input

`Settings`, once, before the first line that should be kept:

```rust
let settings = laterna_base_log::Settings {
    keep: 200,                          // lines kept for last(n)
    only: "laterna",                    // targets starting with this; "" keeps every crate's lines
    level: log::LevelFilter::Info,      // and less: Warn, Error
    stderr: true,                       // also to the terminal
    file: std::fs::File::create("run.log").ok(), // also to a file, with time, level and target
};
laterna_base_log::install(settings)?;   // Err: there is a logger already
```

Then plain `log` macros everywhere.

## Output

```rust
let lines: Vec<laterna_base_log::Line> = laterna_base_log::last(40); // the newest 40, the oldest first
for l in &lines {
    l.secs;   // f64: seconds since install
    l.level;  // log::Level
    l.target; // String: the module
    l.text;   // String: the message
    println!("{}", l); // "warning: LED: output down"
}
```

Lines before `install`, and lines `level` or `only` drop, are nowhere.

## Example: keep a program's own lines and show the last ones

```rust
use laterna_base_log::{install, last, Settings};

fn main() -> Result<(), String> {
    install(Settings { keep: 3, only: "readme", ..Default::default() })?;
    for i in 1..=5 {
        log::info!("frame {}", i);
    }
    log::warn!("output down");
    // the last three: "frame 4", "frame 5", "warning: output down"
    for l in last(10) {
        println!("{:7.3} {}", l.secs, l);
    }
    Ok(())
}
```

Depends on `log` and `parking_lot`.
