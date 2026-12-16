# Should cables-native be rewritten in Zig?

2026-12-16. Based on the code in `player/` as of today.

## Verdict

**No.** A Zig rewrite would not be faster at run time, would make about 5 % of the code nicer to read and about
75 % of it longer and harder to get right, and would cost weeks of porting plus a second round of pixel-parity work.
The parts of Rust that hurt readability here can be fixed in Rust for a small fraction of that cost (last section).

Not checked for this analysis: the state of Zig releases after mid-2026 (my knowledge ends there; Zig was still
pre-1.0 with breaking changes in every release), build times, and a CPU profile of a frame. Where a claim below
depends on one of these, it says so.

## What the project is made of

| Area | Lines of Rust | Share |
|---|---:|---:|
| Ops (`cables-core/src/ops`, 271 `impl Op`) | 32,459 | 60 % |
| Engine, GL layer, glTF, fonts, images, audio (rest of `cables-core`) | 8,947 | 16 % |
| Binary: switcher, outputs, editor backend, DeckLink, Syphon (`src/`) | 12,074 | 22 % |
| `isf` + `shadertoy` | 976 | 2 % |
| **Total** (89 files) | **54,520** | |

Plus two shims that are not Rust and would stay as they are in either language: `native/decklink_shim.cpp`,
`native/syphon_shim.m`.

How the code uses the language (occurrences across all 89 files):

| Rust feature | Count | What Zig offers instead |
|---|---:|---|
| `String` | 894 | `[]u8` + an allocator + a decision who frees it, each time |
| `Vec<` | 673 | `ArrayList` + allocator + `deinit` |
| `format!` | 489 | `std.fmt.allocPrint` + free, or a buffer |
| iterator calls (`iter/map/filter/collect`) | 1,284 | `for` loops |
| `match` | 598 | `switch` (good for tagged unions, no nested patterns) |
| `.clone()` | 624 | explicit copy or manual reference counting |
| `Rc<` (shared arrays/textures in `Value`) | 113 | hand-written refcount, `retain`/`release` at each use |
| `Arc<` / `Mutex<` (switcher threads) | 83 | same primitives, but nothing checks their use |
| `dyn` (mostly `Box<dyn Op>`) | 607 | hand-built vtable (comptime can generate it) |
| `impl … for` | 307 | no traits; duck typing via `anytype` or vtables |
| `Result<` / `?;` | 177 / 255 | error unions + `try`; errors carry no message |
| `unsafe` | 260 | not needed, FFI is plain code |
| explicit lifetimes | 16 | not needed |
| `macro_rules!` | 14 | `comptime` |
| `#[test]` | 81 | `test` blocks |

Two numbers stand out. Explicit lifetimes appear 16 times and `RefCell` 28 times: the code does not fight the
borrow checker. The engine uses index handles (`OpId`, `PortId` = `usize`), which is the same design a Zig
version would use. The usual reason to leave Rust is absent here.

## Performance

No gain to expect.

- Both compile through LLVM with the same optimizations. For the same data layout the machine code is equivalent.
- The work per frame is: walk the op graph (one indirect call per trigger/change), then GL calls. The indirect call
  costs the same as a Zig vtable call. The GL driver and the GPU do the rest, and neither sees the host language.
- Zig `ReleaseFast` drops bounds checks, Rust keeps them. On this kind of code that is typically low single-digit
  percent of CPU time, and CPU time is not the limit of a GPU-bound renderer. It is also the mode in which a wrong
  index corrupts memory silently instead of stopping.
- Zig's explicit allocators make a per-frame arena easy. If a profile shows allocation in the frame loop (the 624
  `.clone()` and 489 `format!` are where to look), the fix in Rust is the same idea: reuse buffers, or `bumpalo`.
  This is a few targeted edits, not a rewrite.

If frame time needs to improve, a profile on the GPU machine decides where. I have not run one for this analysis.

## Readability, by part of the code

**Ops (60 %): worse in Zig.** An op today is a struct of port ids, a constructor and an `impl Op` with the
handlers it needs, for example `ToggleBool` in `ops/logic.rs:55`. The logic reads close to the JS original. In Zig:

- Every string, array and formatted message needs an allocator and a matching free. Ops that build arrays, text or
  shader source (arrays.rs, text.rs, patchops.rs, customshader) get an extra line per allocation and a class of
  bugs (leak, double free, use after free) that Rust rules out.
- `Value` holds shared arrays and textures (`Rc`). In Zig each hand-off between ports becomes a manual
  `retain`/`release`. cables passes arrays by reference everywhere, so this touches most array ops.
- No closures and no iterator chains: 1,284 iterator calls become loops. Sometimes clearer, mostly longer.
- No default trait methods. The 13 optional handlers of `Op` (`engine.rs:113`) would be a comptime-generated
  vtable that checks `@hasDecl` for each. This works well, but a misspelled handler name is then silently never
  called, where Rust reports an error.
- Zig analyses only code that is referenced. An op that is never registered is not type-checked.

Expect the op code to grow by 15–30 %. That is an estimate from the counts above, not a measurement.

**GL and FFI layer (about 5 %): better in Zig.** `gl.rs` (42 `unsafe`), `cgl.rs` (31), `gpu_probe.rs` (31),
`syphon.rs` (18), `gpu_timer.rs` (17), `texture.rs` (16), `decklink.rs` (11). In Zig these are ordinary code:
`std.DynLib` for EGL/GLES, `@cImport` for FFmpeg and the shim headers, no `transmute`, no `extern "C"` blocks
(54 today). `build.rs` and the `cc` crate would be replaced by `build.zig`, which compiles the C, Objective-C and
C++ shims itself and cross-compiles to Linux from the Mac without a second toolchain. This is the real attraction
of Zig for this project.

**Switcher and outputs (22 %): riskier in Zig.** `src/live` runs one GPU thread per bus plus MIDI, web and clock
threads, sharing state through 83 `Arc`/`Mutex` uses and channels. Rust refuses to compile code that hands a
non-thread-safe value to another thread. Zig compiles it. A data race or use-after-free there shows up as a rare
crash or a corrupted frame during a show, which is the worst place for this project to have it. In `ReleaseFast`
it does not even stop with a message.

**Engine (16 %): about equal.** Index-based graph, enums, a tagged `Value`. Reads the same in both.

## Libraries that would have to be replaced

358 packages are in `Cargo.lock`. The ones the code depends on directly, and what a Zig version would use:

| Today (Rust crate) | Zig route | Note |
|---|---|---|
| `zune-png`, `zune-jpeg`, `image-webp` | libpng / libjpeg-turbo / libwebp (C) | decoded pixels must match Chrome; JPEG output differs between decoders, so parity has to be re-proven |
| `moxcms` (ICC → sRGB) | lcms2 (C) | rounding differs, same parity question |
| `ab_glyph`, `ttf-parser` + `fonts.rs` | FreeType or stb_truetype (C) | `fonts.rs` is tuned to Chrome's canvas text against this rasterizer; this is the most expensive piece to redo |
| `gltf` | cgltf (C) or zgltf | `gltf_load.rs` is 2,074 lines on top of the typed crate API |
| `ffmpeg-next` | `@cImport` of libav* | simpler in Zig |
| `cpal`, `rustfft` | miniaudio, pffft/kissfft (C) | FFT output feeds visuals; small numeric differences |
| `winit`, `raw-window-handle` | GLFW or SDL (C) | fullscreen/HDMI handling to redo and retest on both OSes |
| `midir` | RtMidi / PortMidi (C) | |
| `tungstenite`, `tiny_http` | `std.http` + a WebSocket library | std API changed between Zig releases |
| `ratatui` | libvaxis | `decklink_setup.rs` is 1,211 lines of UI |
| `serde_json` | `std.json` | adequate |
| `objc2` | zig-objc | adequate |

Most replacements are C libraries. That is workable, but it turns "Rust crates where they fit" into "C libraries
with their own build and memory rules", and the project would then carry C dependencies for everything it now
gets from memory-safe crates.

## Cost and risk of the rewrite

- **Size:** 54.5k lines to port, roughly 65–70k lines of Zig afterwards (estimate).
- **The conformance suite helps a lot:** every op can be checked frame by frame against the same references, so
  the port can be verified mechanically. This is the strongest argument that a rewrite is *possible*.
- **Parity work comes back:** text, JPEG, ICC and FFT results change with the libraries. Cases that are at
  SSIM 1.0 today would need new investigation.
- **Language stability:** Zig had no 1.0 as of mid-2026 and changed `std` I/O and the build API between releases.
  A 65k-line code base would have to follow these changes. Rust code written in 2021 edition still compiles.
- **Who writes the code:** most of this code is written by an agent. Models have seen far more Rust than Zig, and
  Zig's API changes mean much of what they have seen is outdated. More important: the Rust compiler rejects a large
  share of agent mistakes (ownership, threads, missing match arms) before anything runs. In Zig those mistakes
  compile and must be caught by the conformance run or on stage.
- **Time:** during the rewrite no ops, no switcher features and no show preparation get done.

## When Zig would be the right choice

- The project were mostly FFI glue (it is 5 %).
- The borrow checker forced awkward designs (16 lifetimes, 28 `RefCell`: it does not).
- Rust build times blocked the work loop. Not measured here; if they do, that is worth looking at on its own
  (`cargo build --timings`, split of `cables-core`, a faster linker) before changing language.
- Cross-compiling the C/C++ shims were a recurring problem. `cargo-zigbuild` uses Zig's toolchain as the C
  compiler and linker for a Rust build and gives that benefit without porting anything.

## What would make the code easier to read instead

These address the same wish (easier, more readable) inside Rust:

1. **Declare an op's ports once.** Today each op names its ports in the struct and again in the constructor
   (`ops/logic.rs:71-83`). A small declarative macro, or a builder that returns the struct, would remove about a
   third of the lines of simple ops.
2. **Split the largest files** by op family: `patchops.rs` (2,226 lines), `bus.rs` (2,097), `gltf_load.rs` (2,074),
   `arrays.rs` (1,924), `logic.rs` (1,704), `text.rs` (1,694).
3. **Confine `unsafe` to the GL wrapper.** Give `gl.rs` safe methods so `cgl.rs`, `texture.rs`, `mixer.rs`,
   `pack.rs` and the `isf` crate (about 80 `unsafe` together) need none.
4. **Profile before optimizing.** If allocation shows up in the frame loop, reuse buffers there.

Each of these is a contained change that the existing conformance references verify without re-rendering.
