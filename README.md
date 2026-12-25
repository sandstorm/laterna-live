# Laterna Live

> [!WARNING]
> **Alpha.** Built with a lot of AI help. Use at your own risk.

A native live video and shader tool. It plays [cables.gl](https://cables.gl) patches, ISF and
Shadertoy shaders without a browser, for live shows: a video switcher
(like a Blackmagic ATEM) controlled from an iPad, with LED wall, HDMI, DeckLink and Syphon outputs.

**New here? Start with the tutorial: [tutorial/README.md](tutorial/README.md).** Fourteen lessons on show visuals
(audio, LED walls, lower thirds, logos), each a patch you can run in the switcher.

## Quick start

Needs [mise](https://mise.jdx.dev) (it installs Node 22 and Rust).

```sh
mise run deps                 # pinned dependencies (cables, ANGLE on macOS)
mise run laterna:build         # builds player/target/release/laterna (and laterna-render)
player/target/release/laterna tutorial/show
```

The switcher prints the address of its control page, e.g. `http://<machine>.local:8600/?pin=1234`. Open it on a
laptop or iPad.

## How it fits together

```mermaid
flowchart LR
    subgraph Show["Show (a folder: show.json, scenes, state.json)"]
        S1["Scene<br/>(a column in the grid)"]
        S2["Scene"]
    end
    S1 -- rendered by --> Src1["Source<br/>(cables patch, ISF, Shadertoy)"]
    S2 -- rendered by --> Src2["Source"]

    subgraph ME["ME (mix effect)"]
        PGM["PGM / PVW<br/>background scene<br/>CUT · AUTO · FTB"]
        K["DSKs 1…n<br/>key scenes on top"]
    end
    Src1 --> PGM
    Src2 --> K

    ME -- feed: program --> O1["Output: window, full screen<br/>(LED wall)"]
    ME -- feed: clean --> O2["Output: Syphon"]
    ME -- feed: dsk1 --> O3["Output: DeckLink<br/>fill + key"]

    Page["Control page · APC · editor"] -- Command --> ME
    ME -- Snapshot --> Page
```

- **Scene**: one column in the grid; what you cue to PVW and take to PGM. Its role is **background** (fills the
  frame) or **key** (lies over it).
- **Source**: what renders a scene: one cables patch, ISF or Shadertoy file, on its own thread. Two MEs showing the
  same scene share its source.
- **ME**: a mix effect as on a vision mixer: a background on PGM, DSKs (downstream keys) over it, transitions (CUT, AUTO, the T-bar), brightness.
- **Feed**: a version of an ME's picture: `program` (all of it), `clean` (no DSKs), `dsk1`… (one DSK alone, on
  transparent), `dsks` (all DSKs).
- **Output**: where a picture leaves the machine: a window (full screen on a display, or windowed), a DeckLink card, a Syphon
  server. A **route** in show.json says what an output shows: a feed of an ME, or the **multiview** (every ME's program and
  preview in one picture). Everything can go to any number of outputs.
- **Command / Snapshot**: everything that operates the show (page, APC, editor, keys) sends commands and reads
  snapshots of its state.

## Running a show

A show is a folder: one subfolder per patch (`patch.json` plus its assets), grouped in folders, and a `show.json`.

| Show | What it is |
|---|---|
| `tutorial/show` | the tutorial's lessons |
| `shows/showcase` | finished looks: backgrounds, audio looks, LED wall scenes, logos, lower thirds, ISF and Shadertoy ([README](shows/showcase/README.md)) |

```sh
laterna shows/showcase             # all MEs and outputs from show.json
laterna shows/x                     # a folder without show.json: one ME, a window
laterna shows/showcase --automix 8  # runs itself (automix: a take every 8 beats; 2-16: random; --automix-take cut|auto|random)
laterna --help                      # all flags (put the show folder first)
```

### The control page

- **On an iPad:** Safari, Share, *Add to Home Screen*. It then opens without Safari's bars, with the PIN.
  The address as a QR code: **Setup › Show**, *Pair a tablet*. On the Mac itself: **Open UI** (⌘O) in the program's menu.
- **The top bar:** Laterna's sign (the menu), the screens **Live**, **Timelines** and **Setup** (with **Scenes**, **Routing** and **Show** under it), the **ME** button (every ME's program and preview, how
  it plays), sound and tempo. A small chevron on a button means: a tap opens its settings, and changes nothing yet.
- **What is wrong now** (a failed output, a crashed patch, no sound) shows red at the right of the top bar; a tap shows all of it and what helps.
- **A crash** of the program (not of a patch) starts it again at once, with the same show and what was on air (a change of the last few seconds may be lost); the page says *Restarted after a crash at 21:14.*, the log which thread crashed and its stack. A program that crashes a fourth time within a minute stays ended.
- **Colours:** red is on air, green comes with the next take (a key on air with a dashed line goes with it), blue is the
  selected column. What is switched on or chosen is grey with a light edge.
- **PVW / PGM / CUT / AUTO** work as on an ATEM. CUT and AUTO act when pressed, not when let go. One column per patch, in eight banks of 8 to 16 columns: swipe, or ▶ ◀. The controller turns along.
- **The menu** (Laterna's sign) holds what is not needed all the time: outputs, editor, the AUTO and key times, windows, the log.
- **FTB** is only key **B** in the switcher's windows; while faded, the page has a button to fade up.
- **DSK rows** put a patch over the program, keyed by its alpha. Patches whose role is key show up there; a new patch is a
  background (state.json `"scenes"`, below).
- **SEL** shows a patch's controls: its variables and shader uniforms, with 14 presets.
- **Colour picker** (a tap on a colour in SEL): hue and strength on a disc, brightness, the hex value. **colours together** there connects a scene's colours (similar, one hue, opposite, split, triad); turning one, by hand, beat or sound, turns
  all, each as strong and bright as it was. For scenes that call their colours `colA` (main), `colB`, `colC` (accent), `colBg` (background).
- **KEEP COLOURS** (over CUT, per ME): every background shows in the colours of the one on air when it was switched on (if that
  has none, the button says "waits for colours": of the next one that has); what moves the colours goes along. A colour changed meanwhile changes the kept ones; the scenes'
  own colours and presets stay, and come back when it is switched off. Keys have their own colours always.
- **Setup mode:** Routing and Show are locked for the show, on every device, until the switch at the top right is on **Unlock**; as long as
  it is, it shows on every screen. The bar under these screens is the same on each: test image, what waits for **Apply**, undo. Test images need it too. Scenes, and trying a failed output again, are never locked. A show
  starts locked.
- **Setup › Scenes** shows every bank of the ME at once: drag patches into place, name banks, show or hide buttons. The selected patch's restart on take, frame rate and resolution
  show under the grid; its **⚙** changes them.
- **Setup › Show** has what holds for the whole show: its frame rate; folders with new scenes (added while it plays: what is on air
  goes on); where its files are; **another show** (asks first: the switcher starts again with it, every output is black for some
  seconds; if it does not start, this one comes back); and the QR code for a tablet.
- **Timelines** plays scenes at set times, as a video editor: a track per ME and DSK, clips that are added with **+** or a double click, moved, trimmed, split and
  undone (⌘Z). A timeline is a scene itself: cue it and take it as any other. On air it is locked until its lock is held; while locked, Stop and a jump (ruler, Home) ask first.
  Started again, the show has each timeline where it was (at most 5 seconds before, after a crash); it waits for Play.
  **fade out** beside Play lets the music go in 4 seconds, then the timeline stands; Play on another timeline with songs does the same to this one, and asks first when this one is on air.
  Sound files come in with **+** on the songs' track or dragged from the computer: onto the songs' track (a song there), or anywhere else on the
  screen (a song at the playhead). The bar over the tracks is dragged to give them more room.
- **Songs** have the track on top. Bring sound files in with **+** (WAV, AIFF, MP3, FLAC, M4A, OGG; they go into the timeline's
  folder): several one after the other, each from anywhere in its file. Music starts at Play, follows
  the timeline's position and stops only at Stop, never with a cut; it plays once on however many MEs the timeline is. The clips
  follow the song's beat and levels, the same every time and wherever you scrub to. A selected song shows its tempo and first
  beat, to be corrected (÷2, ×2, 10 ms earlier or later, "at the playhead"), and which outputs its channels are heard on.
- **Linked folders**, under **+** on the songs' track: folders of music anywhere on this computer, nothing is
  copied. Type a folder (`~/Music/set`), then search in it and tap a file. A song names its file `set/late/a.mp3`: on another computer link a
  folder of the same name. Up to 5000 files of a folder are listed; only the chosen ones are read.
- **Setup › Show › Sound of the songs** names the outputs ("PA L", "PA R", "Click"): each a channel of a sound device with a level, and one
  delay for all, for a wall that shows the picture late. A stereo file goes to the first two, one with n channels to the first n. All
  outputs have to be on **one device** for now. A device that is gone or has too few channels is a warning at the top right; the
  picture goes on.
- A show started again has its last program, preview and SEL patch (program is **on air at once**; keys and FTB are off).
  `--fresh` starts black.
- **The menu** also shows each ME's last minute as two sparklines: **dropped frames** (smooth: none in the last 10 seconds; and why the
  last one was) and **load** (how much of a frame's time is used; at 100 % frames drop).
- **Music:** ▶ in the top bar plays the show's playlist, whatever the MEs show; a tap on the song opens the player. While music plays
  (red) a tap on a song makes it the **next** one (green); **next** changes to it in 2 seconds, else it follows when the song ends, and after the last
  song comes the first (**after song**: stop, if you prefer). Drag a song by ≡ to move it. **＋ song**: from linked folders, or uploaded, also by
  dropping files on the player (they go into the show's folder `music/`). **match songs** plays all of them equally loud (EBU R128, -14 LUFS, never
  so loud that peaks clip). Scenes follow the song's beat and levels. One music at a time: Play on a timeline with songs fades the player out, and the
  other way round; only a timeline that is on air with its songs is not stopped: the player says so and does not start. After a restart
  it stands where it was.
- **Beat and sound:** a tap on the tempo at the top chooses the sound input and its channels (one for the whole show; patches
  that listen themselves get it too), its level (dB, for every scene that hears the sound itself; **auto** evens it out, the meter **heard** shows what they get), attack and release. The tempo follows the sound (**auto**), or **TAP** sets it (four taps; the number turns red when the input is silent);
  **1 = now** sets the one, ÷2 / ×2 correct it. The multiview shows tempo, beat and levels under its pictures. macOS asks
  once whether the terminal may use the microphone.
- **A value or colour can move by itself:** **♩** at a slider or colour opens the choice: *fixed*, *beat* (sine, triangle,
  on / off, ramps, hit, a random value, curve or colour each time, over 1/4 to 16 beats) or *audio* (bass, mid, high, all:
  with the level, or a step at each hit). Random and hits change *hard* or *soft*. The preset slots 1 to 14 keep it.
- **edit** opens the patch in the cables editor. Saving reloads it.
- **Outputs** (in the menu) routes each ME's feeds to outputs. Each output has a brightness slider (a trim).
- **AUTOMIX** (over CUT, or key D) opens its settings: off or the gap, and how it takes. It lets the active ME run itself: another random background (not a key, not one whose settings (⚙) say "automix: leaves it out") of those visible on
  it, taken on the beat after a gap of 1, 2 or a multiple of 4 beats (always the same, or drawn anew for each take
  from a range), with a CUT, an AUTO that starts on the beat, or either (picked for each take); and at once when the
  bass comes back after a break. Without a tempo it counts at 120 BPM. You can cue and take as usual meanwhile.
- **bright** (the fader at the bottom right) dims everything the active ME sends out, e.g. the LED wall during a talk. The multiview stays
  undimmed and shows the value as a bar to the right of the program. It is
  kept across restarts.

Each SEL button shows what its patch costs per frame while it runs (ms, the larger of CPU and GPU; in the strip under the grid both).

What the page arranges and sets (columns, buttons, banks, values, presets, brightness, what was on air) is kept in
`<show>/state.json`, written two seconds after the last change (at most every ten). The shows in this repository track theirs: their
starting state. A `layout.json` (the file's name before) is not read; the log says so and the show starts empty.

### APC Mini MK2

Plug it in; the switcher finds it (and finds it again after a replug). It follows the active ME.

- **Shift, held down:** the pads are the bank's columns 9 to 16, and the faders with the buttons over them the SEL patch's
  sliders 9 to 16. Let go: 1 to 8 again.
- **Pads**, one column per patch, top to bottom:
  - the bank;
  - SEL (blue; switching a patch selects it too);
  - DSK 1 and DSK 2 (arm or disarm; green: comes with the next take, red: on air, blinking red: goes with the next take);
  - PGM;
  - PVW;
  - the two lowest rows: the SEL patch's presets 1 to 7 and 8 to 14 (hold a pad to store, or Shift + pad); at their right end the
    randomizer and, below it, reset.
- **Right buttons**, top to bottom: ME 1, ME 2, DSK 1 AUTO and DSK 2 AUTO (beside their rows; lit on air), (free), tap tempo (lit on
  the beat), CUT, AUTO; under them Shift. The page's column has the same order.
- **Buttons over the faders** : one press after the other: that fader's value follows the beat (lit), the sound (blinks; the bass, unless
  chosen otherwise on the page), or is fixed (dark).
- **Faders 1 to 8** move the SEL patch's sliders. The rightmost fader is the transition bar (T-bar: preview mixes in as far as it is moved, at its other end the take; it then rests there), with Shift the ME's brightness. The page's fader right of the desk does the same, switched by T-BAR / BRIGHT over it.
- **Pickup:** a fader takes over only once it reaches the current value. On the control page the SEL
  patch's values are vertical faders in the same order, each with its number (blue: the APC has the value) and, until
  then, a yellow line where the APC's fader is.

### Writing patches for it

- **A key** uses MainLoop with **Transparent** on. To animate itself out, it sets the variable `outSeconds` and
  reads `onAir`: the switcher sets `onAir` to 0 and waits that long. See tutorial lesson 11.
- **Controls:** every number, bool or string variable, and every unlinked shader uniform, shows up in SEL. In
  uniforms, a comment sets the range: `uniform float speed; // range 0 4`. Others are `// color` and `// hidden`.
  `posX` + `posY` become an XY pad. For a variable, rename its VarSet op to set the range (`speed  range 0 4`,
  or `hidden`); three number variables `tint R`, `tint G`, `tint B` become one colour picker.
- **Images:** an unlinked Texture File port becomes an image picker with upload.
- **Shaders** work as sources too: ISF (`*.fs`) or Shadertoy (`image.glsl`, single pass).

### show.json

```json
{"frameRate": 50,
 "groups": [{"name": "Wall", "folder": "led"}, {"name": "Lower thirds", "folder": "video", "autoRestart": true}],
 "mes": [
   {"name": "LED",   "width": 768,  "height": 256},
   {"name": "STAGE", "width": 1920, "height": 1080, "dsks": 2}],
 "outputs": [
   {"window": {"id": 1, "fullScreen": false, "keepAfloat": true}, "multiview": true, "name": "Desk"},
   {"window": {"id": 2, "display": 1, "fullScreen": true}, "me": "LED", "feed": "program"},
   {"decklink": "0:1080p50:fill",    "me": "STAGE", "feed": "clean", "name": "Beamer"},
   {"decklink": "1:1080p50:fillkey", "me": "STAGE", "feed": "dsks", "ftb": false},
   {"decklink": "2:1080p50:fill", "multiview": true}]}
```

The feeds are `program`, `clean` (without DSKs), `dsks` and `dsk1`, `dsk2`, …. An output is `decklink` (device,
mode, `fill` | `key` | `fillkey`), `syphon` or `window`. `"trim": 0.8` dims one output (after the ME's
brightness); `"name"` is what you call it (at most 60 characters). `"multiview": true` instead of `me` and `feed` shows the
multiview; an output whose size is another gets the picture scaled, with black bars.
A window has an `id` of its own, a `display` (counted from 0; without one the main display), `fullScreen` (one per display) and
`keepAfloat` (above all other windows, while it is not full screen). A show that says nothing of the multiview has it in a
window that is kept afloat; `"multiview": false` for the show: none. Files from before (an ME's `"window"`, a `"multiview"` and `"alwaysOnTop"` of the show) are read as well, and written
in this shape with the next change. Use `laterna devices` to find devices.

### state.json

What the page changes, kept by the switcher (one file per show, `"version": 4`; a file of another version is kept
aside as `state.json.broken` and the show starts empty):

```json
{"version": 4,
 "arrangement": {"order": ["led/01-waves"], "buttons": {"*": {"pvw": {"led/02-x": false}}}, "banks": {"LED": {"cols": 8}}},
 "scenes": {"lt/03-name": {"role": "key", "name": "Name", "autoRestart": true, "frameRateCap": {"fps": 10, "blend": true}, "renderScale": {"div": 2, "dither": false}}},
 "controls": {"led/01-waves": {"values": {"speed": 0.5}, "animations": {}, "lastAnimations": {}, "presets": {"1": {"values": {"speed": 1}}}}},
 "onAir": {"LED": {"program": "led/01-waves", "preview": null, "brightness": 1}},
 "selected": "led/01-waves", "beat": null, "timelinePositions": {"led/evening": 61.5}}
```

`arrangement` is the grid (columns' order, buttons shown or hidden per ME or `"*"`, banks), `scenes` how each scene is
set up, `controls` its values, what moves them and its presets, `onAir` each ME as it was left, `timelinePositions` where each timeline was, in seconds. Most of it is set on
the page; one field is set by hand for now: a scene's **role**. A scene not in `"scenes"` is a background (PVW / PGM
rows); a key shows on the DSK rows and restarts on take (unless the scene's or its group's `autoRestart` says
otherwise). The page message `{"look": {"scene": "<group>/<scene>", "look": {"role": "key"}}}` sets a scene's look while
the show runs.

A **surface** (Setup › Routing, the middle column) is for one picture over several displays or projectors, spread in a room: one feed of an ME goes in,
several outputs come out, each showing a section of the ME's picture. **+ Surface** adds one on the first ME's program; its **route** and then a feed
gives it another input, and all its outputs go along. An output's **route** and then a surface puts the output on it; an output on a feed alone shows
the whole picture. **arrange** opens the sections in a dialog: moved, pulled and turned by any angle while the real displays follow. The output is
chosen in the list on the right; the picture only moves that one. **side by side** places them next to each other on the picture. The ME's size is
set at the ME (**settings**), never by a surface; another size waits for **Apply**, with the sections made for it. **Test images** says on every
output which one it is, **test grid** puts a numbered grid over the picture on the surface's outputs. **remove** puts a surface's outputs back on its
feed, whole. In show.json: `"surfaces": [{"id": 1, "name": "Wall", "me": "STAGE", "feed": "program"}]`, and an output on one has `"surface": 1,
"section": {"x": 960, "y": 540, "width": 1920, "height": 1080, "angle": 12.5}` (its centre in the ME's pixels, degrees clockwise). A section from an
older show.json gets a surface per ME and feed.

**Setup › Routing** changes all of this: what each output shows, on or off, windows added (**+ Window**) and removed, each with its
display, **Full screen** or **Windowed**, and **Keep afloat**. A change is live at once and saved; **undo** takes it back; one that takes
something off air asks first. The grip at a card's left puts the outputs in another order. What the show has to **start again** for waits: the show's frame rate (Setup › Show; DeckLink outputs
follow it where the card has that mode, an ME with a frame rate of its own does not), a DeckLink output added, removed, switched or
in another mode or moved to another ME or the multiview (also by its surface), the display of a full screen window, and the MEs: an ME's **settings** (name, size, keys, frame rate), **+ ME**, **remove ME**.
While something waits, all that is changed after it waits with it (a brightness or a section that is dragged does not).
**Apply** asks, closes everything in order and starts the show anew, once for all that waits (black for some seconds; if it does not start, all
is as before); **Discard** forgets it. If only one ME's settings wait, only that ME starts again: its outputs, program and preview come back
(keys off), the others go on. **IDENTIFY** (hold) flashes a test image on one output,
**TEST IMAGE: ALL OUTPUTS** puts it on all, without flashing: its name, connection, ME and feed, size and frame rate over colour bars, with a line and a
counter that run in step on every output. An output that does not open
(a card another program uses) is shown as down and tried again; the show runs without it. The log of the last runs is in
`~/Library/Logs/laterna` (Linux: `~/.local/state/laterna`).

The picture is on a DeckLink cable about 3 frames after its scene was rendered (60 ms at 50 fps, plus what the screen or mixer behind it takes).
`--decklink-frames 2` makes that one less, at the price that a frame that renders slowly is seen; `4` and more forgive more.

**DeckLink setup…** on the same screen goes through the card step by step: every connector shows a test picture with its
name, you say what each monitor shows, then choose the format and fill or fill + key. At the end the new outputs go on air
and into show.json. While it runs the show's DeckLink outputs are off; after a cancel, or when no page shows the wizard for
three minutes, they come back as they were. `/setup?simulate` tries it with a made-up card.

**HDMI on a Mac:** when a window with an ME's picture fills a second display, that display is switched to 1920 × 1080 (no scaling)
at the show's frame rate, and back when the window closes (for the multiview it keeps its mode). `"keepDisplayMode": true` in show.json turns this off. The log
says which mode the display has; the control page warns if it does not fit the show. The main display and a laptop's own
are never switched. The Mac does not sleep while the switcher runs.

### Measuring a show

`laterna measure <dir>` (or `mise r laterna:measure --show <dir>`) puts every patch on air for a few seconds and prints a table, the worst first:
dropped frames, headroom, and whether a patch computes or waits. It also goes to `out/measure/`. `--only 16i2,16c`
measures some of them. The patches really go out on the show's outputs: not during a show.

## Other commands

```sh
laterna devices [decklink|syphon|audio]                               # what is connected
mise run render:prores -- --patch p.json --out clip.mov --seconds 10   # ProRes 4444 with alpha, for HyperDeck
mise run editor:setup                                                  # once, for the edit links
mise run audio:strength -- --sound club.wav --sound-start 60 [--write]  # how strongly each scene reacts to sound; the gain that evens them out
```

Scenes react to the same sound very differently. `audio:strength` renders every scene that hears sound with a sound file
at several levels and without, and suggests a gain per scene; `--write` keeps it in state.json (`"audioGain"` in the
scene's look), which the switcher applies before the scene's "audio" fader. Quit the show before writing.

## How close to cables is it?

A conformance suite renders each test patch in cables (headless Chrome) and in this player, then compares the
frames. The latest run (13 December 2026): 339 match, 28 close, 28 differ. Most of those that differ are large
community patches. About 650 op types are ported.

```sh
mise run conformance          # → out/report/index.html
```

## Development

- `player/`: Rust, a Cargo workspace of crates named `laterna-<group>-<what>` in `player/crates/`, each with a README:
  `algo-*` (pure algorithms: audio levels, beat, Web Audio spectrum; frame time, cables keyframes), `base-gl` (GLES3 through
  EGL) and `base-media` (images, audio input, video), `laterna-source` (the `Source` trait) with one crate per kind
  (`source-cables`: cables rebuilt in Rust, engine, ops, shaders; `source-isf`; `source-shadertoy`), `laterna-core`
  (the show as data: config, scenes, state, routes; the `Command`s and `Snapshot` it is operated by; the ports for
  sources, outputs, storage and windows), `laterna-switcher` (the engine that plays it: the show clock, a thread per
  source, per ME and for the multiview, the mixer, the outputs and their routing), `store-folder`
  (show.json, the scenes in the folder, `state.json`), the outputs `io-decklink` and `io-syphon`, and what operates the
  switcher: `control-web` (the control page), `control-apc` (the APC Mini MK2), `control-editor` (the
  cables editor's backend). The `laterna` binary wires the source crates,
  outputs and controllers to laterna-switcher and runs the windows; `dev/laterna-render` is the development binary
  that renders frames for conformance, thumbnails and stills (source crates only).
- `conformance/`: the test harness, TypeScript on Node 22, no npm packages.
- `tutorial/`: the tutorial. `tools/`: generators for the shows and assets.

How to port an op, and the semantics that matter: [CLAUDE.md](CLAUDE.md). Decisions and history:
[docs/agent-notes/handoff-2026-12.md](docs/agent-notes/handoff-2026-12.md). Next steps: [TODO.md](TODO.md). Frame protocol and CLI: [docs/protocol.md](docs/protocol.md).
