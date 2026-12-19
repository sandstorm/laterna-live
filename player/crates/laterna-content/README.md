# laterna-content

The port for what Laterna Live can show: the `Content` trait and its controls (`Param`). Tiny on purpose. Every
kind of content implements it in its own crate (`laterna-content-cables`, `laterna-content-isf`,
`laterna-content-shadertoy`); the switcher's source threads (`SourceThread`: what renders a scene) and
`laterna-render` drive a `Box<dyn Content>` and know nothing else about it.

## What it hides

Nothing; it is an interface. It has no GL dependency: the framebuffer a frame is drawn into is a plain `u32` (a GL
framebuffer name of the context current on the calling thread).

## Public interface

What a source thread calls, with the content's GL context current:

| method                   | meaning                                                                               |
|--------------------------|---------------------------------------------------------------------------------------|
| `frame(time, fbo)`       | render the frame `time` seconds after the start into `fbo` (at the size it was loaded for); required |
| `set_live()`             | it runs live now: a frame that never ends panics instead of stalling, images load in the background |
| `params() -> Vec<Param>` | its controls (the switcher's SEL strip and web page)                                  |
| `set_param(name, &Json)` | a control's value, used from the next frame on                                        |
| `number(name)`           | a number it publishes (a cables patch's variables, e.g. `outSeconds`)                 |
| `take_log()`             | log lines since the last call                                                         |
| `note()`                 | what it can't do, if anything (`"unsupported: …"`)                                    |

A `Param` has `name`, `label`, `kind` and `default` (JSON); `Param::to_json()` is the form the web page gets. The
`ParamKind` decides the value's JSON:

| `ParamKind`                | value                                               |
|----------------------------|-----------------------------------------------------|
| `Float { min, max }`       | number (a slider with a range)                      |
| `Bool`                     | bool                                                |
| `Choice { values, labels }`| number                                              |
| `Color`                    | `[r, g, b, a]`, 0..1                                |
| `Point { min, max }`       | `[x, y]`                                            |
| `Text`                     | string                                              |
| `Event`                    | true for one frame                                  |
| `Image`                    | a file in the content's folder, or `"show:<path>"`  |

```rust
use laterna_content::Content;

/// Black, always.
struct Black;

impl Content for Black {
    fn frame(&mut self, _time: f64, _fbo: u32) {}
}
```
