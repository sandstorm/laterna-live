Test images for the op cases, generated (no third-party content):
- photo.jpg     ffmpeg lavfi "mandelbrot", baseline JPEG, 4:2:0
- testcard.png  ffmpeg lavfi "testsrc2", RGB
- alpha.png     gradient with a radial alpha falloff (see git history / tools)
- gltf-test.glb boxes, a pyramid and a camera node, written by tools/gltf-test-asset.ts
- gltf-textured.glb  textured boxes/quads with two embedded PNGs, written by tools/gltf-textured-asset.ts
- env.rgbe.png  256x128 equirectangular HDR environment in cables RGBE encoding, written by tools/rgbe-env-asset.ts

Fonts (third-party, redistributable):
- OpenSans-Regular.woff, OpenSans-Light.woff  Open Sans 1.10 by Ascender/Google, WOFF 1 webfont subset as shipped in
  gl-matrix/docs/fonts; Apache License 2.0 (http://www.apache.org/licenses/LICENSE-2.0, see the font name table)
