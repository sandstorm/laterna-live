# Projection mapping: the idea

Status: an idea, written down on 2026-12-16. Nothing is built or decided. The model is HeavyM, which the owner knows.

## The idea in one sentence

Draw surfaces on the wall with a finger, and the wall is alive at once, because the effects know the surfaces.

Moving four corners until a picture fits is only the geometry. What makes HeavyM feel like magic is that every shape
gets light running along its edges, depth, and the beat without any content being made for it.

## How it would feel

1. **Draw on the wall.** Tap corners on the iPad; the projector shows the point live on the object. Triangle, rectangle,
   circle or free shape, snapping to neighbouring corners. As soon as a shape is closed, light runs along its outline: no
   empty state, no menu.
2. **Put it in a room.** Drag the vanishing point with a finger: the surfaces become shafts, boxes and doors.
3. **Play.** Beat, faders, presets, PVW / PGM and the APC work as for any patch. SURPRISE ME rolls effect, colours,
   distribution and beat; what you like goes on a preset.

```
┌ WALL ─────────────────────────── SURPRISE ME ┐
│    ╱╲      ┌──────┐   ┌──┐                   │
│   ╱ A╲     │  B   │   │A │     + surface     │
│  ╱────╲    └──────┘   └──┘                   │
│                 ◎ vanishing point            │
├──────────────────────────────────────────────┤
│ Outline │ Fill │ Room │ Patch                │
│ across · in each · in turn      groups A  B  │
└──────────────────────────────────────────────┘
```

## Effects

**Outline:** running light, neon, draw and erase.
**Fill:** stripes, pulse, tixy, noise, from the middle outwards.

**Room**, all towards the vanishing point:

| Effect | What one sees |
|---|---|
| Tunnel | each surface is a shaft that runs to the vanishing point |
| Box | surfaces come out of the wall or sink into it, on the beat |
| Light | a lamp moves through the room; edges shine and cast shadows |
| Doors | surfaces swing open, another patch runs behind them |
| Wave | a pulse runs from the centre through all surfaces |

These are perspective illusions on flat shapes. They need no 3D model and no scan. The vanishing point can move on the
beat too.

**Any existing patch** can be put on the surfaces in three ways:

- **across:** the surfaces are windows onto one large picture;
- **in each:** every surface shows the whole picture, mirrored or delayed if wanted;
- **in turn:** it jumps from surface to surface on the beat.

**Groups:** bass on group A, highs on group B. **AUTO** can move over the wall surface by surface instead of fading.

### What HeavyM has

From search excerpts of its help pages (the pages themselves could not be opened, so check against the program):

- [Group effects](https://help.heavym.net/hc/en-us/articles/360016247559-Group-effects-glossary): outline, filling and
  transformation; among the latter "Structure" with Radial Glow, Wire Frame, Round Trip.
- [Center](https://help.heavym.net/hc/en-us/articles/4404439496850-Using-the-Center-to-control-the-perspective-of-effects):
  the movable vanishing point of many effects.
- [3D textures and a light source](https://help.heavym.net/hc/en-us/articles/27332334294674-Applying-3D-textures-on-shapes):
  the shapes stay 2D but react to light.
- [Transitions with depth](https://www.heavym.net/heavym-1-7-new-features/): "Blinds" and "Falls".

## How it would fit into the switcher

**Mapping belongs to the ME, not to the output.** Warping the finished picture at the output would be the smaller change
(each output gets its picture at one place, `present_outputs` / `present_window` in `player/src/live/bus.rs`), but then
no effect could know the surfaces.

- **Surfaces** are saved in the show, per ME: corners, group, order, and the ME's vanishing point. Changing scenes does not
  touch them. The format should leave room for curved surfaces (a grid instead of four corners) and several projectors.
- **The surface map** is what every effect reads: for each pixel which surface it is on, where in it, and how far from the
  edge; plus the list of surfaces and the vanishing point.
- **Mapping effects are ordinary sources** that read this map. So PVW / PGM, SEL faders, presets, APC, beat, audio and
  automix apply without extra work.
- **Sharpness:** the ME has the projector's resolution, and the effects compute in projector pixels, so outlines stay sharp.
  Existing patches are warped onto the surfaces and get slightly softer.
- **For now one projector is one ME.**

Already there: beat and audio, randomizer, presets, faders, APC, PVW / PGM, transitions, automix, HDMI output.

## What is missing

| Part | Size |
|---|---|
| Surfaces in the show, and the surface map for shaders | medium |
| Editor for the iPad: draw, snap, group, vanishing point, fine steps, test grid on the wall | the largest part |
| Effects: the five for the room, outline, fill | small each; looking good is the work |
| Putting patches on surfaces: across, in each, in turn | medium |
| Curved surfaces | small to medium, after the above |
| Several projectors with soft edges | medium to large: an ME has only one HDMI window today |

## Suggested order

0. **Try the look first:** a test page in the browser with a few surfaces, the vanishing point, tunnel, box, light and wave
   to a simulated beat. No projector needed, nothing changes in the switcher. The largest risk is not the technique but
   whether it looks and feels good. The shaders could largely be reused.
1. Surfaces, surface map, editor, and the first effects on the real wall.
2. Existing patches on surfaces, groups, SURPRISE ME.
3. AUTO over the surfaces, a photo behind the editor, curved surfaces.
4. Optional: the scan, several projectors.

## Later: let the projector scan the wall

The question a scan has to answer is which projector pixel hits which spot, not what the wall looks like in 3D.

**Structured light** answers it directly: phone on a tripod, record a video, the projector shows stripe patterns for
about 10 seconds, upload the video on the control page. No app needed. It would give:

- a photo of the wall as the projector sees it, exactly under the editor: tap a window's corner, and it fits on the wall;
- suggestions for surfaces (windows, doors, boxes) to tap; the least certain part;
- rough depth, to tell front from back.

Limits: it has to be dark, the phone must not move, and glass, mirrors and black surfaces stay holes to draw by hand. It
can be developed with a simulated projector and camera; whether it is stable in a real room needs a real test.

| Other method | Gives | For us |
|---|---|---|
| iOS depth (LiDAR) | rough depth, only Pro devices, about 5 m | leave out: edges too coarse, needs an app of its own |
| Photogrammetry | an exact 3D model from many photos | for façades; the projector must still be aligned to the model |
| Gaussian splatting | a photorealistic view, no clean surfaces | poor for aligning, strong as content |

**Splats as an effect:** the façade's own image lies on it, falls apart into particles on the drop and comes back together.
It needs a splat renderer and a projector aligned to the 3D model, so only for a concrete façade project.

## Open questions

- What is it for: a wall, a façade, objects, a stage? One projector or several?
- How many surfaces need a patch of their own at the same time? An ME plays the scene plus its keys today; ten different
  patches on ten surfaces would be a larger change, and a GPU cost.
- Is the editor a page of its own, or a part of setup?
- Are the surfaces the same for the whole show, or are there several sets to switch between?
