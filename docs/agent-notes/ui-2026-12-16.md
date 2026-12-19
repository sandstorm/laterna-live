# UI: state of the changes (2026-12-16, night)

Control page, APC Mini MK2, multiview. Sections 1 and 2 are in `main`, section 3 is open. Nothing is pushed.

## 1. Commits c08ff2c, ddb91c5

Visible after `mise run player:build`, a restart of the switcher and a reload of the page.

| Where | What |
|---|---|
| Page, top | setup at the far left, ⋯ at the far right; load and dropped frames only behind ⋯ (a red dot there while frames drop) |
| Page, bottom | vertical faders under the 8 columns, each with its small "fader n"; brightness at the bottom right |
| Faders | a touch alone changes nothing, only a drag; a yellow line shows where the APC's fader is until it has the value |
| Page, beat | two buttons per fader: "beat" (on / off) above, the settings below |
| APC | hold a preset pad 0.6 s to store; red buttons over the faders: beat on / off; Shift + the first two: KEY 1 / 2 AUTO |
| APC, right | CUT, AUTO, free, page forward, page back, TAP, next ME |
| Multiview | PGM is not darkened by the brightness; brightness bar to the right of it |
| Automix | instead of the demo, under ⋯: another scene every 8 / 16 / 32 / 64 beats |
| iPad | the display should stay on after the first touch |

Also done, in the main checkout itself and not committed: `"onTop": false` removed from `tutorial/show/show.json`
(approved), so the multiview is on top there too.

## 2. The commit after them

**Layers instead of pages**
- Eight layers per ME, each ME has its own.
- Free arrangement: gaps, and the same patch on several layers. Default: one after the other, like the pages were.
- setup opens a screen with all eight layers and all patches: drag (the others make room and show the result while
  dragging, as on an iOS home screen), or tap a patch and then a free place; dragging it out removes it. RESET at the bottom
  right, over the patches (asks once more) puts all patches into the layers, group by group, hidden ones too.
- Columns per layer, for each ME on its own: 8, 10, 12 or 16. The APC has the first 8 (blue line). Another number moves no
  patch: with fewer columns the ones further right are not shown, and are back with more. Only RESET arranges anew.
- No scrolling by pages any more. Where the columns do not fit (phone, narrow window) the grid scrolls freely; a swipe
  turns to the next layer where they all fit.

- Names: in setup, a layer's at its left, a patch's in its settings (the strip's ⚙, a panel over the
  faders). Which rows it has a button on (PGM / PVW, KEY n): there too, and at the top of setup for the patch that was
  tapped; a tile says so if it is not just PGM / PVW. Empty: the usual name.
- A patch's picture and name are on its PVW button, the name on the keys too; PGM is plain. A patch without a picture
  (`screenshot.*` in its folder) gets one after the start, rendered in the background; delete the file for a new one. Layers are round tabs, SEL heads
  its column in blue.

**APC and page alike**

| APC row, from the top | |
|---|---|
| 1 | layer 1 to 8 |
| 2 | SEL |
| 3, 4 | KEY 1, KEY 2 |
| 5 | PGM |
| 6 | PVW |
| 7 | presets 1 to 7, randomizer |
| 8 | presets 8 to 14, reset |

- Right, from the top: ME 1, ME 2, free, free, CUT (beside PGM), AUTO (beside PVW), free, TAP. On the page the same: the MEs
  at the top right, CUT beside PGM, AUTO beside PVW.

**Faders**
- Fader 1 is always the audio intensity of the SEL patch (0 to 200 %, normally 100 %): for the values that follow the beat
  or the sound, and for what the patch hears itself. The patch's own values start at fader 2.
- One beat button per fader; it opens the flyout with all settings. On the APC the red button goes on at once: off, beat (lit), audio
  (blinks; the bass, unless set otherwise), off. Beat and audio keep their settings.

- Colours have a fader too: the hue, white at the top end, black at the bottom end. Strength and brightness stay; a colour that is nearly grey or black
  gets enough of both to show. Back from white or black the colour it came from returns. Any other colour: tap the field below.
- All controls of a patch side by side: numbers and colours in the patch's own order (so on the APC's faders), then the others.

**More**
- Dropped frames and load in each ME's top bar, small and grey; the number turns yellow, or red while it stutters.
- The page reloads itself after a reconnect when the switcher has a newer one.
- Multiview: the 8 faders small under the preview, with a yellow mark until the APC's fader has the value; the same mark on
  the brightness bar. Only with an APC connected.

**Beat detection**
- A small neural network ("Beat This!", MIT, about 11 MB in `player/models/`) replaces the old method. It also finds the one
  of the bar.
- Tempo right on 59 song excerpts with a known tempo (half or double counted as right):

| | exactly | with half / double |
|---|---|---|
| old method | 49 % | 52 % |
| network alone, 10 s of sound | 82 % | 91 % |
| network alone, 15 s of sound | 85 % | 93 % |
| as built in (12 s, followed over time) | 90 % | 96 % |

- The limits were raised after that measurement: followed only from a confidence of 0.55, started or changed only from 0.6 (noise
  reaches 0.54; below 0.5 the estimates on songs are wrong as often as right). Not measured alone.
- A change from 130 to 104 BPM in the middle was followed.
- Halving a fast tempo whose every other beat is weaker was tried and dropped: it made more songs wrong than right.

## 3. Open

1. Measure the 59 songs again with the raised limits alone.
2. Look at the multiview with the faders in it (not rendered yet).
3. README, TODO and HANDOFF still describe pages and the old beat detection.
4. Nothing of this was seen in a real browser, on an iPad, with the APC or with the real sound input: no browser runs in the
   agent's environment. Please check the layout first, above all the faders under the columns and the setup screen.

## Choices made without asking

- TAP is the lowest button on the right of the APC, away from AUTO.
- KEY 1 / 2 AUTO are on Shift + red button 1 / 2.
- The network's model files are committed to the repository (about 11 MB).
- The sliders inside the flyouts stay horizontal.
