# speed-editor

**The Blackmagic DaVinci Resolve Speed Editor on the Timelines screen: its keys and wheel run the timeline's actions, its lights
show what the editor does.**

The show's thread for the device (player/crates/laterna-control-speed-editor) passes on what was pressed, held and turned
(`live.speedEditor.input`: presses counted per key, the keys held, the wheel's steps summed, or where it stands in SHTL). The page that
has the Timelines screen with a timeline open and was used last holds it (`speedEditorLights` with `take`, said again every second, with
the lights and how the wheel is to report: `wheel` "absolute" while SHTL is on, else "relative"); only that page acts. It runs the
timeline extension's actions (`timeline.*`, `cut-actions.ts` there) as the keyboard and mouse do: same undo, same selection. Nothing
happens on the Live screen.

- `model/input-changes.ts`: two states of the device → the keys pressed and the wheel's steps (one step: 8° of the wheel, 45 a turn; the show turns its speed reports into degrees, `spin.rs`).
- `model/key-map.ts`: key → actions; held keys → the edit the wheel makes; double presses (`DOUBLE_MS`); the deck (`Deck`).
- `model/wheel-gear.ts`: how fast the wheel turns (`Pace`), how many steps a step makes (`GEAR`), SHTL's speed by the angle (`SHUTTLE`). To be tuned on the device.
- `model/lights.ts`: the keys that light, from the deck and `timeline.facts`.

The help's table is extensions/help/model/speed-editor-map.ts; change both together.

## As in Resolve

- **The Smart Indicator**: the edit nearest the playhead (on the selected clip's track, else on any) is marked in the ruler and on its
  track; CUT, DIS, SMTH CUT, the trims, ROLL and TRANS DUR act there. Orange while In is set (the source goes there), green while an edge
  is trimmed; a clip that slips, slides or moves is outlined orange.
- **Edit keys work while held**: the key goes down, the wheel edits, the key comes up and it is one step to undo.
- **Double press**: a second press within 0.4 s does what is printed under the key (UNDO, RVW, CLR, SLIDE, MOVE, SET). SPLIT pressed
  once waits 0.4 s for a second press before it splits.
- **The wheel**: JOG a frame a step when turned slowly, more when turned fast; SCRL half a second a step, the same; SHTL by the angle from
  where SHTL was chosen: ¼× just off the middle, 1× at 35°, twice as fast every 9° more, 64× near 90°.
- **SNAP snaps to the beat**: under a song the wheel goes beat by beat (SCRL: bar by bar) and stops at the edits on the way; trims,
  rolls, slides and slips go by whole beats, an edge that moves from beat to beat; dissolves by quarter beats. Without a song: frames
  and seconds, and a slow turn holds at each edit for 4 steps.
- **Source mode** shows the source tape over the tracks: the active ME's scenes one after another, 8 s each. The wheel moves the source
  playhead through it; the scene under it is the source, on PVW; In and Out are set in the tape's time. A clip goes from In (else the
  start of its scene) to Out (else the end of that scene).

## Keys

| Key | Source | Timeline | Light |
| --- | --- | --- | --- |
| SOURCE | Source mode: the source tape at the selected clip's scene, else the bank's first; on PVW | (same) | – |
| TIMELINE | Timeline mode: the clip's values again, the timeline on PVW | (same) | – |
| CAM 1–9 | the tape at the bank's scene in that column; again: its next preset | (same, into Source mode) | the source's column |
| Wheel (SHTL/JOG/SCRL) | moves the source playhead along the tape; SNAP: holds at each scene's start | moves the playhead; SNAP: by beats (SCRL: bars) under a song, else holds at edits when slow | the mode on; none while an edit key is held |
| STOP/PLAY | the source playhead runs, or stops; a shuttle stops | plays or stops; a shuttle stops (it goes again from the middle) | – |
| IN / OUT · CLR | In / Out on the tape; twice: that mark cleared | In / Out at the playhead (the next source fills them); twice: cleared | – |
| ESC · UNDO | marks cleared; twice: undo, every further double press one step more | (same) | – |
| SMART INSRT | in at the Smart Indicator; later clips on the track move on | – | – |
| APPND | after the last clip of the track | – | – |
| RIPL O/WR | replaces the clip at the playhead; later clips move by the difference | – | – |
| SRC O/WR | over what is at the playhead (or at In); what was there makes room | – | – |
| PLACE ON TOP | on the ME's first key track, at the playhead | – | – |
| TRIM IN / TRIM OUT (held) | the wheel moves the source's In / Out | the wheel moves the start of the clip after the indicator (it stays in place, the later clips move) / the end of the one before (the later clips follow) | – |
| ROLL (held) · SLIDE (twice, held) | – | the edit at the indicator moves: one clip ends, the next starts there · the selected clip (else at the playhead) slides between its neighbours | – |
| SLIP SRC / SLIP DEST (held) | – | the keyframes inside the clip before / after the indicator move | – |
| TRANS DUR (held) · SET (twice) | – | the dissolve (selected, else at the indicator) longer / shorter: frames, quarter beats with SNAP · its length is the usual one for DIS | – |
| CUT / DIS / TRANS / SMTH CUT | – | the selected dissolve, else the edit at the indicator: a cut / a dissolve / a 2-frame dissolve | CUT or DIS: what that edit is |
| SPLIT · MOVE (twice, held) | – | all clips in two at the playhead; at a cut of one clip: joined again · the selected clip moves from edit to edit, the track closes up and makes room | – |
| RIPL DEL | – | the selected clip (else the one at the playhead) goes, the gap closes | – |
| SNAP | – | snapping to the beat on / off | on |
| FULL VIEW · RVW (twice) | the multiview: the source whole, or its tiles | the multiview: the timeline's preview whole, or its tiles · the last edit played from 2 s before to 2 s after, whole, then back | – |
| CLOSE UP | – | the selected clip fills the view; twice: all of the timeline | – |
| LIVE O/WR | – | Key camera: the selected clip's 3D camera keyed at the playhead (SNAP: on the beat), as K on the keyboard | – |
| SYNC BIN, AUDIO LEVEL, VIDEO ONLY, AUDIO ONLY | – | – | – |

Trims, rolls and slides change only the clip's own track; the songs and other tracks stay. The keys of the table's "(same)" cells work
in both modes because they edit the timeline.

## Trying it without the device

The picture harness (a page with a made-up show) can play the device by pushing its state:

```js
const se = (presses, jog = 0, held = [], shuttle = 0) => PUSH({ live: { ...STATE.live, speedEditor: { input: { device: "Speed Editor", held, presses, jog, shuttle }, page: PAGE, lights: [], wheel: "relative" } } });
```

`PAGE` is the page's name, which it sends with `speedEditorLights` (in `SENT`).
