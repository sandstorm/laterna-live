# 13 · Many things: CPU vs GPU

*Chapter 6 GPU, not CPU · patches `tutorial/show/6-gpu/13a-many-cpu`, `13b-many-instanced`, `13c-many-shader` · ME
STAGE* — [all lessons](../README.md)

| 13a Repeat (CPU) | 13b Instancing | 13c Shader |
|---|---|---|
| ![2000 warm dots on black](../img/13a-many-cpu.png) | ![The same 2000 dots](../img/13b-many-instanced.png) | ![A similar field of dots, some dimmer (twinkling)](../img/13c-many-shader.png) |

## What it shows

A field of 2000 dots, slowly turning, made three ways. 13a and 13b give exactly the same picture; 13c the same idea
computed per pixel. Put all three on PVW one after the other and compare the cost on their buttons, then raise
`count` (SEL) to 20 000 in each.

## 13a · Repeat: the CPU way

```
Transform (turning) → BasicMaterial → Repeat_v2 (count times)
  └ Next → Transform (posX = array[3·index], posY = array[3·index + 1]) → Circle
```

Repeat_v2 fires its `Next` `count` times a frame with a new `index`. Everything below it runs each time: two
ArrayGetNumber, two math ops, a Transform (a matrix on the CPU) and a Circle (one **draw call**: the CPU tells the GPU
"draw these 13 triangles"). For 2000 dots that is about 12 000 op evaluations and 2000 draw calls, every frame. The
GPU draws each little circle in no time and then waits for the next call. The cost grows with the count, on the CPU.

Repeat is the right tool for a handful of things (five lines in lesson 09). It is the wrong one for a field, a
particle cloud or a grid.

## 13b · Instancing: one draw call

```
Transform (turning) → BasicMaterial → Circle (Draw off) ─trigger, geometry→ MeshInstancer_v4 ← positions array
```

The circle with **Draw** off only provides its geometry. MeshInstancer_v4 uploads the positions array to the GPU once
and draws the geometry at every position in **one draw call**. The CPU work is the same for 20 dots as for 20 000;
the GPU does the rest in parallel.

Two conditions keep it cheap:

- **The array is computed once.** RandomNumbersArray runs again only when `count` changes. An array op that changes
  every frame (say, positions moved by a timer through ArrayMath) loops over all values on the CPU and uploads them
  again: the CPU cost is back, though still far smaller than 13a's.
- **Motion that is the same for all goes above.** The turning Transform above the instancer moves the whole field for
  free. Motion that differs per dot belongs in a shader: a shader effect on the instancer's material, or 13c.

## 13c · A shader: per pixel

```
CustomShader_v2 (uniforms count, twinkle, dotColor, time, aspect) → FullscreenRectangle
```

No dots exist at all. One rectangle covers the frame, and the fragment shader asks for every pixel: *which grid cell
am I in, where is that cell's dot (a hash of the cell number), am I closer to it than its radius?*

```glsl
float perUnit = sqrt(count / (4.4 * 2.4));
vec2 cell = floor(p * perUnit);
vec2 centre = (cell + 0.2 + 0.6 * vec2(hash(cell), hash(cell + 17.0))) / perUnit;
float on = 1.0 - smoothstep(0.012 - aa, 0.012 + aa, length(p - centre));
```

- The cost depends on the **pixels**, not on the number of dots: 100 or 100 000 dots cost the same. The CPU only sets
  five uniforms.
- **Per-dot animation is free.** Each dot twinkles at its own phase (`twinkle`, SEL), one more line of code. In 13a
  that would be more ops per dot on the CPU; in 13b a per-frame array.
- The price: the dots come from a formula (a hash per cell), not from a list. Shaders compute; they don't look things
  up in long lists. A grid with jittered points looks random but is more even than true random (compare 13a).

## Which one when

| | Good for | Cost grows with |
|---|---|---|
| Repeat | up to ~50 things, each different (texts, different meshes) | count, on the CPU |
| Instancing | hundreds to 100 000 copies of one mesh, positions from data | count, cheaply, on the GPU |
| Shader | fields, patterns, particles that follow a rule; anything per pixel | pixels, on the GPU |

## Reading the cost

Each patch button shows the patch's cost per frame: CPU ms (and GPU ms where the machine measures it), as a bar
against the frame (20 ms at 50 frames a second) that turns yellow and red. Put the three patches on PVW in turn and
watch 13a's CPU time grow with `count` while 13b's and 13c's stay flat. 13c costs GPU time instead, which grows
with the output size: try it on the LED ME (768 × 256) and on STAGE (1920 × 1080).

Measure on the show machine, not on a laptop: a laptop's GPU, a desktop GPU and software rendering (a VM, a remote
session) can differ by a factor of a hundred.

## Try this

- `count` 20 000 on 13a: its CPU time grows tenfold (and drops frames on most machines). On 13b and 13c it barely moves.
- In 13c, set `twinkle` to 1, then change the `sin(time * 3.0 …)` to `sin(time * 0.5 …)`: a slow shimmer for a
  dark room (lesson 09).
- In 13b, replace the Circle by a Rectangle (Render Mesh off): squares, still one draw call.
