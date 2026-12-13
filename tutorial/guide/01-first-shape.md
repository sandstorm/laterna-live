# 01 · First shape

*Chapter 1 Basics · patch `tutorial/show/1-basics/01-first-shape` · ME STAGE* — [all lessons](../README.md)

![A blue circle and a pink square on a near-black background](../img/01-first-shape.png)

## What it shows

How every cables picture is made: a trigger runs down a chain of ops once a frame, and each op does its part.

## The patch

```
MainLoop ─trigger→ ClearColor ─→ Sequence ─trigger 0→ Transform → BasicMaterial → Circle
                                          └trigger 1→ Transform → BasicMaterial → Rectangle
VarSetNumber "size" = 1      VarGetNumber "size" ─→ both Transforms' scale
```

- **MainLoop_v2** fires `trigger` every frame. In the switcher that is 50 times a second.
- **ClearColor** paints the whole frame first. The colour is a very dark blue (0.012, 0.012, 0.024), not pure black:
  on a projector pure black is grey anyway, and a hint of colour looks intended.
- **Sequence** splits one trigger into several, run in order.
- **Transform → BasicMaterial → mesh**: where, in which colour, what. Units: the frame is 2.25 units high (y from
  −1.125 to 1.125); x runs as far as the format is wide (±2 at 16:9, ±3.4 on the 3:1 LED wall).
- **VarSetNumber / VarGetNumber**: a patch variable. The switcher lists every patch variable in its SEL strip, so
  `size` is a control the operator can change live.

## Transforms nest

A Transform moves everything triggered *below* it, including what hangs off its mesh's `trigger` output. Two shapes
side by side therefore each hang off the Sequence. Chain the square below the circle's mesh instead and it moves with
the circle, offset by both transforms. That is useful for a moon around a planet, and a surprise everywhere else.

## Cost

Each Transform, material and mesh is a little CPU work per frame, and each mesh is one **draw call**: nothing for two
shapes, noticeable for hundreds (lesson 13). The circle's triangles are computed once and stay on the GPU; they are
rebuilt only when radius or segments change. So the `size` control scales the **Transform** (a matrix, free) and not
the circle's radius (a new mesh, uploaded again): animate transforms, not mesh parameters.

## Try this

- Select the lesson's SEL button in the switcher and change `size`.
- In the editor: change the circle's `segments` to 6: a hexagon. Set `innerRadius` to 0.8: a ring.
- Link the circle's mesh `trigger` to the second Transform instead of the Sequence. The square jumps: nesting.

## Show notes

- Set colours on BasicMaterial explicitly. Its defaults are random, so each new op gets a different colour.
- Keep a patch's top level readable: one Sequence, one branch per element, comments beside them.
