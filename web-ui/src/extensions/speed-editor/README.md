# speed-editor

**The Blackmagic DaVinci Resolve Speed Editor on the Timelines screen: its keys and wheel run the timeline's actions, its lights
show what the editor does.**

The show's thread for the device (player/crates/laterna-control-speed-editor) passes on what was pressed and turned
(`live.speedEditor.input`: presses counted per key, the wheel's steps summed). The page that has the Timelines screen with a timeline
open and was used last holds it (`speedEditorLights` with `take`, said again every second); only that page acts. It runs the
timeline extension's actions (`timeline.*`, `cut-actions.ts` there) as the keyboard and mouse do: same undo, same selection. Nothing
happens on the Live screen.

- `model/input-changes.ts`: two states of the device → the keys pressed and the wheel's steps (one step: 360 of its units).
- `model/key-map.ts`: key → actions, and the wheel's modes (`Deck`); `WHEEL`: how far the wheel goes, to be tuned on the device.
- `model/lights.ts`: the keys that light, from the deck and `timeline.facts`.

The help screen's table is extensions/help/model/speed-editor-map.ts; change both together.

## Keys

Source mode: the source is a scene with a preset, on PVW of the active ME. Timeline mode: the timeline is on PVW. The edit keys
work on the selected clip, else the clip at the playhead on the active ME's background track.

| Key | Source | Timeline | Light |
| --- | --- | --- | --- |
| SOURCE | Source mode: the selected clip's scene, else the bank's first | (same) | – |
| TIMELINE | Timeline mode: the timeline on PVW again | (same) | – |
| CAM 1–9 | the bank's scene in that column is the source; again: its next preset | (same, into Source mode) | the source's column |
| Wheel (SHTL/JOG/SCRL) | steps through the ME's scenes, bank after bank (6 steps a scene) | moves the playhead: SHTL at a speed (¼× per step from where SHTL was pressed, up to 16×), JOG 0.04 s a step, SCRL 0.5 s a step | the mode on; none while the wheel edits |
| STOP/PLAY | a shuttle stops; else play / stop | (same) | – |
| IN / OUT | pressed while the source plays: In to Out is the clip's length (else 8 s) | In / Out marks at the playhead; the next source fills them | – |
| ESC | marks cleared; the wheel moves the playhead again | (same) | – |
| SMART INSRT | in at the edit nearest the playhead; later clips on the track move on | – | – |
| APPND | after the last clip of the track | – | – |
| RIPL O/WR | replaces the clip at the playhead; later clips move by the difference | – | – |
| SRC O/WR | over what is at the playhead (or at In); what was there makes room | – | – |
| PLACE ON TOP | on the ME's first key track, at the playhead | – | – |
| TRIM IN / TRIM OUT | the wheel moves the clip's start (it stays in place, its keyframes and the later clips move) / end (the later clips follow); again: back to the playhead | (same) | – |
| ROLL | the wheel moves the edit nearest the playhead: one clip ends, the next starts there | (same) | – |
| SLIP SRC | the wheel moves the clip's keyframes inside it | (same) | – |
| SLIP DEST | the wheel moves the clip between its neighbours, which give way (a slide) | (same) | – |
| TRANS DUR | the wheel makes the dissolve (selected, else nearest) longer / shorter: ½ step a wheel step (frames, quarter beats with SNAP) | (same) | – |
| CUT / DIS / TRANS / SMTH CUT | – | the selected dissolve, else the edit nearest the playhead: a cut / a dissolve / a 2-frame dissolve | CUT or DIS: what that edit is |
| SPLIT | – | the selected clip, else all, at the playhead | – |
| RIPL DEL | – | the clip goes, the gap closes | – |
| SNAP | – | snapping on / off | on |
| FULL VIEW | – | all of the timeline in view | – |
| CLOSE UP | – | the selected clip fills the view | – |
| SYNC BIN, AUDIO LEVEL, LIVE O/WR, VIDEO ONLY, AUDIO ONLY | – | – | – |

A run of turns is one step to undo (a pause of 0.8 s ends it). Trims, rolls and slides change only the clip's own track; the songs
and other tracks stay. The keys of the table's "(same)" cells work in both modes because they edit the timeline.

## Trying it without the device

The picture harness (a page with a made-up show) can play the device by pushing its state:

```js
const se = (presses, jog = 0) => PUSH({ live: { ...STATE.live, speedEditor: { input: { device: "Speed Editor", held: [], presses, jog }, page: PAGE, lights: [] } } });
```

`PAGE` is the page's name, which it sends with `speedEditorLights` (in `SENT`).
