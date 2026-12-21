# Show visuals with cables.gl

Sixteen short lessons on visuals for talks, conferences and concerts. Each is a cables patch you can run, plus one
page explaining it. You should already know ops, ports and links
([cables beginner docs](https://cables.gl/docs/1_beginner/beginner)).

## Run the lessons

```sh
mise run laterna:build
player/target/release/laterna tutorial/show
```

The show has two MEs with a program of their own: **STAGE** (1920 × 1080) goes to a fullscreen window on the second display
(HDMI), **LED** (768 × 256, an LED wall of three panels) to the third. Where a display is missing, the window opens as a
normal one. Choose the ME at the right of the grid; every lesson can go on both. Wall and stage on other displays:
`"display"` in `tutorial/show/show.json` (0 is the main one).
Open the control page the switcher prints. Tap a lesson's **PVW** to see it, **AUTO** to take it on air, **SEL** for
its controls, **edit** to open it in the cables editor.
Groups 10 to 16 are not lessons: they are the patches of the other shows (LED wall, big screen, lower thirds, shaders).
In the editor every lesson reads top to bottom: what it is about, then one box (an Area) per part, with its ops
on the left and what they do on the right. Drag a box by its title to move it with everything in it.

## The lessons

| Chapter | Lesson | You learn |
|---|---|---|
| 1 Basics | [01 First shape](guide/01-first-shape.md) | main loop, transform → material → mesh, a control |
| | [02 Time](guide/02-time.md) | LFOs and timers, slow vs fast |
| | [03 Texture layers](guide/03-texture-layers.md) | stacking layers with blend modes |
| 2 Slow & fast | [04 Slow background](guide/04-slow-background.md) | a background for a whole talk |
| | [05 Fast hits](guide/05-fast-hits.md) | flashes on the beat, flash safety |
| 3 Audio | [06 Audio level](guide/06-audio-level.md) | loudness and smoothing |
| | [07 Bass and beat](guide/07-bass-and-beat.md) | frequency bands, beat detection |
| | [08 Spectrum shader](guide/08-spectrum-shader.md) | your own shader with controls |
| 4 Rooms & walls | [09 Dark room](guide/09-dark-room.md) | little light, thin lines with glow |
| | [10 LED wall](guide/10-led-wall.md) | low resolution on purpose, panels, brightness |
| 5 Keys | [11 Lower third](guide/11-lower-third.md) | a name bar that animates in and out |
| | [12 Logo bug](guide/12-logo-bug.md) | a corner logo, swappable from the iPad |
| 6 GPU, not CPU | [13 CPU vs GPU](guide/13-cpu-vs-gpu.md) | 2000 dots three ways, and what each costs |
| 7 Logos | [14 Logos](guide/14-logos.md) | the NeosCon and Sandstorm logos: dots, light, dissolve |
| 8 Brand looks | [15 Brand looks](guide/15-brand-looks.md) | neos.io and sandstorm.de backgrounds, 3D looks as 2D shaders |
| 9 After Ducky 3D | [16 After Ducky 3D](guide/16-after-ducky.md) | iris, warp, contours, tunnel, logo halftone, light rays and embers, glass blobs, organic cells; built from ops in 3D: iris, landscape, tunnel, blob, cells, glass cubes, wormhole, logo streaks; audio looks: ripple text, halftone glow, light torus (with a fly-through), light particles, LED dots, glass cables / fluted, light lines, photo logo, sound ring |

## Rules of thumb

1. **The speaker is the light.** Behind a person: dark, slow, low contrast.
2. **Slow means slow.** A background should take 20–60 s to change visibly.
3. **Fast means short.** Hits last 150–500 ms and follow the music.
4. **At most three full-screen flashes a second** (epilepsy risk).
5. **Never black by accident.** Audio visuals need something to show in silence.
6. **Know the surface.** Projectors turn black into grey, LED walls are bright and coarse, cameras see moiré.
7. **Anything the operator changes is a variable** with a clear name: it becomes a control in SEL.
8. **Keys animate themselves** in and out (lesson 11).
9. **Let the GPU do the work.** The CPU computes a few numbers per frame; shaders and instancing draw the many
   things. No Repeat loops for hundreds of items, no text or geometry changed every frame. Check the cost shown on
   each patch button, on the show machine (lesson 13).

## Changing the lessons

The patches are generated from `tools/tutorial-show.ts` (`mise r tutorial:show`). Edit there to keep a change;
changes made in the editor are lost when the lessons are regenerated. `mise r tutorial:stills` renders the pictures.
