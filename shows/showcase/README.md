# Showcase

What Laterna Live can do, in one show: finished looks to use, change or take apart. To learn how such patches are made,
start with the [tutorial](../../tutorial/README.md).

```sh
player/target/release/laterna shows/showcase
```

Two MEs: **STAGE** (1920 × 1080, two DSKs) and **LED** (768 × 256, a wall of three panels). Their windows and outputs are in
`show.json`; change them on the Setup page.

| Group | What is in it | Made by |
|---|---|---|
| `static` | one colour over the whole picture, black at first; automix leaves it out | by hand |
| `brand` | backgrounds in the look of neos.io and sandstorm.de: [guide](guide/brand.md) | `tools/tutorial-show.ts` |
| `looks` | after Ducky 3D: shaders, 3D from ops, audio looks: [guide](guide/looks.md) | `tools/tutorial-show.ts`, `tools/tutorial-looks/` |
| `led-tixy`, `led-scenes`, `led-audio` | scenes for the LED wall: tixy formulas, Shadertoy, sound | `tools/neoscon-show.ts` |
| `keys-logos` | keys: smoke, logos, a text, a video (`loop` in SEL: over and over, or once) | `tools/neoscon-show.ts` |
| `bigscreen` | full-screen ISF shaders | by hand |
| `lowerthirds` | lower thirds in six styles, two backgrounds | `tools/bauchbinde-show.ts` |
| `shaders` | a Shadertoy shader as it is | by hand |

A patch made by a tool is written over when the tool runs again: a change to keep goes into the tool. The tools leave
`show.json`, `state.json` and the other groups alone. `mise r tutorial:stills` renders the guides' pictures.
